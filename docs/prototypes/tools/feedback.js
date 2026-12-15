// Review feedback for a mockup page: every `.item` (or any element with `data-fb="<id>"`) gets Do it / Change / Skip and a
// text box; answers are saved in this browser as they are typed (localStorage, per page). At the end of the page a
// summary and an "I'm done" button. Claude reads `window.mockupFeedback()` (or the summary's text) from the browser pane.
// An item holding options marked `data-choice="<value>"` is a pick: click an option to choose it (again to clear), plus a
// note box; it shows no Do it / Change / Skip. The choice is saved as `pick`.
// Include with: <script src="tools/feedback.js" defer></script>
(() => {
  const page = location.pathname.split('/').pop() || 'page';
  const key = `mockup-feedback:${page}`;
  const load = () => {
    try { return JSON.parse(localStorage.getItem(key) || '{}'); } catch { return {}; }
  };
  const store = load();
  const save = () => {
    try { localStorage.setItem(key, JSON.stringify(store)); } catch { /* kept on the page only */ }
    renderSummary();
  };

  const css = document.createElement('style');
  css.textContent = `
    .fb { margin-top: 10px; padding: 10px; max-width: 900px; border: 1px solid #374d62; border-radius: 10px; background: #16212c; }
    .fb .fbrow { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
    .fb .fbl { font-size: 12px; color: #a9b8c6; margin-right: 4px; }
    .fb button { min-height: 32px; padding: 0 12px; border: 1px solid #374d62; border-radius: 16px; background: #213040; color: #ecf5fe; font: inherit; font-size: 13px; cursor: pointer; }
    .fb button.on[data-v="do"] { background: #2fb36d; border-color: #2fb36d; color: #062; }
    .fb button.on[data-v="change"] { background: #f0b24a; border-color: #f0b24a; color: #2a1a00; }
    .fb button.on[data-v="skip"] { background: #8892a0; border-color: #8892a0; color: #111; }
    .fb textarea { width: 100%; min-height: 54px; margin-top: 8px; padding: 8px; border: 1px solid #374d62; border-radius: 8px; background: #121a21; color: #ecf5fe; font: inherit; font-size: 13px; resize: vertical; }
    [data-choice] { cursor: pointer; outline: 3px solid transparent; outline-offset: 3px; border-radius: 12px; transition: outline-color .12s; }
    [data-choice]:hover { outline-color: #374d62; }
    [data-choice].picked { outline-color: #2fb36d; }
    .fbsum { margin-top: 36px; padding: 16px 18px; max-width: 900px; border: 1px solid #188cff; border-radius: 12px; background: #1b2733; }
    .fbsum h2 { margin: 0 0 8px; font-size: 17px; }
    .fbsum ul { margin: 6px 0 12px; padding-left: 18px; font-size: 13px; }
    .fbsum li { margin: 4px 0; }
    .fbsum .tag { display: inline-block; min-width: 54px; font-weight: 600; }
    .fbsum .done { min-height: 44px; padding: 0 18px; border: 0; border-radius: 22px; background: #188cff; color: #fff; font: inherit; font-weight: 600; cursor: pointer; }
    .fbsum .said { margin-top: 10px; color: #2fb36d; font-weight: 600; }
    .fbsum textarea { width: 100%; min-height: 70px; margin: 6px 0 10px; padding: 8px; border: 1px solid #374d62; border-radius: 8px; background: #121a21; color: #ecf5fe; font: inherit; font-size: 13px; }
  `;
  document.head.appendChild(css);

  const label = (el) => {
    const h = el.querySelector('h3, .cap, h2');
    if (!h) return el.dataset.fb || '';
    const c = h.cloneNode(true);
    c.querySelectorAll('.n').forEach((n) => n.remove()); // the item's number badge is not part of its title
    return c.textContent.trim().replace(/\s+/g, ' ');
  };
  const items = [...document.querySelectorAll('[data-fb], .item')].filter((el, i, all) => !all.some((o) => o !== el && o.contains(el)));
  items.forEach((el, i) => {
    const id = el.dataset.fb || el.querySelector('h3 .n')?.textContent.trim() || String(i + 1);
    el.dataset.fbId = id;
    const s = (store[id] ??= { verdict: '', text: '', title: label(el) });
    s.title = label(el);
    const box = document.createElement('div');
    box.className = 'fb';
    const choices = [...el.querySelectorAll('[data-choice]')];
    if (choices.length) {
      const markPick = () => choices.forEach((c) => c.classList.toggle('picked', c.dataset.choice === s.pick));
      markPick();
      choices.forEach((c) =>
        c.addEventListener('click', () => {
          s.pick = s.pick === c.dataset.choice ? '' : c.dataset.choice;
          markPick();
          save();
        }),
      );
      box.innerHTML = `<textarea placeholder="Note (optional)"></textarea>`;
    } else
      box.innerHTML = `<div class="fbrow"><span class="fbl">Your call:</span><button data-v="do">Do it</button><button data-v="change">Change</button><button data-v="skip">Skip</button></div><textarea placeholder="What you like or don't, what to change"></textarea>`;
    const ta = box.querySelector('textarea');
    ta.value = s.text;
    const mark = () => box.querySelectorAll('button').forEach((b) => b.classList.toggle('on', b.dataset.v === s.verdict));
    mark();
    box.addEventListener('click', (e) => {
      const b = e.target.closest('button[data-v]');
      if (!b) return;
      s.verdict = s.verdict === b.dataset.v ? '' : b.dataset.v;
      mark();
      save();
    });
    ta.addEventListener('input', () => {
      s.text = ta.value;
      save();
    });
    el.appendChild(box);
  });

  const sum = document.createElement('div');
  sum.className = 'fbsum';
  sum.id = 'feedback-summary';
  (document.querySelector('.page') || document.body).appendChild(sum);
  const words = { do: 'Do it', change: 'Change', skip: 'Skip', '': '—' };
  function renderSummary() {
    const general = store._general?.text ?? '';
    const rows = items.map((el) => store[el.dataset.fbId]).filter(Boolean);
    sum.innerHTML = `<h2>Your feedback on this page</h2><ul>${rows
      .map((r) => `<li><span class="tag">${r.pick ? escape(r.pick) : words[r.verdict || '']}</span> ${escape(r.title)}${r.text ? ` <i>“${escape(r.text)}”</i>` : ''}</li>`)
      .join('')}</ul><div class="fbl">Anything about the page as a whole:</div><textarea id="fb-general">${escape(general)}</textarea><button class="done">I'm done reviewing</button>${store._done ? '<div class="said">Done. Tell Claude in chat; it will read this page and your feedback.</div>' : ''}`;
    const g = sum.querySelector('#fb-general');
    g.addEventListener('input', () => {
      store._general = { text: g.value };
      try { localStorage.setItem(key, JSON.stringify(store)); } catch { /* page only */ }
    });
    sum.querySelector('.done').addEventListener('click', () => {
      store._done = new Date().toISOString();
      save();
    });
  }
  const escape = (t) => String(t).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
  renderSummary();

  /** Everything said on this page, for Claude to read from the browser pane. */
  window.mockupFeedback = () => ({
    page,
    done: store._done ?? null,
    general: store._general?.text ?? '',
    items: items.map((el) => ({ id: el.dataset.fbId, ...store[el.dataset.fbId] })),
  });
})();
