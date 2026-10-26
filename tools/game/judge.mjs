// Judgement as data: data/game-bands.toml read and each scenario's measures held against it. A measure is ok inside
// its band, WRONG outside it or when it could not be taken, absent when it needs a channel the character does not
// fill yet (joints, feet, shake), and info when it has no band. A WRONG band with `known` names its ticket: still
// WRONG on the page, but it does not fail the run. A band with `guard = true` is the machine's safety, not the game's
// quality (docs/learnings/gpu-hangs.md), and is listed apart. The scenario's verdict is the worst of its measures.
import { readFileSync } from 'node:fs';

// The subset of TOML the bands file uses: comments, [[band]] tables, string, number and boolean values.
export function parseBands(text) {
  const bands = [];
  let cur = null;
  for (const raw of text.split('\n')) {
    const line = raw.replace(/\s+#[^"]*$/, '').trim();
    if (!line || line.startsWith('#')) continue;
    if (line === '[[band]]') { cur = {}; bands.push(cur); continue; }
    const mm = line.match(/^([\w.-]+)\s*=\s*(.+)$/);
    if (!mm || !cur) throw new Error(`game-bands.toml: cannot read "${line}"`);
    const v = mm[2].trim();
    cur[mm[1]] = v.startsWith('"') ? JSON.parse(v) : v === 'true' ? true : v === 'false' ? false : Number(v);
  }
  return bands;
}

export const loadBands = (path) => parseBands(readFileSync(path, 'utf8'));

function present(d, needs) {
  if (!needs) return true;
  if (needs === 'joints') return d.joints.length > 0;
  if (needs === 'feet') return d.feet.length > 0;
  return (d.channels[needs] ?? []).some((v) => v);
}

const RANK = { ok: 0, info: 0, absent: 0, WRONG: 2 };

// Rows for a scenario: one per band that applies (its own and the '*' ones), then any unbanded measure as info.
export function judge(name, d, measures, bands, aborted) {
  const rows = [];
  const mine = bands.filter((b) => b.scenario === name || b.scenario === '*');
  const seen = new Set();
  for (const b of mine) {
    const v = measures[b.name];
    if (v === undefined && b.scenario === '*') continue;
    seen.add(b.name);
    let verdict;
    if (!present(d, b.needs)) verdict = 'absent';
    else if (v === null || v === undefined || !Number.isFinite(v)) verdict = 'WRONG';
    else verdict = v >= b.low && v <= b.high ? 'ok' : 'WRONG';
    rows.push({ name: b.name, value: v ?? null, unit: b.unit ?? '', low: b.low, high: b.high, why: b.why ?? '', known: b.known ?? '', needs: b.needs ?? '', guard: !!b.guard, verdict });
  }
  for (const [k, v] of Object.entries(measures)) {
    if (seen.has(k) || k.startsWith('_')) continue;
    rows.push({ name: k, value: v, unit: '', low: null, high: null, why: '', known: '', needs: '', verdict: 'info' });
  }
  if (aborted) rows.unshift({ name: 'guard', value: null, unit: '', low: null, high: null, why: aborted, known: '', needs: '', guard: true, verdict: 'WRONG' });
  // Guard rows first: they are about the machine, not the game.
  rows.sort((a, b) => (b.guard ? 1 : 0) - (a.guard ? 1 : 0));
  const worst = rows.reduce((w, r) => (RANK[r.verdict] > RANK[w] ? r.verdict : w), 'ok');
  const unlisted = rows.some((r) => r.verdict === 'WRONG' && !r.known);
  return { rows, verdict: worst, unlisted };
}
