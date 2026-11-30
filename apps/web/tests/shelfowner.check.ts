// The Cave Shelf's owner partition (lib/shelf-owner.ts): which kept caves the person at this browser may see.
// Run: npm run test:shelfowner
import { adopt, ownerForNew, visibleTo, type Owned } from '../src/lib/shelf-owner.ts';

let failures = 0;
function check(what: string, ok: boolean) {
  if (!ok) failures += 1;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const free: Owned = { id: 'a' };
const freeBlank: Owned = { id: 'b', owner: '' };
const alices: Owned = { id: 'c', owner: 'alice', roomId: 'r1' };
const bobs: Owned = { id: 'd', owner: 'bob' };

// visibility
check('anonymous sees a free cave', visibleTo(free, ''));
check('anonymous sees a cave with a blank owner', visibleTo(freeBlank, ''));
check("anonymous does not see a member's cave", !visibleTo(alices, ''));
check('a member sees their own cave', visibleTo(alices, 'alice'));
check('a member sees free caves', visibleTo(free, 'alice') && visibleTo(freeBlank, 'alice'));
check("a member does not see another member's cave", !visibleTo(bobs, 'alice') && !visibleTo(alices, 'bob'));

// adoption: unowned caves that were on some account go to the first member who signs in here
const onServerFree: Owned = { id: 'e', roomId: 'r2' };
const blankRoom: Owned = { id: 'f', roomId: '' };
const unknownRoom: Owned = { id: 'g' };
const list = [free, freeBlank, alices, bobs, onServerFree, blankRoom, unknownRoom, { id: 'h', owner: '', roomId: 'r3' }];
const got = adopt(list, 'alice');
check('adopts only unowned records with a room', got.map((r) => r.id).join(',') === 'e,h');
check('adopted records are owned by the member', got.every((r) => r.owner === 'alice'));
check('adoption leaves the input untouched', onServerFree.owner === undefined);
check('records owned by someone else are never adopted', !got.some((r) => r.id === 'd' || r.id === 'c'));
check('records without a room stay free', !got.some((r) => r.id === 'a' || r.id === 'b' || r.id === 'f' || r.id === 'g'));
const after = list.map((r) => got.find((g) => g.id === r.id) ?? r);
check('adoption is idempotent', adopt(after, 'alice').length === 0);
check('a second member adopts nothing the first took', adopt(after, 'bob').length === 0);
check('anonymous adopts nothing', adopt(list, '').length === 0);
check('adopted caves become visible only to the adopter', after.filter((r) => r.id === 'e').every((r) => visibleTo(r, 'alice') && !visibleTo(r, '') && !visibleTo(r, 'bob')));

// new records
check('a cave first stored by a member is theirs', ownerForNew('alice', 'local') === 'alice' && ownerForNew('alice', 'room') === 'alice');
check('a cave stored while anonymous is free', ownerForNew('', 'local') === '' && ownerForNew('', 'room') === '');

console.log(failures ? `${failures} failed` : 'shelfowner: all passed');
process.exit(failures ? 1 : 0);
