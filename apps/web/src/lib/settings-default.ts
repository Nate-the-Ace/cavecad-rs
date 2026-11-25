// The Settings sections this build ships. A later module (Account) registers its own the same way.
import { SETTINGS_SECTIONS } from './settings-sections.ts';
import SettingsConnection from '../components/SettingsConnection.svelte';
import SettingsSurvey from '../components/SettingsSurvey.svelte';
import SettingsDisplay from '../components/SettingsDisplay.svelte';
import SettingsAbout from '../components/SettingsAbout.svelte';

SETTINGS_SECTIONS.register({ id: 'connection', apiVersion: 1, label: 'Connection', order: 10, component: SettingsConnection });
SETTINGS_SECTIONS.register({ id: 'survey', apiVersion: 1, label: 'Survey', order: 20, component: SettingsSurvey });
SETTINGS_SECTIONS.register({ id: 'display', apiVersion: 1, label: 'Display', order: 30, component: SettingsDisplay });
SETTINGS_SECTIONS.register({ id: 'about', apiVersion: 1, label: 'About', order: 90, component: SettingsAbout });
