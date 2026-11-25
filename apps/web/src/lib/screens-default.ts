// The screens this build ships. Each is one registration; the host app's tab bar follows this list.
import { SCREENS } from './screens.ts';
import PhoneSketch from '../components/PhoneSketch.svelte';

SCREENS.register({ id: 'sketch', apiVersion: 1, title: 'Sketch', icon: 'sketch', order: 20, phone: true, component: PhoneSketch });
