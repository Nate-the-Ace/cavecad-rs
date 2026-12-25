// The Scan folders window (mockup docs/prototypes/scan-folders-mockup.html): every folder the Scans list is drawn from,
// taken out of Scans for everyone (undoable, files untouched) or deleted; and the question asked before any delete.
import { ask } from './ask';
import { cave } from './cave.svelte';
import { onServer } from './cave-pages.svelte';
import { currentHome } from './cavefolder.svelte';
import { isMobile } from './deliver-file';
import { isDesktop } from './desktop';
import { engine } from './engine';
import { osOf } from './scan-location';
import { scanFolders, type ScanFolder } from './scan-tree';
import { deletePages, heldPages, scans, setFoldersOff } from './scans.svelte';

/** Whether the window is open. */
export const scanFoldersWindow = $state({ open: false });

/** The window's lines. */
export const folderLines = (): ScanFolder[] => {
  void scans.fetched;
  return scanFolders(heldPages(), scans.off);
};

/** Takes folders out of Scans or puts them back, saying why when it cannot. */
export function takeOut(folders: string[], off: boolean): void {
  const problem = setFoldersOff(folders, off);
  if (problem) scans.message = problem;
}

/** Deletes pages after saying what goes and from where (`which`: the words for them). False when the person said no. */
export async function deleteAsked(paths: string[], which: string): Promise<boolean> {
  if (!paths.length) return false;
  const one = paths.length === 1;
  const it = one ? 'it' : 'them';
  const matched = new Set(engine.scanPageTrips().map((l) => l.path));
  const placed = paths.filter((p) => matched.has(p)).length;
  const home = currentHome();
  const windows = osOf(navigator.platform ?? '', navigator.userAgent ?? '') === 'windows';
  const file = one ? 'Its file' : 'Their files';
  const say = [
    `Delete ${which}?`,
    onServer() ? `This takes ${it} off the CaveCAD server for everyone the cave is shared with.` : `This takes ${it} out of the cave on this device.`,
    home && isDesktop()
      ? isMobile()
        ? `${file} in the cave’s scans folder ${one ? 'is' : 'are'} deleted too.`
        : `${file} in the cave’s scans folder ${one ? 'goes' : 'go'} to the ${windows ? 'Recycle Bin' : 'Trash'}.`
      : home
        ? `${file} in the cave’s scans folder ${one ? 'stays' : 'stay'}: delete ${it} there too, or ${one ? 'it comes' : 'they come'} back when the folder is read.`
        : '',
    !placed ? '' : one ? 'It is matched to stations and will stop showing in the views.' : `${placed} of these pages ${placed === 1 ? 'is' : 'are'} matched to stations and will stop showing in the views.`,
    'Undo does not bring a deleted page back.',
  ];
  const opened = cave.opened;
  if (!(await ask(say.filter(Boolean).join('\n\n'))) || cave.opened !== opened) return false;
  await deletePages(paths);
  return true;
}

/** Deletes everything in these folders after asking. A folder that was out of Scans and is empty now loses its mark. */
export async function deleteFolders(lines: ScanFolder[]): Promise<void> {
  const paths = lines.flatMap((l) => l.pages);
  const pagesOf = `${paths.length} page${paths.length === 1 ? '' : 's'}`;
  if (!(await deleteAsked(paths, lines.length === 1 ? `“${lines[0].path || 'Not in a folder'}” (${pagesOf})` : `${lines.length} folders (${pagesOf})`))) return;
  const left = new Set(folderLines().filter((l) => l.pages.length).map((l) => l.path));
  const done = lines.filter((l) => l.off && !left.has(l.path)).map((l) => l.path);
  if (done.length) takeOut(done, false);
}
