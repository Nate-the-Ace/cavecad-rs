// Who is editing, for the cave file's history. Every person has their own backend id (a UUID): a signed-in member's is their
// account id; a guest gets one on this device and keeps it. A guest may type a name (kept as typed); when that guest is later
// invited and signs in on this device, the guest id and name stay in the file, linked to the account, so earlier edits can be
// attributed to the person (crates/cave-oplog `UserRow`).

import { engine } from './engine';
import { me } from './me.svelte';

const GUEST_ID_KEY = 'cavecad.guestId';
const GUEST_NAME_KEY = 'cavecad.guestName';

export interface MemberLike {
  id: string;
  displayName: string;
}

let memberSource: () => MemberLike | null = () => null;

/** Where the account says who is signed in (set by account.svelte.ts). */
export function setMemberSource(fn: () => MemberLike | null): void {
  memberSource = fn;
}

const newId = (): string => (typeof crypto !== 'undefined' && 'randomUUID' in crypto ? crypto.randomUUID() : `g${Date.now()}${Math.random().toString(36).slice(2)}`);

function read(key: string): string {
  try {
    return localStorage.getItem(key) ?? '';
  } catch {
    return '';
  }
}

function write(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* not remembered */
  }
}

/** This device's guest id, made the first time it is asked for. */
export function guestId(): string {
  let id = read(GUEST_ID_KEY);
  if (!id) {
    id = newId();
    write(GUEST_ID_KEY, id);
  }
  return id;
}

/** The name the person typed as a guest ('' if none). */
export function guestName(): string {
  return read(GUEST_NAME_KEY);
}

/** Keeps the name a guest typed; it stays with their guest id for good. */
export function setGuestName(name: string): void {
  write(GUEST_NAME_KEY, name.trim().slice(0, 80));
}

/** What the engine should write into the cave file's people and actors tables right now. */
export function currentIdentity() {
  const m = memberSource();
  const gid = guestId();
  const typed = guestName();
  const device = me.name || 'Device';
  return m
    ? { userId: m.id, kind: 'member' as const, name: m.displayName, guestName: typed, memberId: m.id, device, guestId: gid }
    : { userId: gid, kind: 'guest' as const, name: typed || 'Guest', guestName: typed, memberId: '', device, guestId: '' };
}

/** Tells the engine who is editing (call before writing a cave file). */
export function refreshIdentity(): void {
  engine.setIdentity(currentIdentity());
}

/** Who is using this device, as a caver's name: the account's name, else the name typed as a guest, else '' (not
 *  known). What a voice note recorded here is credited to (`NoteBy`). The device's name ("Phone", "Laptop") is never
 *  used: it would make a caver of the device, and every phone would be one caver called "Phone". The Cavers list still
 *  shows such an editor from the file's people table. */
export function whoIsHere(): string {
  const id = currentIdentity();
  return (id.kind === 'member' ? id.name : id.guestName).trim();
}
