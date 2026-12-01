// Prototype only: injects the tutorial overlay into the RUNNING real CaveCAD app (dev server).
// Not part of the app. Load with: import('/@fs/<repo>/docs/superpowers/mockups/tour-prototype.js')
// Re-running restarts the tour.
(() => {
  document.getElementById('tour-proto')?.remove();
  window.__tourStop?.();
  const root = document.createElement('div');
  root.id = 'tour-proto';
  root.innerHTML = `
  <style>
    #tour-proto .hole{position:fixed;z-index:9998;border-radius:8px;pointer-events:none;box-shadow:0 0 0 9999px rgba(6,9,15,.62),0 0 0 3px var(--accent,#4f86f7);transition:all .22s}
    #tour-proto .hole.pulse{animation:tp 1.4s infinite}
    @keyframes tp{50%{box-shadow:0 0 0 9999px rgba(6,9,15,.62),0 0 0 6px rgba(79,134,247,.35),0 0 0 8px var(--accent,#4f86f7)}}
    #tour-proto .pop{position:fixed;z-index:9999;width:310px;background:var(--panel,#1b1f27);color:var(--text,#dfe3ea);border:1px solid var(--line,#2f3541);border-radius:12px;padding:14px 16px;box-shadow:0 14px 44px rgba(0,0,0,.45);font:14px system-ui,sans-serif;transition:all .22s}
    #tour-proto h3{margin:0 0 4px;font-size:15px;color:var(--text-strong,#fff)} #tour-proto p{margin:0;line-height:1.45}
    #tour-proto .do{margin-top:8px;padding:6px 9px;background:var(--accent-bg,#1d2a45);color:var(--accent,#4f86f7);border-radius:6px;font-weight:600;font-size:12px}
    #tour-proto .pf{display:flex;align-items:center;gap:8px;margin-top:12px} #tour-proto .dots{flex:1;height:5px;border-radius:99px;background:var(--line,#2f3541);overflow:hidden}
    #tour-proto .tx{white-space:nowrap}
    #tour-proto .dots i{display:block;height:100%;border-radius:99px;background:var(--accent,#4f86f7);transition:width .25s}
    #tour-proto button{font:inherit;cursor:pointer} #tour-proto .tx{background:none;border:0;color:#98a2b3;font-size:12px;text-decoration:underline;padding:4px}
    #tour-proto .bk{display:grid;place-items:center;width:28px;height:28px;padding:0;border-radius:50%;border:1px solid var(--line,#2f3541);background:var(--panel-2,#242933);color:inherit}
    #tour-proto .bk:hover{background:var(--accent-bg,#1d2a45);color:var(--accent,#4f86f7)} #tour-proto .bk:disabled{opacity:.35;cursor:default} #tour-proto .bk:disabled:hover{background:var(--panel-2,#242933);color:inherit}
    #tour-proto .cfb{display:flex;gap:8px;margin-top:12px;justify-content:flex-end}
    #tour-proto .keep{background:var(--accent,#4f86f7);border:0;color:#fff;border-radius:8px;padding:6px 12px;font-weight:600}
    #tour-proto .sk{background:var(--panel-2,#242933);border:1px solid var(--line,#2f3541);color:inherit;border-radius:8px;padding:6px 12px}
    #tour-proto .nx{background:var(--accent,#4f86f7);border:0;color:#fff;border-radius:8px;padding:6px 12px;font-weight:600}
    #tour-proto .end{position:fixed;inset:0;z-index:9999;display:none;place-items:center;background:rgba(6,9,15,.6)} #tour-proto .end.on{display:grid}
    #tour-proto .end .c{background:var(--panel,#1b1f27);color:var(--text,#dfe3ea);border:1px solid var(--line,#2f3541);border-radius:12px;padding:24px;width:350px;text-align:center;display:grid;gap:10px;font:14px system-ui}
    #tour-proto .end h3{font-size:18px} #tour-proto .end .b{padding:10px;border-radius:8px;border:1px solid var(--line,#2f3541);background:var(--panel-2,#242933);color:inherit;font-weight:600} #tour-proto .end .b.p{background:var(--accent,#4f86f7);border-color:var(--accent,#4f86f7);color:#fff}
  </style>
  <div class="hole" style="display:none"></div>
  <div class="pop" style="display:none"><h3></h3><p></p><div class="do"></div><div class="pf"><button class="bk" aria-label="Back" title="Back"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M10 3 5 8l5 5"/></svg></button><div class="dots"></div><button class="tx">Skip tutorial</button><button class="nx">Next</button></div>
    <div class="cf" style="display:none"><h3 style="margin:0 0 4px">Skip the tutorial?</h3><p>You can replay it any time from your user menu.</p><div class="cfb"><button class="keep">Keep going</button><button class="sk">Skip tutorial</button></div></div></div>
  <div class="end"><div class="c"><h3>You know the basics</h3><p style="margin:0;opacity:.7">Time to start your own cave. You can replay this tutorial any time from your user menu.</p><button class="b p" data-a="mine">Start my own cave</button></div></div>`;
  document.body.appendChild(root);
  const $ = (s) => root.querySelector(s);
  const hole = $('.hole'), pop = $('.pop');

  // ---- finders for the real UI ----
  const rtab = (n) => [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === n && /svelte-r6mtbs/.test(b.className));
  const tool = (n) => [...document.querySelectorAll('button.tool')].find((b) => b.textContent.trim() === n && b.offsetParent);
  // The Linework dropdown's buttons are ordinary .tool buttons: the exact label "Wall", the one that sits below the ribbon bar.
  const menuItem = (n) => [...document.querySelectorAll('button.tool')].filter((b) => b.textContent.trim() === n && b.offsetParent && b.getBoundingClientRect().top > 100).pop();
  const panel = (title) => {
    const t = [...document.querySelectorAll('.dv-tab')].find((e) => e.textContent.trim() === title);
    return t?.closest('.dv-groupview') || null;
  };
  // Who is looking: an invited member (signed in) or a free user. The app's own rule is can('rooms') / can('server'): members
  // have the Rooms button on Home. `window.__tourMember = true|false` overrides it so both versions can be previewed.
  // Rule from the project (member-features.ts): free users are never told about member features, so member wording and
  // member-only steps appear for members only; a free user's tour never mentions them.
  const isMember = () => (typeof window.__tourMember === 'boolean' ? window.__tourMember : !!tool('Rooms'));
  const vis = (s) => !s.member || isMember();
  const txt = (v) => (typeof v === 'string' ? v : isMember() ? v.member : v.free);

  // The cave shelf: the "Caves" dialog that opens at startup. Its parts are found by the app's own class names.
  const shelf = () => document.querySelector('.box[role=dialog][aria-label=Caves]');
  const shelfPart = (sel) => shelf()?.querySelector(sel) || null;
  const shelfBtn = (text) => [...(shelf()?.querySelectorAll('button') || [])].find((b) => b.textContent.trim().startsWith(text) && b.offsetParent) || null;
  const openShelf = () => { if (!shelf()) tool('Caves')?.click(); };
  // A running command (the Wall tool) shows its own ribbon tab and hides the others' buttons; put it down with its Done button.
  const endCommand = () => {
    const done = [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Done' && b.offsetParent);
    done?.click();
  };

  const steps = [
    // ---- the cave shelf ----
    { t: 'This is your cave shelf', p: {
        free: 'Every cave you work on is kept here, in this browser. It opens at startup so you can pick up where you left off. Let us look at its parts.',
        member: 'Every cave you work on is kept here, and synced to the CaveCAD server so it also opens on your other devices. It opens at startup so you can pick up where you left off. Let us look at its parts.' },
      el: () => shelf(), next: true, place: 'shelf', setup: openShelf },
    { t: 'Find a cave', p: {
        free: 'Search at the top, then pick from the list. Your own caves come first, then the Samples. A Sample is a practice cave: your first change makes your own copy.',
        member: 'Search at the top, then pick from the list. Your own caves come first, then the Samples. A Sample is a practice cave: your first change makes your own copy. Caves from your other devices, and caves other people shared with you, are listed here too.' },
      el: () => shelfPart('.rail'), next: true, place: 'shelf', setup: openShelf },
    { t: 'Caves on the server', member: true, p: 'A cave listed under "On your other devices" is on the CaveCAD server but not on this computer yet. Opening it fetches it and keeps a copy here. A cave shared with you shows the owner\'s name, and "watching" if you can look but not edit. One that says "still coming over" opens by itself when the device that has it comes online.', el: () => shelfPart('.rail .list'), next: true, place: 'shelf', setup: openShelf },
    { t: 'About the cave you picked', p: 'How much is surveyed, how many stations and trips, and how well the loops close. Open ends are where surveying can continue. Each row is one trip: a survey session with its shots.', el: () => shelfPart('.detail'), next: true, place: 'shelf', setup: openShelf },
    { t: 'Start something new', p: 'New cave… begins a blank cave. Import file… brings one in from a file.', el: () => shelfPart('.rail .row'), next: true, place: 'shelf', setup: openShelf },
    { t: 'What the buttons do', p: 'Open opens the cave. New trip from… opens it and starts a fresh survey trip at an open end. Start empty closes the shelf without opening a cave.', el: () => shelfPart('.detail .foot'), next: true, place: 'shelf', setup: openShelf },
    { t: 'Open Pitfall Cave', p: 'Open the sample to see the rest of the screen.', el: () => shelfBtn('Open'), click: true, do: 'Click Open', place: 'shelf', setup: openShelf },
    { t: 'Welcome to Pitfall Cave', p: 'A real sample cave, 71 stations. This is the Map: the cave seen from above. In a few clicks you will see where surveying and drawing happen.', el: () => panel('Map'), next: true, place: 'right' },
    { t: 'Survey shots live in the Notebook', p: 'Each shot is a measured line: from station, to station, distance, compass, tilt. Type a new one at the bottom and a new leg appears on the Map.', el: () => panel('Notebook'), next: true, place: 'above' },
    { t: 'Now, drawing', p: 'Survey lines are the skeleton. Walls and features are drawn on top. Open the Draw tab.', el: () => rtab('Draw'), click: true, do: 'Click Draw' },
    { t: 'Open the Linework tools', p: 'Walls, ledges, pits and more are grouped here.', el: () => tool('Linework'), click: true, do: 'Click Linework', place: 'side', setup: () => { rtab('Draw')?.click(); document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); } },
    { t: 'Pick Wall', p: 'Wall draws the edge of the passage.', el: () => menuItem('Wall') || tool('Linework'), click: true, do: 'Click Wall', place: 'side', setup: () => { rtab('Draw')?.click(); setTimeout(() => { if (!menuItem('Wall')) tool('Linework')?.click(); }, 120); } },
    { t: 'Draw along the passage', p: 'Click points along the edge of the passage on the Map. Press Esc (or pick the tool again) to put it down. Your first change makes your own copy of this sample.', el: () => panel('Map'), next: true, do: 'Click on the Map to place points', place: 'corner' },
    { t: 'The same cave, from the side', p: 'The Profile shows depth along the passage. Anything you draw lives in the view you drew it in.', el: () => panel('Profile'), next: true, place: 'left' },
    { t: 'Work on a cave together', member: true, p: 'A cave\'s room is how you share it: only people you give a seat in it can open the cave, and you can edit it together at the same time. Open Rooms from the Home tab to manage who is in.', el: () => tool('Rooms') || rtab('Home'), next: true, setup: () => rtab('Home')?.click() },
  ];
  let i = 0, over = false, advancing = false;

  const target = () => steps[i]?.el();
  function place() {
    if (over || advancing || !steps[i]) return;
    const s = steps[i], el = target();
    if (!el) {
      // The target is not on screen (the ribbon is on another tab): hide the popup too, so it never sits over where the button will appear, and try to bring the UI to the state this step needs.
      hole.style.display = pop.style.display = 'none';
      if (s.setup && Date.now() - (s.triedAt || 0) > 1000) { s.triedAt = Date.now(); s.setup(); }
      return;
    }
    pop.style.display = '';
    const r = el.getBoundingClientRect(), pad = 4;
    hole.style.display = '';
    Object.assign(hole.style, { left: r.left - pad + 'px', top: r.top - pad + 'px', width: r.width + pad * 2 + 'px', height: r.height + pad * 2 + 'px' });
    hole.classList.toggle('pulse', !!s.click);
    const pw = 310, ph = pop.offsetHeight || 150, vw = innerWidth, vh = innerHeight;
    let x, y;
    const big = r.width > 300 || r.height > 220;
    if (s.moved) {
      // the person dragged it (by its title) to where they want it
      x = s.moved.x; y = s.moved.y;
    } else if (s.place === 'corner') {
      // a step where the person works inside the target (drawing on the Map): tuck the popup into the target's empty bottom-right corner
      // Best: beside the target, over a neighbouring panel the step does not use. If there is no room, its bottom-right corner.
      if (r.right + 14 + pw + 8 <= vw) { x = r.right + 14; y = r.top + 56; }
      else if (r.left - 14 - pw >= 8) { x = r.left - 14 - pw; y = r.top + 56; }
      else { x = r.right - pw - 16; y = r.bottom - ph - 16; }
    } else if (s.place === 'shelf' && shelf()) {
      // inside the shelf, bottom right, above its button row: the empty part of the details pane, clear of every part explained
      const b = shelf().getBoundingClientRect();
      x = b.right - pw - 24; y = b.bottom - ph - 78;
    } else if (big) {
      if (s.place === 'above') { x = r.left + r.width / 2 - pw / 2; y = r.top - ph - 14; }
      else if (s.place === 'left') { x = r.left + 24; y = r.top + 70; }
      else { x = r.left + r.width / 2 - pw / 2; y = r.top + r.height / 2 - ph / 2; }
    } else if (s.place === 'side') { x = r.right + 18; y = r.top;
    } else { x = r.left; y = r.bottom + 14; if (y + ph > vh - 8) y = r.top - ph - 14; }
    pop.style.left = Math.max(8, Math.min(x, vw - pw - 8)) + 'px';
    pop.style.top = Math.max(8, Math.min(y, vh - ph - 8)) + 'px';
  }
  function render() {
    const s = steps[i];
    pop.style.display = '';
    pop.querySelector('h3').textContent = s.t;
    pop.querySelector('p').textContent = txt(s.p);
    const d = pop.querySelector('.do');
    d.style.display = s.do ? '' : 'none';
    d.textContent = s.do || '';
    pop.querySelector('.nx').style.display = s.next ? '' : 'none';
    pop.querySelector('.bk').disabled = i === 0; // always drawn; dimmed and inert on the first step so the footer never shifts
    // An unlabelled progress bar: how far through the steps this person will see (member-only steps count only for members).
    const shown = steps.filter(vis), pct = Math.round(((shown.indexOf(s) + 1) / shown.length) * 100);
    const bar = pop.querySelector('.dots');
    bar.setAttribute('role', 'progressbar'); bar.setAttribute('aria-label', 'Tutorial progress'); bar.setAttribute('aria-valuenow', pct);
    bar.innerHTML = `<i style="width:${pct}%"></i>`;
    place();
  }
  function advance() {
    do i++; while (steps[i] && !vis(steps[i])); // steps for members only are skipped for everyone else
    if (i >= steps.length) return finish();
    steps[i].setup?.();
    setTimeout(render, 150);
  }
  // Back: show the previous step again. A step's `setup` puts the real UI back in the state that step needs
  // (right ribbon tab, dropdown open or shut), because the person may have moved on since.
  function back() {
    if (i === 0) return;
    do i--; while (i > 0 && !vis(steps[i]));
    steps[i].setup?.();
    setTimeout(render, 150);
  }
  function finish() {
    over = true;
    hole.style.display = pop.style.display = 'none';
    $('.end').classList.add('on');
  }
  function stop() { over = true; clearInterval(timer); document.removeEventListener('click', onClick, true); removeEventListener('keydown', onKey, true); root.remove(); }
  window.__tourStop = stop;
  window.__tourGoto = (n) => { i = n; steps[i].setup?.(); setTimeout(render, 150); }; // for testing the prototype

  // A click on the highlighted thing counts; the real app handles the click as usual (overlay never blocks it).
  function onClick(e) {
    if (over) return;
    const s = steps[i], el = target();
    if (s?.click && el && el.contains(e.target)) {
      // The click is being handled by the real app (Open closes the shelf, and so on). Until the next step shows, the
      // 250 ms timer must not run `place()`: it would find the target gone and "repair" the UI by re-running this step's setup.
      advancing = true;
      setTimeout(() => { advancing = false; advance(); }, 120);
    }
  }
  document.addEventListener('click', onClick, true);
  function onKey(e) { if (e.key === 'Escape' && steps[i]?.t === 'Draw along the passage') setTimeout(() => !over && advance(), 100); }
  addEventListener('keydown', onKey, true);

  // Drag the popup by its title when it is in the way (it then stays there for that step).
  pop.querySelector('h3').style.cursor = 'grab';
  pop.querySelector('h3').onpointerdown = (e) => {
    const s = steps[i], r0 = pop.getBoundingClientRect(), dx = e.clientX - r0.left, dy = e.clientY - r0.top;
    const mv = (m) => { s.moved = { x: m.clientX - dx, y: m.clientY - dy }; place(); };
    const up = () => { removeEventListener('pointermove', mv); removeEventListener('pointerup', up); };
    addEventListener('pointermove', mv); addEventListener('pointerup', up); e.preventDefault();
  };
  pop.querySelector('.nx').onclick = advance;
  pop.querySelector('.bk').onclick = back;
  // Skipping takes two clicks: "Skip tutorial" asks first, so a stray click cannot end the tour.
  const body = [...pop.children].filter((c) => !c.classList.contains('cf'));
  const ask = (on) => { pop.querySelector('.cf').style.display = on ? '' : 'none'; body.forEach((c) => (c.style.display = on ? 'none' : '')); if (!on) render(); };
  pop.querySelector('.tx').onclick = () => ask(true);
  pop.querySelector('.keep').onclick = () => ask(false);
  pop.querySelector('.sk').onclick = () => { ask(false); over = true; hole.style.display = pop.style.display = 'none'; };
  addEventListener('keydown', (e) => { if (e.key === 'Escape' && pop.querySelector('.cf').style.display !== 'none') { e.stopPropagation(); ask(false); } }, true);
  // The one button on the end card: put the Wall tool down, go to Home and press the real New button.
  root.querySelector('.end .b').onclick = () => {
    $('.end').classList.remove('on');
    endCommand();
    setTimeout(() => { rtab('Home')?.click(); setTimeout(() => tool('New')?.click(), 150); }, 150);
  };

  // Replay (from the user menu): back to step 1, as on a first visit.
  window.__tourStart = () => {
    i = 0; over = false;
    steps.forEach((s) => delete s.moved);
    $('.end').classList.remove('on');
    endCommand();
    setTimeout(() => { rtab('Home')?.click(); steps[0].setup?.(); setTimeout(render, 300); }, 120);
  };
  const timer = setInterval(place, 250);
  addEventListener('resize', place);

  // The user menu (the avatar, top right) gets a "Replay tutorial" entry under Feedback. In the real build this is a
  // line in UserMenu.svelte; here it is added to the live menu whenever the menu opens.
  window.__tourMenuObs?.disconnect();
  const addReplay = () => {
    const tabs = document.querySelector('.win .tabs');
    if (!tabs || tabs.querySelector('#tour-replay')) return;
    const b = document.createElement('button');
    b.id = 'tour-replay'; b.setAttribute('role', 'tab'); b.setAttribute('aria-selected', 'false');
    const ref = tabs.querySelector('button[role=tab]');
    b.className = (ref?.className || '').replace(/\bon\b/, '').trim();
    b.textContent = 'Replay tutorial';
    b.onclick = () => {
      document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
      setTimeout(() => window.__tourStart(), 200);
    };
    const hr = tabs.querySelector('hr');
    hr ? tabs.insertBefore(b, hr) : tabs.appendChild(b);
  };
  window.__tourMenuObs = new MutationObserver(addReplay);
  window.__tourMenuObs.observe(document.body, { childList: true, subtree: true });

  // start from a known state: Home tab, ribbon open
  rtab('Home')?.click();
  steps[0].setup?.();
  setTimeout(render, 300);
})();
