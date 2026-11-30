// Live presence: who has a cave open and where their pointer is, seen only by the cave's owners and guests.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { openDb } from '../src/db.ts';
import { createInvite, resolve, updateProfile } from '../src/members.ts';
import { addRoom, createCave, registerDevice, removeGuest, setGuest } from '../src/rooms.ts';
import { PRESENCE_TTL_MS, beHere, cleanEmote, cleanState, leave } from '../src/presence.ts';

const T = 1_800_000_000_000;
const ADMIN = 'nathan@example.com';
const PUB = (n: number) => ('P'.repeat(30) + n).padEnd(43, 'x');

function people() {
  const db = openDb(':memory:');
  let owner = '';
  const join = (email: string, name: string) => {
    if (email !== ADMIN) createInvite(db, owner, email, 'member', T);
    const r = resolve(db, { email, name, provider: 'google', subject: email }, { adminEmail: ADMIN, now: T });
    return r.status === 'member' ? r.member.id : '';
  };
  owner = join(ADMIN, 'Nathan');
  const ana = join('ana@example.com', 'Ana');
  const ben = join('ben@example.com', 'Ben');
  const dev = registerDevice(db, owner, PUB(1), T).id;
  const anaDev = registerDevice(db, ana, PUB(2), T).id;
  const benDev = registerDevice(db, ben, PUB(3), T).id;
  createCave(db, owner, 'cave-open1', [], T, 'open');
  const room = addRoom(db, owner, 'cave-open1', 'Team', T);
  setGuest(db, owner, 'cave-open1', room, ana, 'editor', T);
  return { db, owner, ana, ben, dev, anaDev, benDev, room };
}
const at = (x: number, y: number) => ({ view: 'map', ctx: '', x, y, tool: '' });

test('an owner and a guest see each other and each other\'s pointer, never themselves', () => {
  const { db, owner, ana, dev, anaDev } = people();
  beHere(db, owner, dev, 'cave-open1', at(1, 2), [], T);
  const seen = beHere(db, ana, anaDev, 'cave-open1', at(5, 6), [], T + 100);
  assert.deepEqual(seen.people.map((p) => [p.name, p.state?.x]), [['Nathan', 1]]);
  const back = beHere(db, owner, dev, 'cave-open1', null, [], T + 200);
  assert.deepEqual(back.people.map((p) => [p.name, p.state]), [['Ana', at(5, 6)]]);
});

test('pictures come once: only for members the caller does not already have', () => {
  const { db, owner, ana, dev, anaDev } = people();
  const pic = 'data:image/jpeg;base64,' + 'A'.repeat(200);
  updateProfile(db, owner, { avatar: pic });
  beHere(db, owner, dev, 'cave-open1', null, [], T);
  assert.deepEqual(beHere(db, ana, anaDev, 'cave-open1', null, [], T).faces, { [owner]: pic });
  assert.deepEqual(beHere(db, ana, anaDev, 'cave-open1', null, [owner], T).faces, {});
});

test('someone not on the cave is told it does not exist, and a guest taken off is no longer shown', () => {
  const { db, owner, ana, ben, dev, anaDev, benDev, room } = people();
  assert.throws(() => beHere(db, ben, benDev, 'cave-open1', null, [], T), /not-found/);
  beHere(db, ana, anaDev, 'cave-open1', at(1, 1), [], T);
  removeGuest(db, owner, 'cave-open1', room, ana, T);
  assert.equal(beHere(db, owner, dev, 'cave-open1', null, [], T).people.length, 0);
});

test('a copy that went quiet or left is not shown', () => {
  const { db, owner, ana, dev, anaDev } = people();
  beHere(db, ana, anaDev, 'cave-open1', null, [], T);
  assert.equal(beHere(db, owner, dev, 'cave-open1', null, [], T + PRESENCE_TTL_MS - 1).people.length, 1);
  assert.equal(beHere(db, owner, dev, 'cave-open1', null, [], T + PRESENCE_TTL_MS + 1).people.length, 0);
  beHere(db, ana, anaDev, 'cave-open1', null, [], T + 2 * PRESENCE_TTL_MS);
  leave(db, anaDev, 'cave-open1');
  assert.equal(beHere(db, owner, dev, 'cave-open1', null, [], T + 2 * PRESENCE_TTL_MS).people.length, 0);
});

test('a pointer state is checked: a known view, finite numbers, short text', () => {
  assert.equal(cleanState(null), null);
  assert.deepEqual(cleanState({ view: 'profile', ctx: 'run-a', x: 1.5, y: -2, tool: 'wall' }), { view: 'profile', ctx: 'run-a', x: 1.5, y: -2, tool: 'wall' });
  for (const bad of [{ view: 'kitchen', x: 0, y: 0 }, { view: 'map', x: Infinity, y: 0 }, { view: 'map', x: 0, y: '1' }, { view: 'map', x: 0, y: 0, ctx: 'x'.repeat(81) }, 'map']) {
    assert.throws(() => cleanState(bad), /bad-request/);
  }
});

test('a reaction reaches the others and stays until the next one; only the known reactions are taken', () => {
  const { db, owner, ana, dev, anaDev } = people();
  beHere(db, ana, anaDev, 'cave-open1', null, [], T, { emote: { e: '👍', n: 1 } });
  assert.deepEqual(beHere(db, owner, dev, 'cave-open1', null, [], T).people[0].emote, { e: '👍', n: 1 });
  beHere(db, ana, anaDev, 'cave-open1', at(1, 1), [], T + 1000); // a pointer move without a reaction keeps it
  assert.deepEqual(beHere(db, owner, dev, 'cave-open1', null, [], T + 1000).people[0].emote, { e: '👍', n: 1 });
  beHere(db, ana, anaDev, 'cave-open1', null, [], T + 2000, { emote: { e: '❓', n: 2 } });
  assert.deepEqual(beHere(db, owner, dev, 'cave-open1', null, [], T + 2000).people[0].emote, { e: '❓', n: 2 });
  for (const bad of [{ e: '<script>', n: 1 }, { e: '👍👍', n: 1 }, { e: 'ok 👍', n: 1 }, { e: '👍', n: -1 }, { e: '👍', n: 1.5 }, '👍']) assert.throws(() => cleanEmote(bad), /bad-request/);
  for (const good of ['🦇', '👍🏽', '🇺🇸', '❤️', '👨‍👩‍👧']) assert.equal(cleanEmote({ e: good, n: 3 })?.e, good, good);
});

test('a raised hand stays up until its person lowers it or a cave owner does; only owners may lower another', () => {
  const { db, owner, ana, ben, dev, anaDev, benDev, room } = people();
  setGuest(db, owner, 'cave-open1', room, ben, 'editor', T);
  const up = beHere(db, ana, anaDev, 'cave-open1', null, [], T, { hand: true });
  assert.equal(up.hand, T, 'Ana sees her own hand up');
  beHere(db, ana, anaDev, 'cave-open1', at(3, 4), [], T + 5000); // pointer moves leave the hand up
  const seen = beHere(db, owner, dev, 'cave-open1', null, [], T + 5000);
  assert.equal(seen.people.find((p) => p.memberId === ana)?.hand, T);
  assert.equal(seen.canLower, true, 'the owner may lower hands');
  const benView = beHere(db, ben, benDev, 'cave-open1', null, [], T + 5000);
  assert.equal(benView.canLower, false);
  assert.throws(() => beHere(db, ben, benDev, 'cave-open1', null, [], T + 5000, { lower: anaDev }), /not-found/);
  assert.equal(beHere(db, owner, dev, 'cave-open1', null, [], T + 6000, { lower: anaDev }).people.find((p) => p.memberId === ana)?.hand, 0, 'the owner lowered it');
  assert.equal(beHere(db, ana, anaDev, 'cave-open1', null, [], T + 7000).hand, 0, 'Ana learns it is down');
  beHere(db, ana, anaDev, 'cave-open1', null, [], T + 8000, { hand: true });
  assert.equal(beHere(db, ana, anaDev, 'cave-open1', null, [], T + 9000, { hand: false }).hand, 0, 'and she can lower her own');
});

test('a person never sees themselves: not this copy, nor their own other copies (the phone, another tab)', () => {
  const { db, owner, ana, dev, anaDev } = people();
  const phone = registerDevice(db, owner, ('P'.repeat(30) + 9).padEnd(43, 'x'), T).id;
  beHere(db, owner, phone, 'cave-open1', at(1, 1), [], T);
  beHere(db, ana, anaDev, 'cave-open1', null, [], T);
  assert.deepEqual(beHere(db, owner, dev, 'cave-open1', null, [], T).people.map((p) => p.memberId), [ana]);
  assert.deepEqual(beHere(db, ana, anaDev, 'cave-open1', null, [], T).people.map((p) => p.memberId), [owner, owner], 'Ana sees each of the owner\'s copies (the faces row shows one face per person)');
});
