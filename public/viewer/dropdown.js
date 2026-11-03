// A dropdown in the page's own style: a button showing the choice and a list of option buttons under it. `pick(value)`
// is called with an option's `data-value`; the caller decides whether it takes, and calls `show(value)` when it does.
// Arrows move through the open list, Enter or a click picks, Escape or a click elsewhere closes; keys pressed while it
// is open go no further, so the page's own shortcuts wait.

export function dropdown(root, pick) {
  const btn = root.querySelector('.drop-btn');
  const list = root.querySelector('[role=listbox]');
  const opts = [...list.querySelectorAll('[role=option]')];
  const open = (on) => {
    list.hidden = !on;
    btn.setAttribute('aria-expanded', String(on));
    if (on) (opts.find((o) => o.classList.contains('on') && !o.disabled) ?? opts.find((o) => !o.disabled))?.focus();
  };
  btn.onclick = () => open(list.hidden);
  for (const o of opts) o.onclick = () => { open(false); btn.focus(); pick(o.dataset.value); };
  root.addEventListener('keydown', (e) => {
    if (list.hidden) return;
    const live = opts.filter((o) => !o.disabled);
    const i = live.indexOf(document.activeElement);
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') live[(i + (e.key === 'ArrowDown' ? 1 : live.length - 1)) % live.length]?.focus();
    else if (e.key === 'Escape') { open(false); btn.focus(); }
    else if (e.key === 'Tab') open(false);
    else if (e.key !== 'Enter' && e.key !== ' ') return;
    if (e.key !== 'Tab' && e.key !== 'Enter' && e.key !== ' ') e.preventDefault();
    e.stopPropagation();
  });
  addEventListener('pointerdown', (e) => { if (!list.hidden && !root.contains(e.target)) open(false); }, true);
  return {
    show(value) {
      for (const o of opts) {
        const on = o.dataset.value === value;
        o.classList.toggle('on', on);
        o.setAttribute('aria-selected', String(on));
        if (on) btn.querySelector('.now').textContent = o.querySelector('.nm').textContent;
      }
    },
  };
}
