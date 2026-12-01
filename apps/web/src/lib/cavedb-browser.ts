// Wires the cave file to the app: SQLite is sqlite-wasm, loaded on first use. The rows come from the Rust engine; engine.ts
// hands in its `oplog_*` functions (they are imported there so the harness's engine wrapper knows them too).

import wasmUrl from '@sqlite.org/sqlite-wasm/sqlite3.wasm?url';
import { setCaveDb, type Codec, type Sqlite3 } from './cavedb';

export function wireCaveDb(codec: Codec): void {
  setCaveDb(codec, async (): Promise<Sqlite3> => {
    const { default: init } = await import('@sqlite.org/sqlite-wasm');
    // the package types leave out the loader options
    return (init as unknown as (o: { locateFile: (f: string) => string }) => Promise<Sqlite3>)({ locateFile: (f) => (f.endsWith('.wasm') ? wasmUrl : f) });
  });
}
