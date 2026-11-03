// The viewer's icons, drawn as pixels on a 12 x 12 grid so they sit with the world they control. Each is a map of
// rows, one character a pixel ('.' empty), and a palette from character to colour; the pencil and the eraser lie on
// the diagonal and are worked out rather than typed. `icon(name)` returns an SVG element with crisp edges.

const N = 12;
const SVG = 'http://www.w3.org/2000/svg';

const MAPS = {
  hose: [
    '............',
    'GGGGGG......',
    'GGGGGGNN....',
    '......NNN...',
    '......NNN...',
    '.......N....',
    '......B.B...',
    '.....B..B.B.',
    '....B...B..B',
    '...B....B...',
    '..B.....B..B',
    '............',
  ],
  restart: [
    '............',
    '....WWWW.W..',
    '...W....WW..',
    '..W....WWW..',
    '.W..........',
    '.W..........',
    '.W..........',
    '.W........W.',
    '..W......W..',
    '...W....W...',
    '....WWWW....',
    '............',
  ],
  pause: [
    '............',
    '............',
    '...WW..WW...',
    '...WW..WW...',
    '...WW..WW...',
    '...WW..WW...',
    '...WW..WW...',
    '...WW..WW...',
    '...WW..WW...',
    '...WW..WW...',
    '............',
    '............',
  ],
  play: [
    '............',
    '...W........',
    '...WW.......',
    '...WWW......',
    '...WWWW.....',
    '...WWWWW....',
    '...WWWWWW...',
    '...WWWWW....',
    '...WWWW.....',
    '...WWW......',
    '...WW.......',
    '...W........',
  ],
  info: [
    '............',
    '.....WW.....',
    '.....WW.....',
    '............',
    '....WWW.....',
    '.....WW.....',
    '.....WW.....',
    '.....WW.....',
    '.....WW.....',
    '.....WW.....',
    '....WWWW....',
    '............',
  ],
  circle: [
    '............',
    '............',
    '....WWWW....',
    '...WWWWWW...',
    '..WWWWWWWW..',
    '..WWWWWWWW..',
    '..WWWWWWWW..',
    '..WWWWWWWW..',
    '...WWWWWW...',
    '....WWWW....',
    '............',
    '............',
  ],
  square: [
    '............',
    '............',
    '..WWWWWWWW..',
    '..WWWWWWWW..',
    '..WWWWWWWW..',
    '..WWWWWWWW..',
    '..WWWWWWWW..',
    '..WWWWWWWW..',
    '..WWWWWWWW..',
    '..WWWWWWWW..',
    '............',
    '............',
  ],
  // A mouse with its wheel lit.
  wheel: [
    '...WWWWWW...',
    '..W..WW..W..',
    '..W..RR..W..',
    '..W..RR..W..',
    '..WWWWWWWW..',
    '..W......W..',
    '..W......W..',
    '..W......W..',
    '..W......W..',
    '...W....W...',
    '....WWWW....',
    '............',
  ],
};

// Along the diagonal from the bottom left (s = x + y, d = x - y): the pencil's cap, band, body and tip; the eraser's
// rubber and sleeve, with two crumbs.
function diagonal(name) {
  const rows = [];
  for (let y = 0; y < N; y++) {
    let row = '';
    for (let x = 0; x < N; x++) {
      const s = x + y, d = x - y;
      let c = '.';
      if (name === 'pencil' && s >= 10 && s <= 12) {
        if (d >= 6 && d <= 10) c = 'P';
        else if (d >= 4) c = 'M';
        else if (d >= -5) c = s === 12 ? 'O' : 'Y';
        else if (d >= -7) c = 'T';
        else if (d >= -10 && s === 11) c = 'G';
      }
      if (name === 'eraser' && s >= 9 && s <= 14 && d >= -7 && d <= 7) c = d <= 0 ? (s === 14 ? 'Q' : 'P') : s === 14 ? 'C' : 'B';
      if (name === 'eraser' && ((x === 1 && y === 9) || (x === 2 && y === 11))) c = 'P';
      row += c;
    }
    rows.push(row);
  }
  return rows;
}
MAPS.pencil = diagonal('pencil');
MAPS.eraser = diagonal('eraser');

const PALETTE = {
  W: 'currentColor',
  G: '#3fae5a', N: '#d9a441', B: '#5cc8ff',
  P: '#ff7fa8', Q: '#c45a7c', M: '#c9ccd3', Y: '#ffd23f', O: '#e49a1c', T: '#e8c39a',
  C: '#2f6fd6', R: '#ff7fa8',
};

// The icon `name` as an SVG of `px` CSS pixels a side; 'W' pixels take the text colour, so one icon serves on and off.
export function icon(name, px = 24) {
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('viewBox', `0 0 ${N} ${N}`);
  svg.setAttribute('width', px);
  svg.setAttribute('height', px);
  svg.setAttribute('shape-rendering', 'crispEdges');
  svg.setAttribute('aria-hidden', 'true');
  const map = MAPS[name] ?? [];
  // One rect a run of equal pixels in a row.
  map.forEach((row, y) => {
    for (let x = 0; x < row.length;) {
      const c = row[x];
      let e = x + 1;
      while (e < row.length && row[e] === c) e++;
      if (c !== '.') {
        const r = document.createElementNS(SVG, 'rect');
        r.setAttribute('x', x); r.setAttribute('y', y); r.setAttribute('width', e - x); r.setAttribute('height', 1);
        r.setAttribute('fill', PALETTE[c] ?? 'currentColor');
        svg.append(r);
      }
      x = e;
    }
  });
  return svg;
}

// Fills every element with a data-icon attribute with its icon, ahead of any text it has.
export function fill(root = document) {
  for (const el of root.querySelectorAll('[data-icon]')) {
    el.querySelector('svg')?.remove();
    el.prepend(icon(el.dataset.icon, Number(el.dataset.px ?? 24)));
  }
}

// A material's swatch, 8 x 8 pixels in its colour `hex` by family: a liquid with a lighter surface row, grains
// speckled light and dark, a solid with a darker rim.
export function swatch(hex, family, px = 24) {
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('viewBox', '0 0 8 8');
  svg.setAttribute('width', px);
  svg.setAttribute('height', px);
  svg.setAttribute('shape-rendering', 'crispEdges');
  svg.setAttribute('aria-hidden', 'true');
  const n = parseInt(hex.slice(1), 16);
  const shade = (k) => {
    const ch = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => Math.max(0, Math.min(255, Math.round(k > 0 ? v + (255 - v) * k : v * (1 + k)))));
    return `rgb(${ch.join(',')})`;
  };
  const px1 = (x, y, w, h, c) => {
    const r = document.createElementNS(SVG, 'rect');
    r.setAttribute('x', x); r.setAttribute('y', y); r.setAttribute('width', w); r.setAttribute('height', h); r.setAttribute('fill', c);
    svg.append(r);
  };
  px1(0, 0, 8, 8, hex);
  if (family === 'liquid') {
    px1(0, 0, 8, 1, shade(0.45));
    px1(1, 3, 2, 1, shade(0.2)); px1(5, 5, 2, 1, shade(0.2));
  } else if (family === 'granular') {
    for (const [x, y] of [[1, 1], [5, 0], [3, 3], [7, 4], [0, 5], [4, 6], [6, 2], [2, 7]]) px1(x, y, 1, 1, shade(0.35));
    for (const [x, y] of [[3, 1], [0, 3], [6, 6], [2, 5], [7, 1], [5, 4]]) px1(x, y, 1, 1, shade(-0.35));
  } else {
    px1(0, 0, 8, 1, shade(0.3)); px1(0, 0, 1, 8, shade(0.3));
    px1(0, 7, 8, 1, shade(-0.4)); px1(7, 0, 1, 8, shade(-0.4));
  }
  return svg;
}
