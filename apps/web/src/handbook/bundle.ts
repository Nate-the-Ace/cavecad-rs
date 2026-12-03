// The Handbook as the app ships it: every page and screenshot bundled at build time.
import index from './index.json';
import { makeCatalog, type Entry } from './catalog';
import { memberBlocks } from './markdown';
import { pageAllowed, type Capability } from '../lib/capabilities';

const raw = import.meta.glob('./pages/*.md', { query: '?raw', import: 'default', eager: true }) as Record<string, string>;
const shots = import.meta.glob('./shots/*.png', { query: '?url', import: 'default', eager: true }) as Record<string, string>;
const clips = import.meta.glob('./clips/*.mp4', { query: '?url', import: 'default', eager: true }) as Record<string, string>;

const texts = Object.fromEntries(Object.entries(raw).map(([path, text]) => [path.replace(/^.*\/(.*)\.md$/, '$1'), text]));
export const catalog = makeCatalog(index as Entry[], texts);
/** A screenshot's or a clip's address by file name, or null. */
export const shotUrl = (file: string): string | null => shots[`./shots/${file}`] ?? clips[`./clips/${file}`] ?? null;

/** The Handbook as this reader sees it: pages they may not have are not in it, and `:::member` text is only in it for members. */
export function visibleCatalog(caps: ReadonlySet<Capability>) {
  // `:::member` text describes server features (`server`, which an offline-expired member still holds); whole member-only
  // pages need `rooms`. So no `:::member` block may link to a member-only page (tests/capabilities.check.ts checks it).
  const member = caps.has('server');
  const entries = (index as Entry[]).filter((e) => pageAllowed(e.id, caps));
  return makeCatalog(entries, Object.fromEntries(entries.map((e) => [e.id, memberBlocks(texts[e.id] ?? '', member)])));
}
