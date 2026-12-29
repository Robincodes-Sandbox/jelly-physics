import { test } from 'node:test'
import assert from 'node:assert/strict'
import { outline } from '../../public/viewer/front/outline.js'

function blank(x0, y0, w, h, path) {
  return { x0, y0, w, h, mask: new Uint8Array(w * h), path }
}

// Paint by distance to the continuous segment, independently of the closing code.
function paint(stroke, [ax, ay], [bx, by], brush) {
  const { x0, y0, w, h, mask } = stroke
  const r = brush / 2
  const dx = bx - ax
  const dy = by - ay
  const d = dx * dx + dy * dy || 1
  const left = Math.max(x0, Math.ceil(Math.min(ax, bx) - r))
  const right = Math.min(x0 + w - 1, Math.floor(Math.max(ax, bx) + r))
  const bottom = Math.max(y0, Math.ceil(Math.min(ay, by) - r))
  const top = Math.min(y0 + h - 1, Math.floor(Math.max(ay, by) + r))
  for (let y = bottom; y <= top; y++) {
    for (let x = left; x <= right; x++) {
      const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / d))
      if ((x - ax - t * dx) ** 2 + (y - ay - t * dy) ** 2 <= r * r) mask[(y - y0) * w + x - x0] = 1
    }
  }
}

function strokeOf(path, brush, bounds) {
  const xs = path.map(p => p[0])
  const ys = path.map(p => p[1])
  const pad = Math.ceil(brush / 2) + 2
  const x = Math.floor(Math.min(...xs)) - pad
  const y = Math.floor(Math.min(...ys)) - pad
  const w = Math.ceil(Math.max(...xs)) - x + pad + 1
  const h = Math.ceil(Math.max(...ys)) - y + pad + 1
  const stroke = blank(...(bounds ?? [x, y, w, h]), path)
  for (let i = 0; i < path.length; i++) paint(stroke, path[Math.max(0, i - 1)], path[i], brush)
  return stroke
}

function pixel({ x0, y0, w, h, mask }, x, y) {
  x -= x0
  y -= y0
  return x < 0 || y < 0 || x >= w || y >= h ? 0 : mask[y * w + x]
}

function invariants(result) {
  assert.ok(result)
  const { x0, y0, w, h, mask, kind, closed } = result
  assert.ok([x0, y0, w, h].every(Number.isInteger))
  assert.ok(w > 0 && h > 0)
  assert.ok(mask instanceof Uint8Array)
  assert.equal(mask.length, w * h)
  assert.ok(mask.every(p => p === 0 || p === 1))
  assert.ok(['dot', 'line', 'filled'].includes(kind))
  assert.equal(closed, kind === 'filled')
  assert.ok(mask.subarray(0, w).includes(1) && mask.subarray(-w).includes(1))
  assert.ok(mask.some((p, i) => p && i % w === 0))
  assert.ok(mask.some((p, i) => p && i % w === w - 1))

  floodCheck(mask, w, 1, [mask.indexOf(1)])
  const edges = []
  for (let x = 0; x < w; x++) edges.push(x, mask.length - w + x)
  for (let y = 0; y < h; y++) edges.push(y * w, y * w + w - 1)
  floodCheck(mask, w, 0, edges)
}

function floodCheck(mask, w, value, seeds) {
  const remaining = mask.slice()
  const queue = []
  function visit(i) {
    if (remaining[i] !== value) return
    remaining[i] = 2
    queue.push(i)
  }
  for (const i of seeds) visit(i)
  for (let j = 0; j < queue.length; j++) {
    const i = queue[j]
    if (i % w) visit(i - 1)
    if (i % w < w - 1) visit(i + 1)
    visit(i - w)
    visit(i + w)
  }
  assert.equal(remaining.indexOf(value), -1)
}

function check(stroke, brush, kind, least = 1) {
  const before = structuredClone(stroke)
  const result = outline(stroke, { brush, least })
  assert.deepEqual(stroke, before)
  invariants(result)
  if (kind) assert.equal(result.kind, kind)
  return result
}

function shape(path, brush = 4, kind = 'filled') {
  return check(strokeOf(path, brush), brush, kind)
}

function sample(n, f) {
  return Array.from({ length: n + 1 }, (_, i) => f(i / n))
}

const square = [[0, 0], [60, 0], [60, 60], [0, 60], [0, 0]]

test('square, negative origin, tight crop, bottom-up rows and repeated points', () => {
  const path = square.flatMap(([x, y]) => [[x - 90, y - 12], [x - 90, y - 12]])
  const s = shape(path, 1)
  assert.deepEqual([s.x0, s.y0, s.w, s.h], [-90, -12, 61, 61])
  assert.ok(s.mask.every(p => p === 1))
  const triangle = shape([[0, 0], [90, 0], [0, 70], [0, 0]])
  assert.equal(pixel(triangle, 60, 10), 1)
  assert.equal(pixel(triangle, 60, 50), 0)
})

function roughCircle(radius, opening) {
  return sample(180, t => {
    const a = opening / 2 + t * (2 * Math.PI - opening)
    const r = radius * (1 + 0.015 * Math.cos(7 * a) + 0.008 * Math.cos(13 * a))
    return [r * Math.cos(a), r * Math.sin(a)]
  })
}

function length(path) {
  return path.slice(1).reduce((sum, [x, y], i) => sum + Math.hypot(x - path[i][0], y - path[i][1]), 0)
}

for (const [r, brush, byLength] of [[20, 9, false], [80, 3, true]]) {
  for (const offset of [-0.01, 0.01]) {
    test('rough circle at ' + (byLength ? '20% of length' : '3 brushes') + ' plus ' + offset, () => {
      let lo = 0
      let hi = Math.PI
      for (let i = 0; i < 40; i++) {
        const mid = (lo + hi) / 2
        const path = roughCircle(r, mid)
        if (length([path[0], path.at(-1)]) < Math.max(3 * brush, length(path) / 5) + offset) lo = mid
        else hi = mid
      }
      const path = roughCircle(r, lo)
      assert.equal(length(path) / 5 > 3 * brush, byLength)
      const s = shape(path, brush, offset < 0 ? 'filled' : 'line')
      assert.equal(pixel(s, 0, 0), Number(offset < 0))
    })
  }
}

test('figure of eight fills both lobes', () => {
  const path = sample(240, t => [50 * Math.sin(2 * Math.PI * t), 25 * Math.sin(4 * Math.PI * t)])
  const s = shape(path)
  for (const x of [-30, 30]) assert.equal(pixel(s, x, 0), 1)
  assert.equal(pixel(s, 0, 15), 0)
})

test('spiral with spaced turns remains open', () => {
  const path = sample(300, t => [(8 + 66 * t) * Math.cos(6 * Math.PI * t), (8 + 66 * t) * Math.sin(6 * Math.PI * t)])
  const s = shape(path, 3, 'line')
  assert.equal(pixel(s, 0, 0), 0)
})

test('lasso and 6 close to the interior of a long segment in either direction', () => {
  for (const gap of [7.99, 8, 8.01]) {
    const path = [[-80, 0], [70, 0], [70, 50], [0, 50], [0, gap]]
    for (const p of [path, path.toReversed()]) {
      const s = shape(p, 4, gap <= 8 ? 'filled' : 'line')
      assert.equal(pixel(s, 30, 20), Number(gap <= 8))
      assert.equal(pixel(s, -80, 0), 1)
    }
  }
  const six = [[45, 100], [0, 50], [0, 0], [50, 0], [50, 45], [7, 45]]
  assert.equal(pixel(shape(six), 25, 25), 1)
})

test('overshoot fills the loop without a shortcut across the tails', () => {
  const path = [[-18, 0], [60, 0], [60, 60], [0, 60], [0, -18]]
  const s = shape(path)
  assert.equal(pixel(s, 30, 30), 1)
  assert.equal(pixel(s, -6, -6), 0)
})

const lines = {
  straight: [[0, 0], [100, 60]],
  gentle: [[0, 0], [40, 30], [90, 55]],
  S: sample(100, t => [30 * Math.sin(2 * Math.PI * t), 90 * t]),
  C: roughCircle(40, Math.PI * 0.8),
  V: [[0, 80], [30, 0], [60, 80]],
  U: [[0, 80], [0, 0], [60, 0], [60, 80]],
  L: [[0, 80], [0, 0], [60, 0]],
  'tall U': [[0, 120], [0, 0], [22, 0], [22, 120]],
  'narrow V': [[0, 120], [11, 0], [22, 120]],
  'out and back': [[0, 0], [120, 80], [0, 0]]
}
for (const [name, path] of Object.entries(lines)) {
  test(name + ' stays a line', () => shape(path, 4, 'line'))
}

test('brush of 40, and gap exactly three brushes', () => {
  const path = [[0, 0], [150, 0], [150, 150], [0, 150], [0, 120]]
  const s = shape(path, 40)
  assert.equal(pixel(s, 75, 75), 1)
  assert.equal(pixel(s, -19, 60), 1)
  assert.equal(pixel(s, -21, 60), 0)
})

test('mask borders and a missing stretch of the painted outline', () => {
  const stroke = strokeOf(square, 1, [0, 0, 61, 61])
  stroke.mask.fill(0, 9, 40)
  assert.ok(check(stroke, 1, 'filled').mask.every(Boolean))
  const line = strokeOf([[0, 0], [0, 70], [40, 70]], 3, [0, 0, 41, 71])
  assert.equal(pixel(check(line, 3, 'line'), 35, 20), 0)
})

test('empty mask even with a path', () => {
  assert.equal(outline(blank(0, 0, 70, 70, square), { brush: 2, least: 8 }), null)
})

test('single click, jiggle and a small moving mark', () => {
  const click = check(strokeOf([[-3, 9]], 1), 1, 'dot', 9)
  assert.deepEqual([click.x0, click.y0, click.w, click.h], [-7, 5, 9, 9])
  assert.equal(pixel(click, -3, 9), 1)
  assert.equal(click.mask[0], 0)
  const jiggle = check(strokeOf([[0, 0], [2, 0]], 6), 6, 'dot', 4)
  assert.deepEqual([jiggle.w, jiggle.h], [9, 7])
  const small = check(strokeOf([[0, 0], [4, 0]], 1), 1, 'dot', 8)
  assert.deepEqual([small.w, small.h], [8, 8])
  shape([[0, 0], [0, 0], [0, 0]], 40, 'dot')
})

test('a pinhole fills but does not turn a thick line into an outline', () => {
  const stroke = strokeOf([[0, 0], [60, 0]], 8)
  stroke.mask[-stroke.y0 * stroke.w + 30 - stroke.x0] = 0
  assert.equal(pixel(check(stroke, 8, 'line'), 30, 0), 1)
})

test('largest piece wins, diagonal contact and row wrapping do not connect', () => {
  const stroke = blank(-4, 2, 6, 4, [[-4, 2], [0, 4]])
  stroke.mask.set([1, 1, 0, 0, 0, 1, 0, 0, 1, 1, 1, 0, 0, 0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0])
  const s = check(stroke, 2, 'line')
  assert.deepEqual([s.x0, s.y0, s.w, s.h], [-2, 3, 3, 2])
  assert.deepEqual([...s.mask], [1, 1, 1, 1, 1, 0])
})

test('a small round gap with sparse samples is distinct from a long U', () => {
  const path = sample(5, t => [5 * Math.cos(4.5 * t), 5 * Math.sin(4.5 * t)])
  assert.equal(pixel(shape(path, 3), 0, 0), 1)
})

test('both dimensions must exceed three brushes, excluding the tail', () => {
  for (const height of [12, 12.1]) {
    const expected = height > 12 ? 'filled' : 'line'
    const path = [[0, 0], [50, 0], [50, height], [0, height], [0, 7]]
    for (const p of [path, [[-80, -60], [-30, 0], ...path]]) {
      const s = shape(p, 4, expected)
      assert.equal(pixel(s, 25, 6), Number(height > 12))
    }
  }
})

test('one brush of movement is a dot, slightly more is a line', () => {
  shape([[0, 0], [4, 0]], 4, 'dot')
  shape([[0, 0], [4.01, 0]], 4, 'line')
})

test('fill classification counts additions to the selected piece', () => {
  for (const holes of [3, 4]) {
    const stroke = blank(0, 0, 12, 5, [[1, 2], [10, 2]])
    stroke.mask.fill(1)
    stroke.mask.fill(0, 26, 26 + holes)
    assert.ok(check(stroke, 2, holes === 3 ? 'line' : 'filled').mask.every(Boolean))
  }
})

test('a thick gap in the supplied mask is repaired across the width of the brush', () => {
  const stroke = strokeOf(square, 8)
  for (let y = -4; y <= 4; y++) {
    const start = (y - stroke.y0) * stroke.w + 15 - stroke.x0
    stroke.mask.fill(0, start, start + 30)
  }
  const s = check(stroke, 8, 'filled')
  for (let x = 15; x < 45; x++) assert.equal(pixel(s, x, -4), 1)
})

test('200 seeded scribbles', () => {
  let state = 1234567
  function random(n) {
    state = (Math.imul(1664525, state) + 1013904223) >>> 0
    return Math.floor(state * n / 2 ** 32)
  }
  for (let i = 0; i < 200; i++) {
    const path = [[random(100) - 50, random(100) - 50]]
    const brush = 1 + random(14)
    const least = 1 + random(18)
    const n = random(45)
    for (let j = 0; j < n; j++) {
      const [x, y] = path.at(-1)
      path.push([x + random(81) / 2 - 20, y + random(81) / 2 - 20])
    }
    const s = check(strokeOf(path, brush), brush, undefined, least)
    assert.ok(Math.max(s.w, s.h) >= least)
  }
})

test('1500 by 1000 with 5000 points in under 60 ms median', t => {
  const path = sample(4999, f => [750 + 720 * Math.cos(6.2 * f), 500 + 480 * Math.sin(6.2 * f)])
  const stroke = strokeOf(path, 6, [0, 0, 1500, 1000])
  const times = []
  for (let i = 0; i < 5; i++) {
    const start = performance.now()
    const result = outline(stroke, { brush: 6, least: 10 })
    times.push(performance.now() - start)
    assert.equal(result.kind, 'filled')
    assert.equal(pixel(result, 750, 500), 1)
  }
  t.diagnostic(times.map(ms => ms.toFixed(2) + ' ms').join(', '))
  const median = times.sort((a, b) => a - b)[2]
  assert.ok(median < 60, 'median was ' + median.toFixed(2) + ' ms')
})
