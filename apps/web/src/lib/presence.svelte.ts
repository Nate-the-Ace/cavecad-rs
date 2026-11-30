// Live presence: who else has the open cave open, and their pointers in the views. The views draw what is here
// (`presence-draw.ts`) and report this person's pointer; `startPresence` posts it to the server about once a second
// (and every few seconds when it has not moved) and fills `presence` from the answer (apps/server/src/presence.ts).

/** Someone in the cave with this person. */
export interface Person {
  /** The other copy (device) of the cave: one person may have it open on two. */
  id: string;
  memberId: string;
  name: string;
  color: string;
  /** Their picture (a small image data URL), or null for their initials. */
  avatar: string | null;
  /** Their latest reaction, and when it arrived here (ms, this device's clock); '' for none. */
  emote: string;
  emoteAt: number;
  /** When their hand went up (0: down). A raised hand stays until they lower it or a cave owner does. */
  hand: number;
}

/** What someone else is doing: where their pointer is (in a view's own metres) and with which tool. */
export interface Cursor {
  id: string;
  /** `map`, `profile` or `section`. */
  view: string;
  /** Which run (profile) or station (section) they are looking at; empty for the map. */
  ctx: string;
  x: number;
  y: number;
  /** The drawing tool they have picked ('' for none). */
  tool: string;
  /** When we last heard from them (ms). */
  seen: number;
}

/** A pointer not heard from for this long is not shown. */
export const CURSOR_FADE_MS = 6000;
const PRESENCE_MS = 70;

/** How long a reaction stays up over a face. */
export const EMOTE_MS = 4500;
/** The reactions on offer (the server takes only these: apps/server/src/presence.ts EMOTES). */
export const EMOTES = ['👍', '👎', '✋', '❓', '👀', '🎉', '😂', '❤️', '🙏', '💡'] as const;

export const presence = $state({
  /** True while this copy is in a cave's live presence (the reaction picker shows). */
  live: false,
  /** Ticks while a reaction is up, so pop-ups go away on time. */
  clock: 0,
  /** This person's own latest reaction and when it was sent ('' for none). */
  mine: { emote: '', at: 0 },
  /** This person's own hand: when it went up (0: down). */
  myHand: 0,
  /** This person may lower other people's hands (a cave owner). */
  canLower: false,
  /** The newest note's number in each room of the open cave (room chat), as the server last said. */
  notesLast: {} as Record<string, number>,
  /** Who else is here. */
  people: [] as Person[],
  /** The others' pointers, by id. */
  cursors: {} as Record<string, Cursor>,
});

let sender: ((msg: { view: string; ctx: string; x: number; y: number; tool: string }) => void) | null = null;
let lastSent = 0;

/** A room connection plugs in here to send this person's pointer; null unplugs it. */
export function setPresenceSender(send: typeof sender) {
  sender = send;
}

/** Tells the others where this person's pointer is. Cheap to call on every move: it is rate limited. */
export function reportCursor(view: string, ctx: string, x: number, y: number, tool: string) {
  if (!sender) return;
  const now = performance.now();
  if (now - lastSent < PRESENCE_MS) return;
  lastSent = now;
  sender({ view, ctx, x, y, tool });
}

/** The others' pointers that are in this view (and this run or station) and recent. */
export function cursorsFor(view: string, ctx: string): (Cursor & { person: Person | undefined })[] {
  const now = Date.now();
  return Object.values(presence.cursors)
    .filter((c) => c.view === view && c.ctx === ctx && now - c.seen < CURSOR_FADE_MS)
    .map((c) => ({ ...c, person: presence.people.find((p) => p.id === c.id) }));
}

/** What the server answers a presence post with (apps/server/src/presence.ts). */
export type HereAnswer = {
  people: { device: string; memberId: string; name: string; colour: string; state: { view: string; ctx: string; x: number; y: number; tool: string } | null; emote?: { e: string; n: number } | null; hand?: number; seen: number }[];
  faces: Record<string, string | null>;
  /** This copy's own hand as the server holds it (an owner may have lowered it). */
  hand?: number;
  canLower?: boolean;
  /** The newest note's number in each room this person can see (room chat). */
  notes?: Record<string, number>;
};
type PresenceIo = {
  /** Posts this copy's state (or that it is leaving) for a cave. */
  post: (cave: string, body: unknown) => Promise<HereAnswer | { ok: true }>;
  /** The open cave's room id ('' when it has none). */
  cave: () => string;
  /** True while the cave is in step with the server (no presence while offline or still connecting). */
  ready: () => boolean;
};

const MOVED_MS = 1000; // a pointer that moved is sent about once a second
const IDLE_MS = 2000; // otherwise this copy says it is still here (and hears from the others) every two seconds
const HIDDEN_MS = 15_000; // and a hidden page only now and then, so it stays listed without the traffic
let latest: { view: string; ctx: string; x: number; y: number; tool: string } | null = null;
let sentState = '';
let stopNow: (() => void) | null = null;
/** Pictures already had, by member (kept across caves: the server sends each once). */
const faces = new Map<string, string | null>();

/** The reaction number last seen from each copy: a new number pops up; the first one seen (sent before we came) does not. */
const emoteSeen = new Map<string, number>();
let emoteCount = 0;
let mineToSend: { e: string; n: number } | null = null;
/** A change to this copy's hand, or other people's hands to lower, waiting for the next post. */
let handToSend: boolean | null = null;
const lowerToSend: string[] = [];

/** Raises or lowers this person's hand for everyone in the cave (it stays up until lowered). */
export function setHand(up: boolean) {
  handToSend = up;
  presence.myHand = up ? Date.now() : 0;
  postSoon?.();
}

/** A cave owner lowers someone's raised hand (by the copy it was raised on). */
export function lowerHandOf(device: string) {
  if (!presence.canLower) return;
  lowerToSend.push(device);
  const p = presence.people.find((x) => x.id === device);
  if (p) p.hand = 0;
  postSoon?.();
}
let postSoon: (() => void) | null = null;

/** One emoji and nothing else (a flag, a skin tone, a joined family included): what pops up over a face. */
export const isOneEmoji = (t: string): boolean =>
  t.length <= 16 && /^(?:\p{Regional_Indicator}{2}|\p{Extended_Pictographic}(?:\uFE0F|\p{Emoji_Modifier})?(?:\u200D\p{Extended_Pictographic}(?:\uFE0F|\p{Emoji_Modifier})?)*)$/u.test(t);

/** Sends a reaction to the others here; it pops up over this person's face for them (and here, over the user icon). */
/** The emoji that raise a hand (it stays up, pulsing, until lowered) instead of popping up for a moment. */
export const HAND_EMOJI = ['✋', '🙋', '🤚', '🙋‍♂️', '🙋‍♀️'];

export function sendEmote(e: string) {
  if (!isOneEmoji(e)) return;
  if (HAND_EMOJI.includes(e)) return setHand(true);
  mineToSend = { e, n: Date.now() * 10 + (emoteCount++ % 10) }; // goes up across reloads too
  presence.mine = { emote: e, at: Date.now() };
  reactionShown();
  postSoon?.();
}

/** True while a reaction that arrived at `at` is still up. */
export const emoteUp = (at: number, now = presence.clock || Date.now()) => at > 0 && now - at < EMOTE_MS;

/** A reaction just went up: move the clock now and again when it is due to go, so every bubble shows and then
 *  leaves on time whether or not presence is polling. */
function reactionShown() {
  presence.clock = Date.now();
  setTimeout(() => (presence.clock = Date.now()), EMOTE_MS + 50);
}

/** Applies a presence answer: who is here and where their pointers are. */
export function applyHere(a: HereAnswer, now = Date.now()) {
  for (const [id, pic] of Object.entries(a.faces)) faces.set(id, pic);
  const before = new Map(presence.people.map((p) => [p.id, p]));
  let popped = false;
  presence.people = a.people.map((p) => {
    const n = p.emote?.n ?? -1;
    const known = emoteSeen.get(p.device);
    emoteSeen.set(p.device, n);
    const fresh = known !== undefined && n !== known && !!p.emote;
    if (fresh) popped = true;
    const was = before.get(p.device);
    return {
      id: p.device,
      memberId: p.memberId,
      name: p.name,
      color: p.colour,
      avatar: faces.get(p.memberId) ?? null,
      emote: fresh ? p.emote!.e : (was?.emote ?? ''),
      emoteAt: fresh ? now : (was?.emoteAt ?? 0),
      hand: p.hand ?? 0,
    };
  });
  const cursors: Record<string, Cursor> = {};
  for (const p of a.people) if (p.state) cursors[p.device] = { id: p.device, ...p.state, seen: now };
  presence.cursors = cursors;
  if (popped) reactionShown();
  // the server holds hands: an owner may have lowered this one (a change still on its way keeps what was asked)
  if (a.hand !== undefined && handToSend === null) presence.myHand = a.hand;
  presence.canLower = !!a.canLower;
  if (a.notes && JSON.stringify(a.notes) !== JSON.stringify(presence.notesLast)) presence.notesLast = a.notes;
}

/** Starts telling the server this copy is here and listening for the others; the returned function stops (and leaves). */
export function startPresence(io: PresenceIo): () => void {
  stopNow?.();
  let stopped = false;
  let lastPost = 0;
  let busy = false;
  let joined = '';
  setPresenceSender((msg) => (latest = msg));
  const tick = async () => {
    if (stopped || busy) return;
    const cave = io.cave();
    if (!cave || !io.ready()) {
      if (presence.people.length) applyHere({ people: [], faces: {} });
      return;
    }
    const state = JSON.stringify(latest);
    const now = Date.now();
    const wait = typeof document !== 'undefined' && document.hidden ? HIDDEN_MS : state !== sentState ? MOVED_MS : IDLE_MS;
    if (now - lastPost < wait && joined === cave && !mineToSend && handToSend === null && !lowerToSend.length) return;
    busy = true;
    lastPost = now;
    const emote = mineToSend;
    const hand = handToSend;
    const lower = lowerToSend.shift();
    try {
      const a = (await io.post(cave, { state: latest, have: [...faces.keys()], ...(emote ? { emote } : {}), ...(hand !== null ? { hand } : {}), ...(lower ? { lower } : {}) })) as HereAnswer;
      if (mineToSend === emote) mineToSend = null;
      if (handToSend === hand) handToSend = null;
      if (stopped || io.cave() !== cave) return;
      sentState = state;
      joined = cave;
      applyHere(a);
    } catch {
      if (lower) lowerToSend.unshift(lower); // tried again on the next post
      // the server is out of reach for now: the room's own status says so; try again on the next tick
    } finally {
      busy = false;
    }
  };
  const timer = setInterval(() => void tick(), 250);
  postSoon = () => void tick();
  presence.live = true;
  void tick();
  const stop = () => {
    if (stopped) return;
    stopped = true;
    clearInterval(timer);
    setPresenceSender(null);
    postSoon = null;
    presence.live = false;
    mineToSend = null;
    handToSend = null;
    lowerToSend.length = 0;
    presence.myHand = 0;
    presence.canLower = false;
    emoteSeen.clear();
    latest = null;
    sentState = '';
    if (joined) void io.post(joined, { leave: true }).catch(() => {});
    applyHere({ people: [], faces: {}, notes: {} });
    if (stopNow === stop) stopNow = null;
  };
  stopNow = stop;
  return stop;
}
