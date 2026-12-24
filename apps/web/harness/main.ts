import { mount } from 'svelte';
import '../src/app.css';
import { startTheme } from '../src/lib/theme';
import { cave } from '../src/lib/cave.svelte';
import Harness from './Harness.svelte';
import PhoneHarness from './PhoneHarness.svelte';
import { overrides } from './overrides';

// ?phone: the real phone shell, with the real engine throughout (the sketchpad overrides are the dock's only)
const phonePage = new URLSearchParams(location.search).has('phone');
if (!phonePage) (globalThis as unknown as { __harnessOverrides: unknown }).__harnessOverrides = overrides;
startTheme();
mount(phonePage ? PhoneHarness : Harness, { target: document.getElementById('app')! });
