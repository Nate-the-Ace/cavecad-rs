// The screens this build ships. Each is one registration; the host app's tab bar follows this list.
import { SCREENS } from './screens.ts';
import PhoneSurvey from '../components/PhoneSurvey.svelte';
import PhoneSketch from '../components/PhoneSketch.svelte';
import PhoneNotebook from '../components/PhoneNotebook.svelte';

SCREENS.register({ id: 'survey', apiVersion: 1, title: 'Survey', icon: 'survey', order: 10, phone: true, component: PhoneSurvey });
SCREENS.register({ id: 'sketch', apiVersion: 1, title: 'Sketch', icon: 'sketch', order: 20, phone: true, component: PhoneSketch });
SCREENS.register({ id: 'notebook', apiVersion: 1, title: 'Notebook', icon: 'notebook', order: 30, phone: true, component: PhoneNotebook });
