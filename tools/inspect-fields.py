#!/usr/bin/env python3
"""Pictures from target/inspect/<scenario>/parts-<s>.bin for the inspection page, written beside its frames in
public/inspect/<scenario>/:

  vy <scenario> <flat> <from_s> <to_s>   field-vy-<flat>-<a>-<b>.png: how fast matter rose per 4 px block over those
                                         seconds, from each particle's move between dumps a second apart; red up,
                                         blue down, 2 cm/s to full colour, grey where it held still
  voids <scenario> <flat> <s> <material> field-voids-<flat>-<s>-<material>.png: its pixels, its voids in red, its
                                         pixels holding two or more particles in yellow
  temp <scenario> <flat> <s>             field-temp-<flat>-<s>.png: each pixel's hottest particle, 20 C black to
                                         1200 C white, water boiling at 100 C marked cyan

Temperature is enthalpy over specific heat past 20 C, latent heats left out, so a melt or a boil reads high."""
import re, sys
from pathlib import Path
import numpy as np
from PIL import Image

D, H, W, WALL = 0.015, 256, 408, 4
RAW, OUT = Path('target/inspect'), Path('public/inspect')
# The material table's names and specific heats, in id order (air is 0), read without a TOML parser.
BLOCKS = open('data/materials.toml').read().split('[[material]]')[1:]
NAMES = ['air'] + [re.search(r'^name = "(\w+)"', b, re.M).group(1) for b in BLOCKS]
CP = np.array([1.0] + [float(m.group(1)) if (m := re.search(r'^specific_heat_j_kg_k = ([\d.e+]+)', b, re.M)) else 1000.0 for b in BLOCKS])
SCALE = 3


def load(sc, s):
    a = np.fromfile(RAW / sc / f'parts-{s}.bin', dtype=np.float32).reshape(-1, 8)
    px = np.clip(np.floor(a[:, 0] / D).astype(int), 0, W - 1)
    py = np.floor(a[:, 1] / D).astype(int)
    f = np.clip((py - 4) // H, 0, 4)  # the floor's top bounds a band: spray pins under the next one's floor
    fy = a[:, 1] / D - np.floor(a[:, 1] / D)
    return dict(px=px, py=np.clip(py - f * H, 0, H - 1), f=f, fy=fy, m=a[:, 4].astype(int), vx=a[:, 2], vy=a[:, 3], h=a[:, 6])


def save(rgb, path, top=None):
    # Rows run up the flat; the picture's run down. Crop to the rows with matter in them, a margin over.
    rows = np.where(rgb.reshape(rgb.shape[0], -1).max(1) > 30)[0]
    hi = min(H, (rows.max() + 12) if top is None and len(rows) else (top or H))
    img = np.flipud(rgb[:hi])
    Image.fromarray(img.astype(np.uint8)).resize((img.shape[1] * SCALE, img.shape[0] * SCALE), Image.NEAREST).save(path)
    print(path, img.shape)


def vy(sc, flat, a, b):
    # Motion, not the stored velocity: at rest the solver leaves a residual in v (the sea's surface reads -2 cm/s while
    # it moves -0.2), so each particle's rise from one dump to the next, where the buffer's order held (same material,
    # under 5 px apart), averaged per 4 px block over the seconds a to b.
    B = 4
    sums, cnt = np.zeros((H // B, W // B)), np.zeros((H // B, W // B))
    for s in range(int(a), int(b)):
        p, q = load(sc, s), load(sc, s + 1)
        n = min(len(p['m']), len(q['m']))
        dy = (q['py'][:n] + q['f'][:n] * H) - (p['py'][:n] + p['f'][:n] * H) + (q['fy'][:n] - p['fy'][:n])
        dx = q['px'][:n] - p['px'][:n]
        ok = (p['f'][:n] == int(flat)) & (q['m'][:n] == p['m'][:n]) & (np.hypot(dx, dy) < 5)
        np.add.at(sums, (p['py'][:n][ok] // B, p['px'][:n][ok] // B), dy[ok] * D)
        np.add.at(cnt, (p['py'][:n][ok] // B, p['px'][:n][ok] // B), 1)
    mean = np.where(cnt > 0, sums / np.maximum(cnt, 1), 0)
    t = np.clip(mean / 0.02, -1, 1)
    rgb = np.zeros((H // B, W // B, 3))
    rgb[..., 0] = np.where(t > 0, 70 + 185 * t, 70 * (1 + t))
    rgb[..., 2] = np.where(t < 0, 70 - 185 * t, 70 * (1 - t))
    rgb[..., 1] = 70 * (1 - abs(t))
    rgb[cnt == 0] = 0
    big = np.repeat(np.repeat(rgb, B, 0), B, 1)
    save(big, OUT / sc / f'field-vy-{flat}-{a}-{b}.png')
    return mean


def voids(sc, flat, s, mat):
    p = load(sc, s)
    sel = (p['f'] == int(flat)) & (p['m'] == NAMES.index(mat))
    g = np.zeros((H, W), int)
    np.add.at(g, (p['py'][sel], p['px'][sel]), 1)
    b = g > 0
    above = np.flip(np.maximum.accumulate(np.flip(b, 0), 0), 0)
    hole = ~b & np.roll(b, 1, 1) & np.roll(b, -1, 1) & np.roll(above, -1, 0)
    rgb = np.zeros((H, W, 3))
    rgb[b] = (110, 80, 50)
    rgb[g >= 2] = (220, 200, 60)
    rgb[hole] = (230, 60, 50)
    save(rgb, OUT / sc / f'field-voids-{flat}-{s}-{mat}.png')


def temp(sc, flat, s):
    p = load(sc, s)
    on = p['f'] == int(flat)
    t = 20 + p['h'][on] / CP[p['m'][on]]
    g = np.full((H, W), -1.0)
    np.maximum.at(g, (p['py'][on], p['px'][on]), t)
    k = np.clip((g - 20) / 1180, 0, 1) ** 0.5
    rgb = np.stack([255 * np.clip(k * 1.6, 0, 1), 255 * np.clip(k * 1.6 - 0.5, 0, 1), 255 * np.clip(k * 2 - 1, 0, 1)], -1)
    rgb[(g >= 0) & (k < 0.02)] = (40, 40, 48)
    water = np.zeros((H, W), bool)
    w = on & (p['m'] == NAMES.index('water'))
    hot = w & (20 + p['h'] / CP[p['m']] >= 99)
    water[p['py'][hot], p['px'][hot]] = True
    rgb[water] = (60, 230, 230)
    save(rgb, OUT / sc / f'field-temp-{flat}-{s}.png')


if __name__ == '__main__':
    {'vy': vy, 'voids': voids, 'temp': temp}[sys.argv[1]](*sys.argv[2:])
