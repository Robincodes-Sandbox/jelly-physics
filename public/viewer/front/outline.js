function distance(a, b) {
  return Math.hypot(a[0] - b[0], a[1] - b[1])
}

function along(path, from, step, length) {
  let a = path[from]
  for (let i = from + step; path[i]; i += step) {
    const b = path[i]
    const d = distance(a, b)
    if (d > length) {
      const t = length / d
      return [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
    }
    length -= d
    a = b
  }
  return a
}

function cross(a, b, p) {
  return (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

function bounds([x, y]) {
  return { left: x, right: x, bottom: y, top: y }
}

function include(box, [x, y]) {
  box.left = Math.min(box.left, x)
  box.right = Math.max(box.right, x)
  box.bottom = Math.min(box.bottom, y)
  box.top = Math.max(box.top, y)
}

function large(box, brush) {
  return box.right - box.left > 3 * brush && box.top - box.bottom > 3 * brush
}

function measure(path) {
  const box = bounds(path[0])
  let length = 0
  let span = 0
  let far = path[0]
  for (let i = 1; i < path.length; i++) {
    include(box, path[i])
    length += distance(path[i - 1], path[i])
    const d = distance(path[0], path[i])
    if (d > span) {
      span = d
      far = path[i]
    }
  }
  return { box, length, far, span }
}

function project(p, a, b) {
  const dx = b[0] - a[0]
  const dy = b[1] - a[1]
  const squared = dx * dx + dy * dy
  if (!squared) return a
  const t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / squared
  if (t <= 0) return a
  if (t >= 1) return b
  return [a[0] + t * dx, a[1] + t * dy]
}

// Scan from a fixed tip so the tail beyond a near miss cannot inflate the loop's bounds.
function nearTip(path, step, brush) {
  const first = step > 0 ? 0 : path.length - 1
  const tip = path[first]
  const box = bounds(tip)
  let gap = 2 * brush
  let point
  for (let i = first + step; path[i]; i += step) {
    const p = project(tip, path[i - step], path[i])
    const d = distance(tip, p)
    if (d <= gap) {
      include(box, p)
      if (large(box, brush)) {
        point = p
        gap = d
      }
    }
    include(box, path[i])
  }
  return { tip, step, point, gap }
}

function intersects(path, a, b, first, step, skip) {
  for (let i = first + step; path[i]; i += step) {
    const p = path[i - step]
    const q = path[i]
    if (skip > 0) {
      skip -= distance(p, q)
      continue
    }
    if (cross(a, b, p) * cross(a, b, q) <= 0 && cross(p, q, a) * cross(p, q, b) < 0) return true
  }
  return false
}

function overshot(path, step, gap) {
  const first = step > 0 ? 0 : path.length - 1
  const reach = 2 * gap
  return intersects(path, path[first], along(path, first, step, reach), first, step, reach)
}

// A long U or V can pass the length test while its arms still point the same way.
function parallelArms(path, gap) {
  const last = path.length - 1
  const a = along(path, 0, 1, gap / 4)
  const b = along(path, last, -1, gap / 4)
  const dot = (a[0] - path[0][0]) * (b[0] - path[last][0]) + (a[1] - path[0][1]) * (b[1] - path[last][1])
  return dot > 0.85 * distance(a, path[0]) * distance(b, path[last])
}

function join(path, brush, { box, length, far, span }) {
  if (!large(box, brush)) return null
  const start = path[0]
  const end = path[path.length - 1]
  // A tilted line can have a large bounding box even when it doubles back exactly.
  if (!path.some(p => Math.abs(cross(start, far, p)) > brush * span)) return null

  const gap = distance(start, end)
  if (!gap) return { repair: true }
  const close = gap <= Math.max(3 * brush, 0.2 * length)
  if (close && gap > brush && length > 4 * gap && parallelArms(path, gap)) return null

  const head = nearTip(path, 1, brush)
  const tail = nearTip(path, -1, brush)
  const near = head.point && (!tail.point || head.gap < tail.gap) ? head : tail
  if (near.point && near.gap < gap) {
    if (!near.gap || overshot(path, near.step, near.gap)) return { repair: true }
    return { repair: true, bridge: [near.tip, near.point] }
  }
  if (!close) return null
  if (overshot(path, 1, gap) || overshot(path, -1, gap)) return { repair: true }
  // A shortcut through earlier turns would seal a spiral.
  if (intersects(path, start, end, 0, 1, 0)) return null
  return { repair: true, bridge: [start, end] }
}

function disc(mask, w, h, x, y, radius) {
  const bottom = Math.max(0, Math.ceil(y - radius))
  const top = Math.min(h - 1, Math.floor(y + radius))
  for (let row = bottom; row <= top; row++) {
    const dx = Math.sqrt(Math.max(0, radius * radius - (row - y) ** 2))
    const left = Math.max(0, Math.ceil(x - dx))
    const right = Math.min(w - 1, Math.floor(x + dx))
    if (left <= right) mask.fill(1, row * w + left, row * w + right + 1)
  }
}

function draw(stroke, a, b, brush, original) {
  const { mask, w, h, x0, y0 } = stroke
  const dx = b[0] - a[0]
  const dy = b[1] - a[1]
  const steps = Math.max(1, Math.ceil(Math.max(Math.abs(dx), Math.abs(dy))))
  let lastX = Math.round(a[0] - x0)
  let lastY = Math.round(a[1] - y0)
  for (let i = 0; i <= steps; i++) {
    const x = a[0] - x0 + dx * (i / steps)
    const y = a[1] - y0 + dy * (i / steps)
    const col = Math.round(x)
    const row = Math.round(y)
    if (col < 0 || col >= w || row < 0 || row >= h) continue
    const p = row * w + col
    if (!original || !original[p]) disc(mask, w, h, x, y, brush / 2)
    mask[p] = 1
    // A one-pixel diagonal needs an elbow for 4-connectivity.
    if (row !== lastY && col !== lastX && lastX >= 0 && lastX < w && lastY >= 0 && lastY < h) {
      if (!mask[lastY * w + col]) mask[row * w + lastX] = 1
    }
    lastX = col
    lastY = row
  }
}

// Exterior pixels stay separate from the paint and the holes it encloses.
const SEEN = 2
const OUTSIDE = 3
const KEEP = 4

// Each pending seed represents a horizontal run. A run can be reached from both sides.
function flood(mask, w, stack, seed, limit, mark) {
  let size = 0
  let left = w
  let right = 0
  let bottom = mask.length
  let top = 0
  let count = 1
  stack[0] = seed
  while (count) {
    let start = stack[--count]
    if (mask[start] > limit) continue
    const y = Math.floor(start / w)
    const line = y * w
    while (start > line && mask[start - 1] <= limit) start--
    let end = start
    while (end < line + w && mask[end] <= limit) mask[end++] = mark
    size += end - start
    left = Math.min(left, start - line)
    right = Math.max(right, end - line)
    bottom = Math.min(bottom, y)
    top = Math.max(top, y + 1)
    for (let offset = -w; offset <= w; offset += 2 * w) {
      if (start + offset < 0 || start + offset >= mask.length) continue
      let x = start + offset
      while (x < end + offset) {
        if (mask[x++] > limit) continue
        stack[count++] = x - 1
        while (x < end + offset && mask[x] <= limit) x++
      }
    }
  }
  return { size, seed, left, right, bottom, top }
}

function markOutside(mask, w, h, stack) {
  let inside = mask.length
  function outside(i) {
    if (mask[i] === 0) inside -= flood(mask, w, stack, i, 0, OUTSIDE).size
  }
  for (let x = 0; x < w; x++) {
    outside(x)
    outside(mask.length - w + x)
  }
  for (let y = 1; y < h - 1; y++) {
    outside(y * w)
    outside(y * w + w - 1)
  }
  return inside
}

function largest(mask, w, stack, remaining) {
  let best
  let pieces = 0
  for (let i = 0; remaining > 0; i++) {
    // The remaining zeros are holes. Visit them together with the painted pixels.
    if (mask[i] >= SEEN) continue
    const piece = flood(mask, w, stack, i, 1, SEEN)
    if (!best || piece.size > best.size) best = piece
    remaining -= piece.size
    pieces++
  }
  if (pieces > 1) flood(mask, w, stack, best.seed, SEEN, KEEP)
  best.mark = pieces > 1 ? KEEP : SEEN
  return best
}

function dot(x0, y0, w, h, least) {
  const d = Math.ceil(least)
  const mask = new Uint8Array(d * d)
  const r = (d - 1) / 2
  disc(mask, d, d, r, r, d / 2)
  x0 += Math.round((w - d) / 2)
  y0 += Math.round((h - d) / 2)
  return { x0, y0, w: d, h: d, mask, closed: false, kind: 'dot' }
}

function crop(stroke, pixels, piece, brush, least, still) {
  const { mask: input, w: stride } = stroke
  const { left, right, bottom, top, mark } = piece
  const x0 = stroke.x0 + left
  const y0 = stroke.y0 + bottom
  const w = right - left
  const h = top - bottom
  if (Math.max(w, h) < least) return dot(x0, y0, w, h, least)

  const mask = new Uint8Array(w * h)
  let added = 0
  let p = 0
  for (let y = bottom; y < top; y++) {
    for (let i = y * stride + left; i < y * stride + right; i++) {
      if (pixels[i] === mark) {
        mask[p] = 1
        added += 1 - input[i]
      }
      p++
    }
  }
  const closed = !still && added > Math.PI * brush * brush / 4
  return { x0, y0, w, h, mask, closed, kind: still ? 'dot' : closed ? 'filled' : 'line' }
}

export function outline(stroke, { brush, least }) {
  const { mask: input, w: stride, h: rows, path } = stroke
  if (!input.includes(1)) return null
  const pixels = new Uint8Array(input)
  const stats = path.length ? measure(path) : null
  const plan = stats && join(path, brush, stats)
  if (plan?.repair && input.includes(0)) {
    const work = { ...stroke, mask: pixels }
    for (let i = 1; i < path.length; i++) draw(work, path[i - 1], path[i], brush, input)
    if (plan.bridge) draw(work, ...plan.bridge, brush)
  }

  const stack = new Uint32Array(pixels.length)
  const inside = markOutside(pixels, stride, rows, stack)
  const piece = largest(pixels, stride, stack, inside)
  return crop(stroke, pixels, piece, brush, least, stats?.length <= brush)
}
