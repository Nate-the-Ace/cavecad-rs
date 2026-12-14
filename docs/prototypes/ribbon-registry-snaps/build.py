import re, html, sys
D = sys.argv[1]
def load(n): return open(f'{D}/ribbon-registry-snaps/{n}.html').read()
def parts(n):
    h = load(n)
    nav = re.search(r'<nav class="tabs.*?</nav>', h, re.S).group(0)
    secs = re.findall(r'<section class="svelte-r6mtbs">.*?</section>', h, re.S)
    d = {}; keep = []
    for s in reversed(secs):
        name = re.search(r'<div class="gname[^"]*">([^<]*)</div>', s).group(1)
        if name in d: break
        d[name] = s; keep.insert(0, s)
    return nav, keep, d
def rename(sec, new): return re.sub(r'(<div class="gname[^"]*">)[^<]*(</div>)', lambda m: m.group(1)+new+m.group(2), sec)
def tab(nav, title): return re.sub(r'(data-tour="tab-context"[^>]*>)[^<]*(<)', lambda m: m.group(1)+title+m.group(2), nav)
NOTE_INPUT = '<input type="text" value="{v}" placeholder="Note" class="svelte-mej1z5" style="width:240px">'
def fill_note(sec, v=''):
    return sec.replace('<span class="cell svelte-1wy4fr"><!----></span>', '<span class="cell svelte-1wy4fr">'+NOTE_INPUT.format(v=v)+'<mark class="new">new control</mark></span>', 1)
def header(nav, secs): return f'<header class="svelte-r6mtbs">{nav}<div class="bar svelte-r6mtbs">{"".join(secs)}</div></header>'
def strip_benchmark(sec): return re.sub(r'<button[^>]*>(?:(?!</button>).)*Benchmark</span></button>', '', sec, flags=re.S)
def ribbon(h, caption, notes=''):
    return f'<figure><figcaption>{caption}</figcaption><div class="frame">{h}</div>{notes}</figure>'

out = []
# ---------- today ----------
nav_s, secs_s, ts = parts('today-station'); nav_l, secs_l, tl = parts('today-leg')
nav_ln, secs_ln, tln = parts('today-line'); nav_c, secs_c, tc = parts('today-callout')
nav_n2, secs_n2, n2 = parts('now-stations2')
today = [
  ribbon(header(nav_s, secs_s), 'One station (StationTab, hand-drawn)'),
  ribbon(header(nav_l, secs_l), 'One survey leg (ShotTab, hand-drawn)'),
  ribbon(header(nav_ln, secs_ln), 'One wall line (SelectionTools, hand-drawn)'),
  ribbon(header(nav_c, secs_c), 'One leader (SelectionTools, hand-drawn)'),
  ribbon(header(nav_n2, secs_n2), 'Two stations (PicksTab, already from the registry)', '<p class="gap">The Note group is empty: the several-picked tab cannot draw a <b>note</b>, <b>colour</b> or <b>press</b> (Flip side) setting yet. That is why it looks bare.</p>'),
]
# ---------- A: one layout ----------
_, _, rs = parts('reg-station'); _, _, rl = parts('reg-leg'); _, _, rln = parts('reg-line'); _, _, rt = parts('reg-text'); _, _, rc = parts('reg-callout')
A = [
  ribbon(header(tab(nav_s,'Station'), [ts['Station'], fill_note(rs['Note']), rs['Dimensions'], rs['Mark'], rename(strip_benchmark(ts['Mark']), 'Actions')]),
    'One station',
    '<ul><li>First group stays what it is: label, elevation, legs, kind.</li><li>Note, Dimensions, Mark come from the registry, in registry order. Benchmark becomes a tick box in Mark.</li><li>Section, Undo, Done move to an <b>Actions</b> group on the right.</li><li>Two stations picked: exactly this, with “2 stations” in the first group and VARIOUS where they differ.</li></ul>'),
  ribbon(header(tab(nav_l,'Survey leg'), [tl['Survey leg'], fill_note(rl['Note']), rl['Measured'], rl['Flags'], rename(tl['Mark'], 'Actions')]),
    'One survey leg',
    '<ul><li>Tape, azimuth, inclination and back readings in one Measured group (two short rows).</li><li>Not on map, Void shot, Hold fixed get their own Flags group.</li></ul>'),
  ribbon(header(tab(nav_ln,'Edit Wall'), [fill_note(rln['Note']), rln['Line'], tln['Command']]),
    'One wall line',
    '<ul><li>Type, Linetype, scale and Closed come from the registry (the Line group).</li><li>Not shown yet, would go in Actions: Curve detail (refit), Station swap, Join, Edit pattern…, Reset style.</li></ul>'),
  ribbon(header(tab(nav_c,'Edit Leader'), [fill_note(rc['Note'], 'Bolt needs replacing'), rc['Text format'], rc['Leader'], tc['Command']]),
    'One leader',
    '<ul><li>Text format and Leader from the registry. The B / I / U and alignment buttons become tick boxes and a list, unless we teach the registry tab to draw them as buttons (question 3).</li><li>Text colour is missing here too (registry has it; this tab cannot draw a colour yet).</li></ul>'),
]
# ---------- B: per-kind layout ----------
B = [
  ribbon(header(nav_s, secs_s), 'One station: looks as today',
    '<ul><li>Same groups, same places. Each field reads and writes through its registry entry instead of its own code.</li><li>Two stations picked still switch to the different “Selection (2)” tab shown under Today.</li><li>Every kind keeps a list of which registry ids sit in which group (as the Scan tab does now), so the two layouts must be kept in step by hand.</li></ul>'),
]
page = open(f'{D}/ribbon-registry-mockup.tmpl.html').read()
page = page.replace('<!--TODAY-->', ''.join(today)).replace('<!--A-->', ''.join(A)).replace('<!--B-->', ''.join(B))
open(f'{D}/ribbon-registry-mockup.html','w').write(page)
print('ok', len(page))
