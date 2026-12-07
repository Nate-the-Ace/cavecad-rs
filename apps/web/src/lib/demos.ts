// Synthetic test caves (no real entrance, no real coordinates) that ship with the Rust tests.
// They stand in until the file importers exist.
import pitfall from '../../../../crates/cave-survey/tests/golden/PitfallCave.json?raw';
import fingerprint from '../../../../crates/cave-survey/tests/golden/FingerprintCave.json?raw';
import plumbline from '../../../../crates/cave-survey/tests/golden/PlumblinePit.json?raw';
import stairstep from '../../../../crates/cave-survey/tests/golden/StairstepCave.json?raw';

/** The test file with the cave named as people see it ("Pitfall Cave", not the file's "PITFALL CAVE (TEST)"), so a copy made from it carries that name. `samples` asks the engine to add sample section sketches. */
const named = (json: string, title: string, samples: boolean) =>
  JSON.stringify({ ...JSON.parse(json), name: title.replace(/ \(.*\)$/, ''), ...(samples ? { sampleSections: true } : {}) });

/** The practice cave for Repair: opening it puts a cave on the shelf that is damaged on purpose (caves.ts `makeDamagedSample`). */
export const DAMAGED_SAMPLE = 'damaged';

export const DEMOS: { id: string; title: string; json: string }[] = [
  { id: 'pitfall', title: 'Pitfall Cave (4 trips, 5 loops)', json: pitfall },
  { id: 'fingerprint', title: 'Fingerprint Cave', json: fingerprint },
  { id: 'plumbline', title: 'Plumbline Pit (vertical)', json: plumbline },
  { id: 'stairstep', title: 'Stairstep Cave', json: stairstep },
  // (Pitfall Cave's survey under its own name: what matters about it is the damage done to its file)
  { id: DAMAGED_SAMPLE, title: 'Damaged Cave Test', json: pitfall },
].map((d) => ({ ...d, json: named(d.json, d.title, d.id === 'pitfall') }));
