import type { Action, Schema } from './registry';
import { cave, setUnits, changed } from '../cave.svelte';
import { engine, type Scope } from '../engine';
import { acceptPolicy, consent } from '../consent.svelte';
import { startTour, skipNow, tour } from '../tour.svelte';
import { finishLanding, landing } from '../landing.svelte';
import { choose, currentChoice, type Mode } from '../theme';

const SCOPES = ['profile', 'section', 'map', 'stations', 'notebook', 'scans', 'settings'] as const;
const scopeInput: Schema = { type: 'object', properties: { scope: { type: 'string', enum: [...SCOPES] } }, required: ['scope'], additionalProperties: false };

export const miscActions: Action[] = [
  {
    id: 'history.undo', title: 'Undo', phase: 1, mutates: true,
    description: 'Undoes the last edit in one panel\'s own history. The scope is required: no panel undoes another panel\'s work. Says whether anything changed.',
    input: scopeInput,
    run: (i: { scope: Scope }) => { const changedSomething = engine.undo(i.scope); changed(); return { changed: changedSomething }; },
  },
  {
    id: 'history.redo', title: 'Redo', phase: 1, mutates: true,
    description: 'Redoes the last undone edit in one panel\'s own history. The scope is required.',
    input: scopeInput,
    run: (i: { scope: Scope }) => { const changedSomething = engine.redo(i.scope); changed(); return { changed: changedSomething }; },
  },
  {
    id: 'settings.get', title: 'Read settings', phase: 1, mutates: false,
    description: 'The display units (metric or imperial) and the theme (mode: dark, light or auto; preset id).',
    input: { type: 'object', additionalProperties: false },
    run: () => ({ units: cave.units, theme: currentChoice() }),
  },
  {
    id: 'settings.set', title: 'Change settings', phase: 1, mutates: true,
    description: 'Sets the display units and/or the theme mode, as the View tab does. Lengths in actions stay metres whatever the display units are.',
    input: { type: 'object', properties: { units: { type: 'string', enum: ['metric', 'imperial'] }, themeMode: { type: 'string', enum: ['dark', 'light', 'auto'] } }, additionalProperties: false },
    run: (i: { units?: 'metric' | 'imperial'; themeMode?: Mode }) => {
      if (i.units) setUnits(i.units);
      if (i.themeMode) choose({ ...currentChoice(), mode: i.themeMode });
      return { units: cave.units, theme: currentChoice() };
    },
  },
  {
    id: 'app.acceptPolicy', title: 'Accept the privacy policy', phase: 1, mutates: true, duringFirstRun: true,
    description: 'Records acceptance of the current privacy policy, exactly as the gate\'s button does (a real stored acceptance). For testing the first run: a test that calls it should remove the cavecad.policy key afterwards.',
    input: { type: 'object', additionalProperties: false },
    run: () => { acceptPolicy(); return { needed: consent.needed }; },
  },
  {
    id: 'app.startTour', title: 'Start the tutorial', phase: 1, mutates: true, duringFirstRun: true,
    description: 'Finishes the landing card if it is up, then starts the tutorial at step 1 (as Replay tutorial does).',
    input: { type: 'object', additionalProperties: false },
    run: () => { if (landing.show) finishLanding(); startTour(); return { active: tour.active, steps: tour.steps.length }; },
  },
  {
    id: 'app.skipTour', title: 'Skip the tutorial', phase: 1, mutates: true, duringFirstRun: true,
    description: 'Ends the tutorial now (no confirmation) and records it as seen.',
    input: { type: 'object', additionalProperties: false },
    run: () => { skipNow(); return { active: tour.active }; },
  },
];
