import { mount } from 'svelte';
import '../src/app.css';
import '../src/desk.css';
import '../src/panels.css';
import '../src/ribbon.css';
import { startTheme } from '../src/lib/theme';
import { cave } from '../src/lib/cave.svelte';
import Harness from './Harness.svelte';
import PhoneHarness from './PhoneHarness.svelte';
import WorkHarness from './WorkHarness.svelte';
import { overrides } from './overrides';

// ?phone: the real phone shell, with the real engine throughout (the sketchpad overrides are the dock's only)
const phonePage = new URLSearchParams(location.search).has('phone');
// ?work: the app's own ribbon and dock on a test cave, with the real engine throughout
const workPage = new URLSearchParams(location.search).has('work');
if (!phonePage && !workPage) (globalThis as unknown as { __harnessOverrides: unknown }).__harnessOverrides = overrides;
startTheme();
mount(phonePage ? PhoneHarness : workPage ? WorkHarness : Harness, { target: document.getElementById('app')! });
