import { compassTurn } from '../src/lib/compass.ts';
const near = (a: number, b: number, what: string) => {
  if (Math.abs(a - b) > 1e-9) throw new Error(`${what}: got ${a}, wanted ${b}`);
};
const q = Math.PI / 2;
near(compassTurn(0.7), -0.7, 'a turned view goes back to north');
near(compassTurn(-2.4), 2.4, 'the short way round');
near(compassTurn(2 * Math.PI - 0.3), 0.3, 'whichever way the angle is written');
near(compassTurn(0), q, 'north up already: a quarter turn');
near(compassTurn(0.01), q - 0.01, 'and it lands square');
let at = 0;
for (let i = 1; i <= 4; i++) {
  at += compassTurn(at);
  near(at, i * q, `tap ${i}`);
}
near(compassTurn(-Math.PI), q, 'south up goes on, however it is written');
console.log('compass checks ok');
