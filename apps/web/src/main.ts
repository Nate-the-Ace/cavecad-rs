import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';
import './desk.css';
import './panels.css';
import './shelf.css';
import './ribbon.css';
import { startTheme } from './lib/theme';
import { startDebugBridge } from './lib/debug-bridge';
import { keepEscape } from './lib/keep-escape';
import { installNativeBluetooth } from './lib/native-bluetooth';

// A service worker from an earlier experiment would serve stale files; never keep one in dev.
if (import.meta.env.DEV && 'serviceWorker' in navigator) {
  navigator.serviceWorker.getRegistrations().then((rs) => rs.forEach((r) => r.unregister()));
}

// Dev builds: `__clipWallsDemo('A4')` adds a synthetic clip with depth for trying Walls from clips (lib/clip-walls-dev.ts).
if (import.meta.env.DEV) void import('./lib/clip-walls-dev').then((m) => m.installClipWallsDemo());
// Dev builds: `__syncFromUrl('/local/<file>.cavecadsync')` syncs in a real cave's sync file from public/local (lib/sync-dev.ts).
if (import.meta.env.DEV) void import('./lib/sync-dev').then((m) => m.installSyncFromUrl());

// Test builds of the desktop app: the page half of the debug bridge, started first so it hears the whole log.
if (import.meta.env.VITE_UPDATE_CHANNEL === 'dev' && '__TAURI_INTERNALS__' in window) startDebugBridge();

// Escape ends things in CaveCAD and never takes the window (the desktop app's or Safari's) out of full screen. Before anything listens for keys.
keepEscape();

// The desktop app has no Web Bluetooth: give the page the app's own (instrument code is the same as in Chrome).
installNativeBluetooth();

// iOS ignores user-scalable=no and pinch-zooms the whole page with its own gesture events: cancel those. The map and
// panes pinch through pointer events, which these do not touch.
for (const type of ['gesturestart', 'gesturechange', 'gestureend']) document.addEventListener(type, (e) => e.preventDefault(), { passive: false });

// The saved theme is applied before anything is drawn, so there is no flash of the wrong one.
startTheme();

// SPIKE (2026-12-23): a phone build made with VITE_PEER_SPIKE=1 opens the peer link test screen instead of the app
// (lib/peer-spike/; tauri-plugin-peer-link's README). Never set for a release: the branch is dropped from the bundle.
if (import.meta.env.VITE_PEER_SPIKE === '1') void import('./lib/peer-spike/PeerSpike.svelte').then((m) => mount(m.default, { target: document.getElementById('app')! }));
else mount(App, { target: document.getElementById('app')! });
