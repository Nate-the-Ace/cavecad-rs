import { defineConfig, loadEnv, type UserConfig } from 'vite';
import path from 'node:path';
import { svelte } from '@sveltejs/vite-plugin-svelte';
// @ts-expect-error plain JS plugin without types
import caveWasm from './scripts/vite-plugin-cave-wasm.mjs';

// Dev and preview never cache: a plain refresh always loads the latest code.
const noStore = { 'Cache-Control': 'no-store' };

const config: UserConfig = {
  plugins: [caveWasm(), svelte()],
  // The demo caves live with the Rust tests, outside this folder.
  // host: true so a tablet or second laptop on the same network can open this one's address.
  server: { host: true, port: 5173, strictPort: true, headers: noStore, fs: { allow: [path.resolve(__dirname, '../..')] }, proxy: { '/api': `http://localhost:${process.env.CAVECAD_API_PORT ?? '8787'}` } },
  preview: { host: true, port: 4173, strictPort: true, headers: noStore },
  // sqlite-wasm finds its own .wasm beside itself: it must not be pre-bundled
  optimizeDeps: { exclude: ['@sqlite.org/sqlite-wasm'] },
  build: { target: 'es2022' },
};

// A build that people will sign in to needs the offline pass's public key;
// without it offline use silently breaks, so the build stops instead.
const NEEDED_FOR_BUILD = ['VITE_PASS_PUBLIC_KEY'];

export default defineConfig(({ command, mode }) => {
  if (command === 'build') {
    const env = loadEnv(mode, __dirname, 'VITE_');
    const missing = NEEDED_FOR_BUILD.filter((k) => !env[k]?.trim());
    if (missing.length) throw new Error(`CaveCAD build: ${missing.join(' and ')} ${missing.length > 1 ? 'are' : 'is'} not set. Put ${missing.length > 1 ? 'them' : 'it'} in apps/web/.env.local or the build environment (see deploy/README.md).`);
  }
  return config;
});
