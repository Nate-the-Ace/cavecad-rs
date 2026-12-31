import { folderOff, scanFolders, isDerived, isHiddenPage, pageOf, photoNames, shownPages, countDone, filesUnder, foldersOf, scanKind, treeRows, withoutComplete } from '../src/lib/scan-tree.ts';

let bad = 0;
const ok = (c: boolean, m: string) => { if (!c) { bad++; console.log('FAIL', m); } };

ok(scanKind('a/p1.PNG') === 'image' && scanKind('x.jpeg') === 'image' && scanKind('s.pdf') === 'pdf', 'images and pdfs are scans');
ok(scanKind('notes.txt') === null && scanKind('.DS_Store') === null && scanKind('a/.hidden/p.png') === null && scanKind('__MACOSX/p.png') === null, 'other files and system junk are not');

const paths = ['2025/trip 2/p10.png', '2025/trip 2/p2.png', '2025/trip 10/p1.png', 'cover.jpg', 'readme.txt', '2025/.DS_Store'];
const rows = treeRows(paths, new Set());
ok(rows.map((r) => r.name).join('|') === '2025|trip 2|p2.png|p10.png|trip 10|p1.png|cover.jpg', 'folders first, numbers read as numbers: ' + rows.map((r) => r.name).join('|'));
ok(rows[0].count === 3 && rows[1].count === 2 && rows[1].depth === 1 && rows[2].depth === 2, 'counts and depth');
const closed = treeRows(paths, new Set(['2025/trip 2']));
ok(closed.length === rows.length - 2 && closed.find((r) => r.path === '2025/trip 2')?.collapsed === true, 'a collapsed folder hides what is in it');
ok(treeRows(paths, new Set(), 'P1').map((r) => r.name).join('|') === '2025|trip 2|p10.png|trip 10|p1.png', 'the filter keeps matching scans and their folders');
ok(treeRows([], new Set()).length === 0, 'empty folder');

const inTrip = filesUnder(paths, '2025/trip 2');
ok(inTrip.length === 2 && filesUnder(paths, '2025').length === 3 && filesUnder(paths, 'cover.jpg').length === 0, 'files under a folder, at every level');
const done = new Set(['2025/trip 2/p2.png', '2025/trip 2/p10.png']);
ok(countDone(filesUnder(paths, '2025'), done) === 2, 'complete count for a folder');
const open = withoutComplete(treeRows(paths, new Set()), done, paths).map((r) => r.name).join('|');
ok(open === '2025|trip 10|p1.png|cover.jpg', 'complete scans and finished folders drop out: ' + open);
ok(withoutComplete(treeRows(paths, new Set()), new Set(), paths).length === rows.length, 'nothing complete, nothing dropped');

ok(foldersOf(paths).join('|') === '2025|2025/trip 10|2025/trip 2', 'every folder at every level: ' + foldersOf(paths).join('|'));
ok(foldersOf(paths, '2025/trip 2').join('|') === '2025/trip 2' && foldersOf(paths, '2025').length === 3, 'folders under one');

ok(isDerived('Trimmed/a.png') && isDerived('2024/trimmed/b.png') && isDerived('x/TRIMMED/y/z.png'), 'anything inside a Trimmed folder is for the views');
ok(!isDerived('2024/Trimmed Notes/a.png') && !isDerived('trimmed.png') && !isDerived('a/b.png'), 'only a folder named exactly Trimmed');
const withTrim = ['2024/p1.png', 'Trimmed/p1_TRIMMED_x1_y2.png', '2024/Trimmed/q.png'];
ok(treeRows(withTrim, new Set()).map((r) => r.path).join('|') === '2024|2024/p1.png', 'trimmed pages are not in the tree');
ok(filesUnder(withTrim, '2024').length === 1 && foldersOf(withTrim).join('|') === '2024', 'not counted, not in the folders');

// ---- hidden pages: out of sight, never gone ----
const hid = new Set(['2025/trip 2/p2.png', 'cover.jpg']);
ok(shownPages(paths, hid).join('|') === '2025/trip 2/p10.png|2025/trip 10/p1.png|readme.txt|2025/.DS_Store', 'hidden pages are left out: ' + shownPages(paths, hid).join('|'));
ok(shownPages(paths, new Set()) === paths, 'nothing hidden: the same list');
ok(isHiddenPage('2025/trip 2/p2.png|#3', hid) && pageOf('a.png|#3') === 'a.png' && pageOf('a.png|#1') === 'a.png|#1', 'a second sketch on a hidden page is hidden with it');
const offs = new Set(['2025/trip 2/', '24/']);
ok(isHiddenPage('2025/trip 2/new.png', offs) && isHiddenPage('24/a/b.png|#2', offs) && !isHiddenPage('2025/trip 20/p.png', offs), 'a folder out of Scans takes every page under it, new ones too, and no folder of a like name');
ok(folderOff('24/a/b.png', new Set(['24/a/', '24/'])) === '24', 'the outermost folder is the one that counts');
const held = [{ path: 's/24/a.png', size: 2, here: true, server: true }, { path: 's/24/x/b.png', size: 3, here: false, server: true }, { path: 's/3/c.png', size: 5, here: true, server: false }, { path: 'top.png', size: 1, here: true, server: false }];
const said = (l: ReturnType<typeof scanFolders>) => l.map((f) => `${f.path}:${f.pages.length}:${f.size}:${f.here}/${f.server}${f.off ? ':off' : ''}`).join('|');
ok(said(scanFolders(held, [])) === ':1:1:1/0|s/3:1:5:1/0|s/24:1:2:1/1|s/24/x:1:3:0/1', 'each folder with its pages: ' + said(scanFolders(held, [])));
ok(said(scanFolders(held, ['s/24', 's/24/x', 'empty'])) === ':1:1:1/0|empty:0:0:0/0:off|s/3:1:5:1/0|s/24:2:5:1/2:off', 'a folder out of Scans is one line, and stays listed when empty: ' + said(scanFolders(held, ['s/24', 's/24/x', 'empty'])));
ok(isHiddenPage('2025\\trip 2\\p2.png', hid) && !isHiddenPage('2025/trip 2/p10.png', hid), 'paths are compared as the cave keeps them');
ok(paths.length === 6, 'and the list itself is untouched');
ok(photoNames(['image.jpg', 'IMG_0042.jpeg', 'image.jpg'], []).join() === 'Photo 1.jpg,IMG_0042.jpeg,Photo 2.jpg', 'two photos just taken on an iPad are two pages');
ok(photoNames(['image.jpg'], ['photo 1.jpg', 'Photo 2.jpg'])[0] === 'Photo 3.jpg', 'and never take the place of one already there');

if (bad) process.exit(1);
console.log('scan tree ok');
