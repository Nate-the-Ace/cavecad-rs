// Every user-facing function of the app and what its automation story is. A node test (tests/automation.check.ts)
// fails when a ribbon button is missing here, so a new feature cannot ship without deciding. `action` is the id in
// an actions-*.ts file; `uiOnly` says why a person has to do it; `phase` is the roadmap phase that builds it
// (docs/superpowers/specs/2026-12-01-automation-mcp-design.md).

export interface InventoryEntry {
  label: string;
  where: string;
  phase: number;
  action?: string;
  uiOnly?: string;
}

/** The newest phase whose actions exist. Raise it when a phase lands; entries up to it must be covered. */
export const BUILT_PHASE = 1;

export const INVENTORY: InventoryEntry[] = [
  // ribbon: File group
  { label: 'Caves', where: 'ribbon Home > File', phase: 1, action: 'shelf.show' },
  { label: 'New', where: 'ribbon Home > File', phase: 1, action: 'cave.new' },
  { label: 'Open', where: 'ribbon Home > File', phase: 1, action: 'cave.openFile' },
  { label: 'Save a copy', where: 'ribbon Home > File', phase: 1, action: 'cave.export' },
  { label: 'Folder', where: 'ribbon Home > File', phase: 1, uiOnly: 'chooses a folder in a system dialog; a cave made with cave.new keeps itself on the shelf' },
  // ribbon: other groups, built in later phases
  { label: 'Surface Data', where: 'ribbon Home', phase: 5 },
  { label: 'Pick entrance', where: 'ribbon Home', phase: 5 },
  { label: 'Imperial', where: 'ribbon View', phase: 1, action: 'settings.set' },
  { label: 'Metric', where: 'ribbon View', phase: 1, action: 'settings.set' },
  { label: 'Settings', where: 'ribbon View', phase: 5 },
  { label: 'Depth shading', where: 'ribbon View', phase: 5 },
  { label: 'Lock view', where: 'ribbon View', phase: 5 },
  { label: 'Reset', where: 'ribbon View', phase: 5 },
  { label: 'In-Cave Survey', where: 'ribbon Survey', phase: 2 },
  { label: 'Scans', where: 'ribbon', phase: 5 },
  { label: 'Symbols', where: 'ribbon', phase: 3 },
  { label: 'Boulder brush', where: 'ribbon Draw', phase: 3 },
  { label: 'Rubble brush', where: 'ribbon Draw', phase: 3 },
  { label: 'Rock halo', where: 'ribbon Draw', phase: 3 },
  { label: 'Ink style', where: 'ribbon Draw', phase: 3 },
  { label: 'Done', where: 'ribbon, a running command', phase: 3 },
  { label: 'Copy', where: 'ribbon, a selection', phase: 4 },
  { label: 'Delete', where: 'ribbon, a selection', phase: 4 },
  { label: 'Chat', where: 'ribbon', phase: 6 },
  { label: 'Rooms', where: 'ribbon', phase: 6 },
  // not ribbon buttons, but functions the phase covers
  { label: 'Shelf: open a cave', where: 'Cave Shelf', phase: 1, action: 'shelf.open' },
  { label: 'Shelf: open a sample', where: 'Cave Shelf', phase: 1, action: 'shelf.openSample' },
  { label: 'Shelf: list caves', where: 'Cave Shelf', phase: 1, action: 'shelf.list' },
  { label: 'Shelf: remove a cave', where: 'Cave Shelf > Remove', phase: 1, action: 'shelf.remove' },
  { label: 'Shelf: put away', where: 'Cave Shelf', phase: 1, action: 'shelf.close' },
  { label: 'Import survey data', where: 'ribbon Home > Import', phase: 1, action: 'cave.import' },
  { label: 'Export', where: 'ribbon Home > Export', phase: 1, action: 'cave.export' },
  { label: 'Close the cave', where: 'Cave Shelf > Start empty', phase: 1, action: 'cave.close' },
  { label: 'Keep the cave', where: 'autosave and Folder', phase: 1, action: 'cave.save' },
  { label: 'Undo', where: 'every panel toolbar', phase: 1, action: 'history.undo' },
  { label: 'Redo', where: 'every panel toolbar', phase: 1, action: 'history.redo' },
  { label: 'What is on screen', where: 'the whole window', phase: 1, action: 'state.describe' },
  { label: 'Privacy gate and landing', where: 'first run', phase: 1, action: 'app.gate' },
  { label: 'Accept the policy', where: 'Privacy gate', phase: 1, action: 'app.acceptPolicy' },
  { label: 'Replay tutorial', where: 'user menu', phase: 1, action: 'app.startTour' },
  { label: 'Skip tutorial', where: 'tutorial popup', phase: 1, action: 'app.skipTour' },
  { label: 'Units and theme', where: 'View tab', phase: 1, action: 'settings.get' },
  { label: 'Sign in', where: 'user menu', phase: 6, uiOnly: 'needs the person: a password or a Google prompt' },
];
