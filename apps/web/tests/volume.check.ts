// Volumes in the person's units (lib/units.ts formatVolume). Run: npm run test:volume
import { formatVolume } from '../src/lib/units.ts';

let bad = 0;
const cases: [number, 'metric' | 'imperial', string][] = [
  [1940.4, 'metric', '1,940 m³'],
  [3.24, 'metric', '3.2 m³'],
  [1940, 'imperial', '68,510 ft³'],
  [0, 'metric', '0 m³'],
];
for (const [m3, u, want] of cases) {
  const got = formatVolume(m3, u);
  if (got !== want) {
    bad++;
    console.log('FAIL', m3, u, JSON.stringify(got), '!==', JSON.stringify(want));
  }
}
console.log(`volume: ${bad ? 'FAILED' : 'all ok'}`);
process.exit(bad ? 1 : 0);
