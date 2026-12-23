// The settings sections the app ships with. Phone (the Settings tab): Connection, Survey, Notebook, Sketch, Cave, Display and
// About. Dock (the user window's Options tab on desktop, web and iPad): Display, Symbols, while instruments are on, Survey
// (the Map's live shot strip), in the desktop app on a computer Files (the Caves folder), and Tutorial (Replay tutorial): dock-sized components of their own. A module
// adds its own through SETTINGS_SECTIONS (lib/settings-sections.ts); neither place names a section itself.
import { SETTINGS_SECTIONS, type SettingsSection } from './settings-sections.ts';
import SettingsConnection from '../components/SettingsConnection.svelte';
import SettingsSurvey from '../components/SettingsSurvey.svelte';
import SettingsNotebook from '../components/SettingsNotebook.svelte';
import SettingsSketch from '../components/SettingsSketch.svelte';
import SettingsCave from '../components/SettingsCave.svelte';
import SettingsDisplay from '../components/SettingsDisplay.svelte';
import SettingsAbout from '../components/SettingsAbout.svelte';
import DockSettingsDisplay from '../components/DockSettingsDisplay.svelte';
import DockSettingsSymbols from '../components/DockSettingsSymbols.svelte';
import DockSettingsSurvey from '../components/DockSettingsSurvey.svelte';
import DockSettingsTutorial from '../components/DockSettingsTutorial.svelte';
import DockSettingsFiles from '../components/DockSettingsFiles.svelte';
import { hasCavesFolder } from './caves-folder.svelte';
import Stalactites from '../components/icons/Stalactites.svelte';
import { Bluetooth, Compass, FolderOpen, GraduationCap, Info, NotebookPen, Palette, Pencil, Shapes } from '@lucide/svelte';
import { showInstruments } from './features';

/** Registers one section unless its id is already there (HMR re-runs this module against the same registry). */
function add(section: SettingsSection): void {
  if (!SETTINGS_SECTIONS.get(section.id)) SETTINGS_SECTIONS.register(section);
}

let done = false;
/** Registers the built-in sections once. */
export function registerDefaultSettings(): void {
  if (done) return;
  done = true;
  add({ id: 'connection', apiVersion: 1, label: 'Connection', icon: Bluetooth, order: 10, component: SettingsConnection, layouts: ['phone'] });
  add({ id: 'survey', apiVersion: 1, label: 'Survey', icon: Compass, order: 20, component: SettingsSurvey, layouts: ['phone'] });
  add({ id: 'notebook', apiVersion: 1, label: 'Notebook', icon: NotebookPen, order: 30, component: SettingsNotebook, layouts: ['phone'] });
  add({ id: 'sketch', apiVersion: 1, label: 'Sketch', icon: Pencil, order: 35, component: SettingsSketch, layouts: ['phone'] });
  add({ id: 'cave', apiVersion: 1, label: 'Cave', icon: Stalactites, order: 38, component: SettingsCave, layouts: ['phone'] });
  add({ id: 'display', apiVersion: 1, label: 'Display', icon: Palette, order: 40, component: SettingsDisplay, layouts: ['phone'] });
  // Account is not a Settings section on the phone: it is in the avatar window at the end of the tab row (UserMenu)
  add({ id: 'dock-display', apiVersion: 1, label: 'Display', icon: Palette, order: 40, component: DockSettingsDisplay, layouts: ['dock'] });
  add({ id: 'dock-symbols', apiVersion: 1, label: 'Symbols', icon: Shapes, order: 45, component: DockSettingsSymbols, layouts: ['dock'] });
  if (showInstruments) add({ id: 'dock-survey', apiVersion: 1, label: 'Survey', icon: Compass, order: 47, component: DockSettingsSurvey, layouts: ['dock'] });
  // the desktop app on a computer only: a browser never learns a folder's real path, the iPad keeps caves in the app
  if (hasCavesFolder()) add({ id: 'dock-files', apiVersion: 1, label: 'Files', icon: FolderOpen, order: 48, component: DockSettingsFiles, layouts: ['dock'] });
  add({ id: 'dock-tutorial', apiVersion: 1, label: 'Tutorial', icon: GraduationCap, order: 90, component: DockSettingsTutorial, layouts: ['dock'] });
  add({ id: 'about', apiVersion: 1, label: 'About', icon: Info, order: 60, component: SettingsAbout, layouts: ['phone'] });
}
