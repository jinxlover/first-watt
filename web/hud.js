// Puts the game's state on screen. The game sends lines of name, tab, value.
const $ = id => document.getElementById(id);

function make(tag, text, className = '') {
  return Object.assign(document.createElement(tag), { textContent: text, className });
}

function row(cells, short) {
  const r = make('div', '', short ? 'row short' : 'row');
  r.append(...cells.map(t => make('span', t)));
  return r;
}

function showHud(message) {
  const h = Object.fromEntries(message.trimEnd().split('\n').map(line => line.split('\t')));
  window.demoHud = h;
  const playing = h.playing === '1';
  $('start').hidden = playing;
  $('cross').hidden = !playing;
  $('goal').textContent = h.goal;
  $('hint').textContent = h.hint;

  const [kw, need, held] = h.kw.split('|').map(Number);
  $('kw').textContent = `${kw.toFixed(1)} kW`;
  $('need').textContent = h.done === '1' ? 'supplied' : `of ${need} kW needed`;
  $('fill').style.width = `${Math.min(100, kw / need * 100)}%`;
  $('meter').classList.toggle('met', held > 0 || h.done === '1');
  $('held').textContent = held > 0 ? `Held for ${Math.floor(held * 0.6)} of 60 seconds` : '';

  const [main, more] = (h.prompt ?? '').split('|');
  $('prompt').hidden = !main || !playing;
  $('prompt').textContent = main;
  if (more) $('prompt').append(make('small', more));

  $('raw').replaceChildren(...h.raw.split('|').map(t => make('span', t)));
  $('bar').replaceChildren(...h.bar.split('|').map((t, k) => {
    const [name, count, chosen] = t.split(';');
    const slot = make('div', name, `slot${count === '0' ? ' none' : ''}${chosen === '1' ? ' held' : ''}`);
    slot.append(make('i', k + 1), make('b', count));
    return slot;
  }));

  $('menu').hidden = !h.menu;
  if (h.menu) {
    const [title, ...items] = h.menu.split('|');
    $('menu').replaceChildren(make('h2', title), ...items.map((t, k) => {
      const [name, cost, can, have] = t.split(';');
      return row([`${k + 1}  ${name}`, cost, `have ${have}`], can === '0');
    }), row(['Number: make   Shift + number: break down', 'E: close']));
  }

  $('info').hidden = !h.info;
  if (h.info) {
    const [title, stop, ...rows] = h.info.split('|');
    $('info').replaceChildren(make('h2', title), ...rows.map(t => row(t.split(';'))));
    if (stop) $('info').querySelector('h2').after(Object.assign(make('div', stop), { id: 'stop' }));
  }
}
