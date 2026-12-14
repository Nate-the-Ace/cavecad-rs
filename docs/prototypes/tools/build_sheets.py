#!/usr/bin/env python3
"""Builds docs/prototypes/registry-sheets-mockup.html (piece 4: viewframes, section grids, sheets, rock halo).

Run from the repo root:  python3 docs/prototypes/tools/build_sheets.py docs/prototypes docs/prototypes/tools/tmpl_sheets.html
Same approach as build_survey_drawn.py: the tab strip and the Undo/Done group are captured from the dev build
(ribbon-registry-snaps/*.html, styled by ribbon-registry-snaps/app.css); the registry groups are drawn with the same
classes RegistryGroup uses.
"""
import re, sys
D = sys.argv[1]  # docs/prototypes
SN = f'{D}/ribbon-registry-snaps'


def load(n): return open(f'{SN}/{n}.html').read()


def parts(n):
    h = load(n)
    nav = re.search(r'<nav class="tabs.*?</nav>', h, re.S).group(0)
    secs = re.findall(r'<section class="svelte-r6mtbs">.*?</section>', h, re.S)
    d = {}
    for s in reversed(secs):
        name = re.search(r'<div class="gname[^"]*">([^<]*)</div>', s).group(1)
        if name in d: break
        d[name] = s
    return nav, d


def rename(sec, new): return re.sub(r'(<div class="gname[^"]*">)[^<]*(</div>)', lambda m: m.group(1) + new + m.group(2), sec)
def tab(nav, title): return re.sub(r'(data-tour="tab-context"[^>]*>)[^<]*(<)', lambda m: m.group(1) + title + m.group(2), nav)
def header(nav, secs): return f'<header class="svelte-r6mtbs">{nav}<div class="bar svelte-r6mtbs">{"".join(secs)}</div></header>'


# ---- registry cells drawn the way RegistryGroup draws them ----
NW = lambda n: ' nw' if n else ''
def sec(name, inner): return f'<section class="svelte-r6mtbs"><div class="btns svelte-r6mtbs">{inner}</div> <div class="gname svelte-r6mtbs">{name}</div></section>'
def grid(cols, *cells): return f'<div class="grid svelte-1wy4fr" style="--cols: {cols};">{"".join(cells)}</div>'


def c_select(label, value, options=(), new=False, various=False, w=None, dis=False, title=''):
    opts = ('<option selected>VARIOUS</option>' if various else '') + ''.join(
        f'<option{"" if various or o != value else " selected"}>{o}</option>' for o in ([value] if value not in options and not various else []) + list(options))
    st = f' style="width:{w}px"' if w else ''
    t = f' title="{title}"' if title else ''
    return f'<span class="cell svelte-1wy4fr{NW(new)}{" dis" if dis else ""}"{t}><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <select class="svelte-1wy4fr"{st}>{opts}</select></label></span>'


def c_text(label, value, new=False, various=False, w=150, ph=None, linked=False):
    p = 'VARIOUS' if various else (ph if ph is not None else label)
    cls = 'svelte-mej1z5' + (' linked' if linked else '')
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <input type="text" class="{cls}" value="{"" if various else value}" placeholder="{p}" style="width:{w}px"></label></span>'


def c_check(label, on=False, new=False):
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="chk svelte-1wy4fr"><input type="checkbox" class="svelte-1wy4fr"{" checked" if on else ""}><span>{label}</span></label></span>'


def c_info(label, value):
    return f'<span class="cell svelte-1wy4fr nw info-c"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <span class="ro">{value}</span></label></span>'


def c_angle(label, value, new=False, various=False, dis=False):
    v = '' if various else value
    ph = ' placeholder="VARIOUS"' if various else ''
    return f'<span class="cell svelte-1wy4fr{NW(new)}{" dis" if dis else ""}"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <input type="text" class="svelte-mej1z5" value="{v}"{ph} style="width:52px;text-align:right">°</label></span>'


def c_range(label, value, lo, hi, step, shown, new=False):
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><label class="num svelte-1wy4fr"><span class="svelte-1wy4fr">{label}</span> <input type="range" class="svelte-1wy4fr" min="{lo}" max="{hi}" step="{step}" value="{value}" style="width:150px"> <span class="muted svelte-1wy4fr">{shown}</span></label></span>'


def c_seg(label, choices, on, new=False):
    b = ''.join(f'<button class="small{" mixed" if on == "mixed" else ""}"{" aria-pressed=\"true\"" if c == on else ""}>{c}</button>' for c in choices)
    return f'<span class="cell svelte-1wy4fr{NW(new)}"><span class="lb2">{label}</span> {b}</span>'


def toggles(cols, items, new=True):
    """Shows toggles: (label, state) with state 'on', 'off' or 'mixed'. Pressed = shown."""
    b = ''.join(f'<button class="tbtn{" mixed" if s == "mixed" else ""}"{" aria-pressed=\"true\"" if s == "on" else ""} title="{"Shown" if s == "on" else "Hidden" if s == "off" else "Shown in some, hidden in others (VARIOUS)"}">{l}</button>' for l, s in items)
    return f'<div class="tgrid{NW(new)}" style="--cols:{cols}">{b}</div>'


ICON = {
    'lock': '<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>',
    'unlock': '<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 9.9-1"/>',
    'focus': '<path d="M8 3H5a2 2 0 0 0-2 2v3M21 8V5a2 2 0 0 0-2-2h-3M3 16v3a2 2 0 0 0 2 2h3M16 21h3a2 2 0 0 0 2-2v-3"/>',
    'trash': '<path d="M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>',
    'refresh': '<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>',
    'pick': '<path d="M9 11l3 3L22 4"/><path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/>',
    'add': '<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M12 8v8M8 12h8"/>',
    'portrait': '<rect x="6" y="2" width="12" height="20" rx="1"/>',
}


def tool(icon, label, new=False, title='', pressed=False, dis=False):
    t = f' title="{title}"' if title else ''
    p = ' aria-pressed="true" style="background:var(--accent-bg);outline:1px solid var(--accent)"' if pressed else ''
    d = ' disabled' if dis else ''
    return f'<button class="tool svelte-r6mtbs{NW(new)}"{t}{p}{d}><span class="ico svelte-r6mtbs"><svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{ICON[icon]}</svg></span> <span class="svelte-r6mtbs">{label}</span></button>'


def what(name, a, b): return sec(name, f'<div class="what svelte-1wy4fr"><span class="svelte-1wy4fr">{a}</span> <span class="muted svelte-1wy4fr">{b}</span></div>')
def ribbon(h, caption, notes='', after=''):
    return f'<figure><figcaption>{caption}</figcaption><div class="frame">{h}</div>{after}{notes}</figure>'


nav, tl = parts('today-leg')
UNDO_DONE = tl['Mark'].replace('survey edits', 'sheet edits')


def actions(*tools_before_done, undo=True):
    s = UNDO_DONE if undo else re.sub(r'<div class="undo svelte-ff9fzr">.*?</div>', '', UNDO_DONE, count=1, flags=re.S)
    s = s.replace('<button class="tool svelte-ff9fzr">', ''.join(tools_before_done) + '<button class="tool svelte-ff9fzr">', 1)
    return rename(s, 'Actions')


SCALES = ['1" = 10 ft', '1" = 20 ft', '1" = 25 ft', '1" = 30 ft', '1" = 40 ft', '1" = 50 ft', '1" = 60 ft', '1" = 80 ft', '1" = 100 ft', '1:100', '1:200', '1:250', '1:500']
PAPERS = ['ANSI A -- 11 x 8.5', 'ANSI B -- 17 x 11', 'ANSI C -- 22 x 17', 'ARCH C -- 24 x 18', 'ANSI D -- 34 x 22', 'ISO A4 -- 297 x 210 mm', 'ISO A3 -- 420 x 297 mm']
TRIPS = ['Nov 29 · Lower Pitfall', 'Dec 6 · Upper series', 'Oct 18 · Survey 13']
FAMILIES = ['Walls', 'Centreline', 'Linework', 'Passage lines', 'Geology', 'Annotation', 'Symbols', 'Other']


def frame_group(scale, custom, twist, locked, label=None, various_scale=False, various_twist=False, lock_state=None):
    lock = lock_state or ('on' if locked else 'off')
    lockbtn = f'<span class="cell svelte-1wy4fr nw"><button class="tbtn{" mixed" if lock == "mixed" else ""}"{" aria-pressed=\"true\"" if lock == "on" else ""} title="Locked: the scale, turn and view stay; the frame can still be moved and resized">{"Locked" if lock == "on" else "Lock"}</button></span>'
    cells = [c_select('Scale', scale, SCALES, new=True, various=various_scale, w=92, dis=locked, title='Locked: unlock to change' if locked else ''),
             c_text('1:N', custom, new=True, various=various_scale, w=58, ph='1:N'),
             c_angle('Twist', twist, new=True, various=various_twist, dis=locked), lockbtn]
    if label is not None: cells.append(c_text('Label', label, new=True, w=84))
    return sec('Frame', grid(3 if label is not None else 2, *cells))


# 1. one viewframe
f1 = ribbon(header(tab(nav, 'Viewframe'), [
    what('Viewframe', 'Detail 1', 'Sheet 2 · map · 1" = 20 ft'),
    frame_group('1" = 20 ft', '1:240', '0', False, label='Detail 1'),
    sec('Shows', toggles(4, [(f, 'off' if f == 'Symbols' else 'on') for f in FAMILIES])),
    actions(tool('focus', 'Focus inside', title='Work inside the frame: drag pans its map, the wheel zooms it (or double-click inside). Esc comes back out'),
            tool('trash', 'Delete', title='Delete this viewframe (one undo step)')),
]), 'One viewframe: “Detail 1” on Sheet 2',
    '<ul><li>Drawn from the registry now (the Viewframe tab retires). <b>Frame</b>: Scale (the scale list in the View tab\'s units first, as today), <b>1:N</b> typed (also <code>1" = 20 ft</code>), <b>Twist</b> (degrees counter-clockwise, about the frame\'s middle), <b>Lock</b>, <b>Label</b> (one frame only).</li>'
    '<li><b>Shows</b> (new): one button per family; pressed = shown through this frame. Walls and Centreline are the survey\'s own; the rest are the Draw tab\'s families plus Symbols. Here symbols are hidden in the detail.</li>'
    '<li>The box on the paper and the map point at its middle stay geometry: drag the frame, its grips, or work inside it.</li></ul>')

# 2. two viewframes, VARIOUS scale
f2 = ribbon(header(tab(nav, 'Viewframes (2)'), [
    what('Selection', '2 viewframes', 'Sheet 2 · Main, Detail 1'),
    frame_group('', '', '0', False, various_scale=True),
    sec('Shows', toggles(4, [(f, 'mixed' if f == 'Symbols' else 'on') for f in FAMILIES])),
    actions(tool('trash', 'Delete', title='Delete both viewframes (one undo step). A sheet keeps at least one frame')),
]), 'Two viewframes picked with Shift-click: Main (1" = 40 ft) and Detail 1 (1" = 20 ft)',
    '<ul><li>Scale and 1:N read <b>VARIOUS</b>; picking a scale sets it on both, one undo step on the sheet\'s history. Twist is 0 on both, so it shows 0.</li>'
    '<li>No Label (one frame only), no Focus inside (one frame only). <b>Symbols</b> is shown in Main and hidden in Detail 1: dashed (VARIOUS); a press shows it in both.</li></ul>')

# 3. a section cell
f3 = ribbon(header(tab(nav, 'Section cell'), [
    what('Section cell', 'B23', 'Sections · sheet S1'),
    sec('Frame', grid(2, f'<span class="cell svelte-1wy4fr nw"><button class="tbtn" title="Lock">Lock</button></span>')),
    sec('Shows', toggles(2, [('LRUD ticks', 'on'), ('Station mark', 'off')])),
    sec('Info', grid(1, c_info('Scale', '1:50 (the grid\'s)'), c_info('Grid', 'Sections · 14 cells'))),
    actions(tool('trash', 'Delete', title='Take this cell off its sheet (the sheet is then kept by hand when the grid is laid out again)')),
]), 'One cell of a section grid (a section viewframe)',
    '<ul><li>A cell is a viewframe too, but its scale and turn come from its grid: <b>Info</b> rows, not settings. Its own <b>Shows</b> are the two things a cell draws for itself (LRUD ticks, station mark).</li>'
    '<li>Changing a cell marks its sheet as changed by hand, as today: Regenerate keeps that sheet.</li></ul>')

# 4. one section grid
title_grp = lambda various=False: sec('Title block', grid(2,
    c_text('Cave name', '', new=True, w=96, ph='Pitfall Cave', linked=True, various=various),
    c_text('Location', 'Pulaski Co., KY', new=True, w=96),
    c_text('Surveyed by', '', new=True, w=96, ph='A. Ruiz, N. S.', linked=True),
    c_text('Date', '', new=True, w=96, ph='Oct–Dec 2026', linked=True))
    + ' <button class="small nwb" title="Every field of the title block" style="align-self:center">All fields…</button>')
f4 = ribbon(header(tab(nav, 'Section grid'), [
    what('Section grid', 'Sections', '14 cells on 3 sheets'),
    sec('Sections', grid(1, c_seg('Which', ['All sketched', 'By trip', 'Picked'], 'By trip', new=True), c_select('Trip', TRIPS[0], TRIPS, new=True, w=150))),
    sec('Paper', grid(2, c_select('Paper', PAPERS[1], PAPERS, new=True, w=118), c_select('Scale', 'Best fit: 1:50', ['Best fit: 1:50'] + SCALES, new=True, w=104),
                      f'<span class="cell svelte-1wy4fr nw"><button class="tbtn">Portrait</button></span>')),
    sec('Shows', toggles(3, [('Label', 'on'), ('LRUD ticks', 'on'), ('Station mark', 'on'), ('Border', 'off'), ('Title block', 'on')])),
    title_grp(),
    actions(tool('pick', 'Pick stations', title='Tick stations in the Sheet panel or click them on the map (Which becomes Picked)'),
            tool('refresh', 'Regenerate', title='Lay the grid out again (sheets you changed by hand are kept)'),
            tool('trash', 'Delete grid', new=True, title='Delete the grid and its sheets (one undo step)')),
]), 'One section grid, picked from the Sheet panel\'s list',
    '<ul><li>Everything the Section grid tab had, now registry settings: <b>Which</b> sections and their <b>Trip</b>; <b>Paper</b>, <b>Scale</b> (Best fit names what it chose), <b>Portrait</b>; <b>Shows</b> for the cell extras and the title block; the <b>Title block</b>\'s words (new: there was no way to type them for a grid).</li>'
    '<li>A field that follows the notebook is empty with the notebook\'s words in blue as its placeholder. Typing makes it yours; clearing it follows the notebook again. <b>All fields…</b> opens the other eight.</li>'
    '<li>Every change lays the grid out again, one undo step, as today. Pick stations, Regenerate and Delete grid are actions.</li></ul>',
    after='<div class="pop"><h4>All fields… (the Title block group\'s fold-out; the phone lists them all)</h4>'
    + ''.join(f'<span class="lb">{l}</span><input value="{v}" placeholder="{p}"{" class=linked" if k else ""}><span class="lk{" on" if k else ""}">{"follows notebook" if k else ("typed" if v else "")}</span>' for l, v, p, k in [
        ('Cave name', '', 'Pitfall Cave', True), ('Location', 'Pulaski Co., KY', '', False), ('Surveyed by', '', 'A. Ruiz, N. S.', True),
        ('Cartography by', 'N. S.', '', False), ('Date', '', 'Oct–Dec 2026', True), ('Survey method', 'DistoX2, Grade 5', '', False),
        ('Length', '', '2,140 FT', True), ('Depth', '', '182 FT', True), ('Personnel', '', 'A. Ruiz, N. S., K. Lee', True),
        ('Survey code', 'PIT', '', False), ('Copyright', '© 2026 Pulaski Grotto', '', False), ('Legend note', '', '', False)])
    + '</div>')

# 5. one sheet
f5 = ribbon(header(tab(nav, 'Sheet'), [
    what('Sheet', 'Sheet 2', '3 viewframes · ANSI B'),
    sec('Name', grid(1, c_text('Name', 'Sheet 2', new=True, w=96))),
    sec('Paper', grid(2, c_select('Paper', PAPERS[1], PAPERS, new=True, w=118),
                      f'<span class="cell svelte-1wy4fr nw"><button class="tbtn">Portrait</button></span>',
                      f'<span class="cell svelte-1wy4fr nw"><label class="chk svelte-1wy4fr"><input type="checkbox" class="svelte-1wy4fr" checked><span>Band for the title</span></label></span>')),
    title_grp(),
    actions(tool('add', 'Add viewframe', title='A window onto the map at twice the detail, in the sheet\'s free space'),
            tool('trash', 'Delete sheet', new=True, title='Delete this sheet (one undo step)')),
]), 'One sheet of your own (picked from the list, or by clicking its empty paper)',
    '<ul><li><b>Name</b> (one sheet only; it is also the title block\'s Sheet line). An empty name, or one another sheet has, is refused and the field goes back.</li>'
    '<li><b>Paper</b>, <b>Portrait</b>, <b>Band for the title</b>. A frame that filled the paper\'s usable box is fitted to the new box; other frames keep their size and are moved back onto the paper if they fall off. Maps do not move.</li>'
    '<li>The title block, scale bars and north arrows stay generated (placed by the sheet); only their words are settings.</li></ul>')

# 6. the halo
f6 = ribbon(header(tab(nav, 'Rock halo'), [
    what('Rock halo', 'Rock halo', 'every view · kept in the cave'),
    sec('Halo', grid(1, c_check('Show', True), c_range('Distance', 6, 1, 60, 1, '20 ft'), c_range('Fade', 0.5, 0, 1, 0.05, 'even'))),
    actions(undo=True),
]), 'The rock halo (View tab › Rock halo › Settings)',
    '<ul><li>Same three settings, now kept <b>in the cave</b>, so every device opening it shows the same halo, and a change is one undo step (the cave settings\' history) that reaches the others when they sync.</li>'
    '<li>The first time a cave without halo settings is opened on a device whose own halo settings differ from the defaults, that device\'s values are copied into the cave once.</li></ul>')

# ---- phone ----
def prow(lb, inner, new=False): return f'<div class="row"><span class="lb"><span class="marklbl{" nw lbdot" if new else ""}">{lb}</span></span>{inner}</div>'
def psel(v, o=()): return '<select>' + (f'<option selected>{v}</option>' if v not in o else '') + ''.join(f'<option{" selected" if x == v else ""}>{x}</option>' for x in o) + '</select>'
def ptog(items): return '<div class="btnrow" style="display:grid;grid-template-columns:1fr 1fr">' + ''.join(f'<button class="pbtn"{" aria-pressed=\"true\"" if s == "on" else ""}>{l}</button>' for l, s in items) + '</div>'


paper_svg = '''<svg viewBox="0 0 360 230" preserveAspectRatio="xMidYMid meet"><rect width="360" height="230" fill="var(--panel-2)"/>
  <rect x="20" y="18" width="320" height="200" fill="#fff"/><rect x="30" y="28" width="300" height="140" fill="none" stroke="#333" stroke-width="1"/>
  <path d="M50 140 C90 110,130 100,170 104 C210 80,250 70,300 60" fill="none" stroke="#333" stroke-width="1.4"/><path d="M50 158 C90 132,130 126,170 128 C210 104,250 96,300 88" fill="none" stroke="#333" stroke-width="1.4"/>
  <rect x="214" y="104" width="108" height="58" fill="#fff" stroke="#188cff" stroke-width="2"/><text x="214" y="100" font-size="9" fill="#333">Detail 1</text>
  <path d="M222 150 C250 130,280 126,316 118" fill="none" stroke="#333" stroke-width="1.6"/>
  <rect x="30" y="176" width="300" height="34" fill="none" stroke="#333" stroke-width=".8"/><text x="40" y="196" font-size="10" fill="#333">PITFALL CAVE · Sheet 2</text></svg>'''
appbar = '<div class="appbar"><span class="pill">Survey</span><span class="pill">Sketch</span><span class="pill on">Sheet</span><span class="pill">Cave</span></div>'
phone_frame = f'''<div class="phn tall" style="height:890px"><div class="status">9:41</div>{appbar}<div class="canvas">{paper_svg}
<div class="strip"><header><strong>Viewframe</strong><span class="what">Detail 1 · Sheet 2 · 1" = 20 ft</span><button class="done">Done</button></header><div class="body">
<div class="gh">Frame</div>{prow('Scale', psel('1" = 20 ft', SCALES), True)}{prow('1:N', '<input value="1:240">', True)}{prow('Twist', '<input class="n" value="0"><span class="unit">°</span>', True)}
<label class="row pchk"><input type="checkbox"><span class="marklbl nw lbdot">Locked</span></label>{prow('Label', '<input value="Detail 1">', True)}
<div class="gh">Shows</div>{ptog([(f, 'off' if f == 'Symbols' else 'on') for f in FAMILIES])}
<div class="btnrow" style="margin-top:6px"><button class="pbtn">Delete</button><button class="pbtn">Undo</button></div>
</div></div></div></div>'''
phone_two = phone_frame.replace('<strong>Viewframe</strong><span class="what">Detail 1 · Sheet 2 · 1" = 20 ft</span>', '<strong>Multiple</strong><span class="what">2 viewframes · Sheet 2</span>') \
    .replace(prow('Scale', psel('1" = 20 ft', SCALES), True), prow('Scale', psel('VARIOUS', SCALES), True)).replace(prow('1:N', '<input value="1:240">', True), prow('1:N', '<input placeholder="VARIOUS">', True)) \
    .replace(prow('Label', '<input value="Detail 1">', True), '').replace('<button class="pbtn">Symbols</button>', '<button class="pbtn mixed">Symbols</button>') \
    .replace('<rect x="30" y="28" width="300" height="140" fill="none" stroke="#333" stroke-width="1"/>', '<rect x="30" y="28" width="300" height="140" fill="none" stroke="#188cff" stroke-width="2"/>')

media = open(f'{D}/media-registry-mockup.html').read().split('\n')
start = next(i for i, l in enumerate(media) if 'phones ----' in l)
end = next(i for i, l in enumerate(media) if '.phn .sel-ring' in l)
phone_css = '\n'.join(media[start:end + 1])

BY = '<span class="by">decided by Claude, for review</span>'
GIVEN = '<span class="by n">given</span>'
DECIDED = [
    (GIVEN, '<b>Four new kinds of picked thing</b> in the registry: viewframe, section grid, sheet, rock halo. Viewframes and section grids can be several at once (Shift-click in the Sheet panel); a sheet is picked from the Sheet panel\'s sheet list. Each gets the standard picked-things tab (What, registry groups, Actions) and the phone strip. The Halo, Viewframe and Section grid tabs retire; their actions move to Actions.'),
    (GIVEN, '<b>Viewframe</b>: Scale (list + typed 1:N; several: the same scale on all), Locked, Twist, Label (one frame only), Shows (hidden kinds as one toggle per family). The box and the map point at its middle stay geometry. A section cell takes scale and turn from its grid (read-only Info).'),
    (GIVEN, '<b>Section grid</b>: Which sections (all / trip / picked), Trip, Scale (0 = best fit), Paper, Turned, Title block on, cell extras (label, LRUD, mark, border), the title block\'s words. Picked stations stay the checklist / map-pick action.'),
    (GIVEN, '<b>Sheet</b>: Name (one only), Paper, Turned, Band, the title block\'s words. The furniture pieces stay generated.'),
    (GIVEN, '<b>Rock halo</b> moves from this device\'s storage into the cave (Setting entities), so every device shows the same halo; the first open of a cave copies the device\'s values in once.'),
    (GIVEN, '<b>Cave-wide preferences</b> (units, grid, snap, view options, drawing scale) are not object settings and stay out. So does the Sheets tab\'s <b>quick sheet</b> (paper, scale, words kept on this machine): it is a print set-up, not a thing in the cave.'),
    (BY, '<b>Groups.</b> New <code>GROUPS</code>: <b>Frame</b>, <b>Sections</b>, <b>Paper</b>, <b>Shows</b>, <b>Title block</b>, <b>Halo</b>, placed after Leader and before Dimensions (no picked kind has both sets, so the order only matters within this piece). Sheet Name uses piece 2\'s <b>Name</b> group; read-only rows use piece 1\'s <b>Info</b>.'),
    (BY, '<b>Picking.</b> Frames are Shift-clicked on the shown sheet; showing another sheet lets go of them. Frames, sheets and section grids never mix with each other or with Map picks (picking one kind lets go of the rest), so no tab ever offers a setting that half the pick lacks. The halo is always alone. The sheet chooser becomes a list: your sheets, then one row per section grid (its sheets under it); click shows and picks, Shift-click adds a row of the same kind. Clicking a sheet\'s empty paper picks the sheet (today it lets go); Escape lets go.'),
    (BY, '<b>A section grid\'s sheets</b> pick their grid, as today: they have no Sheet tab of their own (their name and paper are the grid\'s). A sheet a person changed by hand still picks its grid.'),
    (BY, '<b>Section cells</b> are viewframes with Scale and Twist as Info, no Label (the grid writes the station label), Lock kept, and Shows of LRUD ticks and Station mark (the per-frame keys the sheet drawing already reads). A change marks the sheet as hand-changed, as today, and the tab says that Regenerate will keep it.'),
    (BY, '<b>Locked frames.</b> Scale, 1:N and Twist are greyed with “Locked: unlock to change”. With several picked and only some locked, a change skips the locked ones and a note says how many kept theirs. <code>Prop</code> gains <code>disabled?(s)</code> (a reason or null).'),
    (BY, '<b>Scale</b> keeps today\'s list (the View tab\'s units first, <code>orderedScales</code>) and shows “1:N (custom)” for an unlisted one. Typed: <code>1:240</code>, <code>240</code> or <code>1" = 20 ft</code>; N must be 10–100 000 (the drawing-scale range). Several picked: one value set on all (scales are not shifted by an amount).'),
    (BY, '<b>Twist</b> is degrees counter-clockwise as stored, kept in −180…180, turning about the frame\'s middle (the map point there stays). Several: one value set on all, VARIOUS when they differ.'),
    (BY, '<b>Shows</b> has eight buttons, pressed = shown: Walls (<code>passage-wall</code>), Centreline (<code>centerline</code>), the Draw tab\'s families (Linework, Passage lines, Geology and relief, Annotation, Other) and Symbols (every <code>sym-*</code>). A family button adds or removes all of its kinds in <code>hidden</code>; a family partly hidden reads VARIOUS. Stored per kind as today, so older versions read it; a kind added to a family later shows until the button is pressed again.'),
    (BY, '<b>Viewframe actions</b>: Focus inside (one map frame), Delete (one or several, never the last frame of a sheet, as today), the sheet history\'s Undo/Redo, Done.'),
    (BY, '<b>Which sections</b> is a three-way choice; Trip is greyed unless it is By trip, and choosing By trip with no trip set takes the first trip, as today. Several grids share Which and Trip; Pick stations needs one grid. Every grid change lays it out again in one undo step and reports sheets kept because they were changed by hand.'),
    (BY, '<b>The title block\'s words</b> are one registry setting per field (twelve; the Sheet line is the sheet\'s Name). The ribbon shows Cave name, Location, Surveyed by and Date; the rest are under the group\'s <b>All fields…</b> (new <code>Prop.more</code>); the phone lists all. A field that follows the notebook shows its words as the placeholder; typing makes it the person\'s (<code>title::edit</code>), clearing follows the notebook again (<code>title::relink</code>). For a grid it writes the grid (all its sheets and what it regenerates from); one field per write, so two people typing different fields both keep theirs.'),
    (BY, '<b>Sheet Name</b>: empty refused; a name another sheet has refused (the list would show two alike and the Sheet line would print twice).'),
    (BY, '<b>Paper, Portrait and Band</b> on a sheet: a frame that filled the old usable box is fitted to the new one; other frames keep their size and are moved back onto the paper if they would fall off; no map moves. Engine <code>sheetset::repaper</code>.'),
    (BY, '<b>Sheet actions</b>: Add viewframe (also stays on the panel\'s bar), Delete sheet (new; one undo step), Undo/Redo, Done. <b>Section grid actions</b>: Pick stations, Regenerate, Delete grid (new: its sheets and its kept settings, one undo step), Undo/Redo, Done.'),
    (BY, '<b>The halo is three Settings</b>: keys <code>halo</code> (Show), <code>halo-reach</code> (metres, 1–60) and <code>halo-fade</code> (0–1), each its own entity, so two devices changing Distance and Fade at the same time both keep theirs (one key holding all three would lose one). Missing keys read as today\'s defaults (on, 6 m, 0.5). Changes go on the <code>settings</code> history. The View tab\'s Rock halo button and the <code>view.halo</code> function write the cave too.'),
    (BY, '<b>Copying the device\'s halo in</b> happens once, on open, only when the cave has no halo keys, the cave can be edited, and this device\'s values differ from the defaults. It is a real edit (it syncs) but goes on no undo history: the person\'s first Undo must not undo something they did not do. A read-only cave shows its own values (or the defaults).'),
    (BY, '<b>File format.</b> No new field and no new kind: Setting entities exist, a new key is plain data every reader carries, and the sheet JSON gains no key. <b>No museum folder.</b> But the sheet JSON is read into fixed structs and written back whole, so a key from a newer version is dropped on the next save; this piece adds a catch-all (<code>#[serde(flatten)] extra</code>) to <code>SheetDef</code>, <code>Viewframe</code>, <code>PieceDef</code>, <code>Auto</code> and the grid settings so unknown keys are carried, as the format rules require.'),
    (BY, '<b>Ribbon height and folding.</b> Every new group is two short rows inside <code>--ribbon-body</code>; Shows is 4 × 2 small buttons; Title block is 2 × 2 fields with All fields… beside them. At 1440 px everything fits except a section grid, whose Title block folds into its button (the folding rule is unchanged); a wider window folds nothing.'),
    (BY, '<b>Phone.</b> The phone has no Sheet screen today. The strip needs nothing of its own (CommonProps lists the registry rows), so it works wherever the Sheet panel is used at phone width; a phone Sheet screen is a separate piece of work.'),
]
RESOLVED = [
    '<b>Are sheets entities with fields?</b> No: each sheet is one JSON text in a Setting (<code>sheet:&lt;id&gt;</code>), written whole. The new doors read the sheet fresh at the moment of writing and change one field, which keeps the window small, but two people editing two frames of the same sheet at the same moment still lose one change. Making sheets real entities is out of scope (open point).',
    '<b>Is the halo drawn on sheets today?</b> No: only the Map, Profile and Cross Section draw it. Keeping it in the cave lets sheets draw the same halo later; that drawing is out of scope (open point).',
    '<b>Is there a way to type a stored sheet\'s title block today?</b> No: <code>sheetSetValues</code> exists but nothing calls it. The Title block group is new.',
    '<b>Map-grid sheets</b> (<code>sheet_generate</code>, tiles of one big map) are no longer made by the web app; a cave that has them gets them treated as sheets of their own (Paper and Name changes mark them hand-changed).',
    '<b>Does a new Setting key need a museum folder?</b> No: it is a value, not a format change (see the decision on the file format).',
]

body = f'''<div class="scroller" tabindex="-1"><div class="page">
  <h1>Viewframes, section grids, sheets and the rock halo on the registry</h1>
  <p class="sub">Piece 4 of 4 of “every setting of every object in the property registry”. Viewframes, section grids and the rock halo each had a ribbon tab of their own (<code>ViewframeTab</code>, <code>SectionGridTab</code>, <code>HaloTab</code>), sheets had no settings tab at all, and the halo lived on one device only. Each becomes a registry kind, so the picked-things tab and the phone strip draw them, several picked share settings (VARIOUS where they differ), and one change reaches all. The tab strip and the Undo/Done group are the <b>real app</b> (captured from the dev build); new groups are drawn with RegistryGroup\'s markup.</p>
  <div class="toolbar">
    <a href="#desk">Desktop ribbon</a><a href="#phone">Phone strip</a><a href="#decided">Decided (for review)</a><a href="#resolved">Questions resolved</a>
    <label><input type="checkbox" id="fit" checked> Shrink each ribbon to fit the window</label>
    <label><input type="checkbox" id="fold" checked> Fold groups that do not fit 1440 px, as the app does</label>
  </div>
  <div class="keys"><span><span class="dot"></span> a new setting, row or action</span><span>VARIOUS / dashed: the picked things differ</span><span>Blue placeholder: follows the notebook</span><span>Ribbon height unchanged.</span></div>

  <h2 id="desk">Desktop <b>the picked-things tab</b></h2>
  <p class="lead">What, one group per registry group (in <code>GROUPS</code> order), then Actions. Picked in the Sheet panel: click a frame, Shift-click more; choose a sheet or a grid in the panel\'s list. The halo: View tab › Rock halo › Settings.</p>
  {f1}{f2}{f3}{f4}{f5}{f6}

  <h2 id="phone">Phone <b>the settings strip (PhoneObjectSettings › CommonProps)</b></h2>
  <p class="lead">The same rows under the same group names, listed by the registry. (The phone has no Sheet screen yet: see the last decision.)</p>
  <div class="phones"><div class="pcol"><p class="why">One viewframe picked, on a Sheet screen the phone does not have yet: the whole strip (it scrolls in the app; drawn tall to show every row).</p>{phone_frame}</div>
  <div class="pcol"><p class="why">Two viewframes picked: Scale VARIOUS, no Label, Symbols dashed.</p>{phone_two}</div></div>

  <h2 id="decided">Decided <b>for review</b></h2>
  <p class="lead">Nathan was asleep and approved going ahead with the recommended choices. Items 1–6 were given with the task; the rest were <b>decided by Claude, for review</b>. Each can be changed before the plan is written.</p>
  <ol class="q">{''.join(f'<li>{t}{b}</li>' for b, t in DECIDED)}</ol>

  <h2 id="resolved">Questions resolved <b>while drawing this</b></h2>
  <ol class="q">{''.join(f'<li>{t}</li>' for t in RESOLVED)}</ol>
  <p class="lead">Open points for Nathan: (1) whole-sheet writes can lose one of two simultaneous edits to the same sheet: accept for now, or make sheets entities later? (2) Should sheets draw the rock halo now that it is cave-wide? (3) A phone Sheet screen: wanted? (4) Is “Shows” the right name for the hidden-kinds group (alternatives: “Layers”, “Draw”)? (5) The halo as three keys (<code>halo</code>, <code>halo-reach</code>, <code>halo-fade</code>) rather than one: fine?</p>
  <p class="lead">Spec: <code>docs/superpowers/specs/2026-12-14-sheets-frames-registry-design.md</code>. Built by <code>docs/prototypes/tools/build_sheets.py</code>.</p>
</div></div>'''

page = open(sys.argv[2]).read()
page = page.replace('<!--BODY-->', body)
page = page.replace('/*PHONECSS*/', phone_css) if '/*PHONECSS*/' in page else page
open(f'{D}/registry-sheets-mockup.html', 'w').write(page)
print('ok', len(page))
