// What moves on the Map as the survey goes on, on the phone and the iPad: a new leg draws out from the station stood at,
// and the Map follows to the next station (spec docs/superpowers/specs/2026-12-31-app-motion-design.md).
import { untrack } from 'svelte';
import { soon } from './flight';
import { mapCommands } from './map-commands';
import { shotAt } from './shot-review.svelte';
import { survey } from './survey.svelte';

/** Call while a screen that surveys on the Map is made. `onMap`: the Map is the view shown. */
export function followSurvey(onMap: () => boolean): void {
  let drawn = '';
  // a new station reaches the Map a frame or two after its shot
  const draw = (from: string, to: string) => {
    drawn = `${from}\t${to}`;
    void soon(() => mapCommands.drawLeg?.(from, to));
  };
  let shots = survey.log.at(-1)?.n ?? 0;
  $effect(() => {
    const last = survey.log.at(-1);
    untrack(() => {
      const fresh = (last?.n ?? 0) > shots;
      shots = last?.n ?? 0;
      const leg = fresh && last?.kind === 'leg' && last.shot && onMap() ? shotAt(last.shot) : null;
      if (leg && !leg.splay) draw(leg.from, leg.to);
    });
  });
  let was = { from: survey.state.from, to: survey.state.to };
  $effect(() => {
    const now = { from: survey.state.from, to: survey.state.to };
    untrack(() => {
      const stepped = now.from !== was.from && now.from === was.to;
      const last = was;
      was = now;
      if (!stepped || !onMap()) return;
      if (last.from && drawn !== `${last.from}\t${last.to}`) draw(last.from, last.to); // a typed shot steps on at once
      void soon(() => mapCommands.follow?.(now.from));
    });
  });
}
