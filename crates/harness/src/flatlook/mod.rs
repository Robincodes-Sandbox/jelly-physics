//! Image measures on the flats' 3D look (ADR 0059, decision 3): pure functions over one frame and its provenance
//! (`jp_gpu::Prov`, a word a frame pixel saying what the look drew there), each one `Measure` of named numbers and,
//! where there is something to point at, a mask of the offending pixels. A defect is defined on what made a pixel, not
//! guessed from its colour: "a bar in the water" is a column whose kind, source or brightness differs from both sides
//! over many rows of one kind.
//!
//! Lengths are frame pixels. The viewer's canvas (1225 x 672) draws a look pixel as `LOOK_PX` frame pixels square, so
//! most thresholds are a count of look pixels times that.

mod bars;
mod boxes;
mod holes;
mod jets;
mod water;

pub use bars::{edges, streaks};
pub use boxes::{dark_faces, meniscus_climb, meniscus_teeth, opaque_water};
pub use holes::{cracks, flicker, holes};
pub use jets::jet_width;
pub use water::{crests, glass_lines, meniscus, slabs, under_water};

use jp_gpu::{Kind, Prov};

/// Frame pixels a look pixel spans on the viewer's canvas: every kind and colour comes in blocks this size.
pub const LOOK_PX: usize = 3;

/// One frame as measured: its provenance decoded and each pixel's luma.
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub prov: Vec<Prov>,
    /// Rec. 709 luma, 0 to 255.
    pub luma: Vec<f32>,
    /// Each column is in the picture: not background from top to bottom (the canvas's columns past the last whole
    /// look pixel). Measures skip the rest.
    pub inside: Vec<bool>,
}

impl Frame {
    /// `rgba` as `Live::capture` gives it and `prov` as `Live::provenance` does: rows from the top, the same size.
    pub fn new(w: usize, h: usize, rgba: &[u8], prov: &[u32]) -> Result<Frame, String> {
        if rgba.len() != 4 * w * h || prov.len() != w * h {
            return Err(format!("frame {w} x {h}: {} bytes of colour, {} words of provenance", rgba.len(), prov.len()));
        }
        let luma = rgba.as_chunks::<4>().0.iter().map(|p| 0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])).collect();
        Ok(Frame::of(w, h, prov.iter().map(|&v| Prov::decode(v)).collect(), luma))
    }

    fn of(w: usize, h: usize, prov: Vec<Prov>, luma: Vec<f32>) -> Frame {
        let inside = (0..w).map(|x| (0..h).any(|y| prov[y * w + x].kind != Kind::Background)).collect();
        Frame { w, h, prov, luma, inside }
    }

    pub fn kind(&self, x: usize, y: usize) -> Kind {
        self.prov[y * self.w + x].kind
    }
}

/// A frame and its provenance as one file: width, height, the colours, the words, little-endian.
pub fn raw_frame(w: u32, h: u32, rgba: &[u8], words: &[u32]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(8 + rgba.len() + 4 * words.len());
    raw.extend(w.to_le_bytes());
    raw.extend(h.to_le_bytes());
    raw.extend(rgba);
    raw.extend(words.iter().flat_map(|v| v.to_le_bytes()));
    raw
}

/// `raw_frame`'s file read back: width, height, colours, words.
pub fn read_frame(path: &std::path::Path) -> Result<(usize, usize, Vec<u8>, Vec<u32>), String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let word = |i: usize| b.get(4 * i..4 * i + 4).map(|v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]));
    let (w, h) = (word(0).unwrap_or(0) as usize, word(1).unwrap_or(0) as usize);
    if b.len() != 8 + 8 * w * h {
        return Err(format!("{}: {} bytes for {w} x {h}", path.display(), b.len()));
    }
    let rgba = b[8..8 + 4 * w * h].to_vec();
    let words = b[8 + 4 * w * h..].as_chunks::<4>().0.iter().map(|v| u32::from_le_bytes(*v)).collect();
    Ok((w, h, rgba, words))
}

/// One measure: its name, its numbers, and the pixels it blames (a frame-sized mask) when it blames any.
#[derive(Clone, Debug)]
pub struct Measure {
    pub name: &'static str,
    pub values: Vec<(&'static str, f64)>,
    pub mask: Option<Vec<bool>>,
}

impl Measure {
    pub fn get(&self, key: &str) -> Option<f64> {
        self.values.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    /// The pixels blamed.
    pub fn blamed(&self) -> usize {
        self.mask.as_ref().map_or(0, |m| m.iter().filter(|b| **b).count())
    }
}

impl std::fmt::Display for Measure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:<12}", self.name)?;
        for (k, v) in &self.values {
            if v.fract() == 0.0 && v.abs() < 1e9 {
                write!(f, "  {k} {v}")?;
            } else {
                write!(f, "  {k} {v:.3}")?;
            }
        }
        Ok(())
    }
}

/// Every one-frame measure.
pub fn all(f: &Frame) -> Vec<Measure> {
    let (v, h) = streaks(f);
    vec![
        v,
        h,
        edges(f),
        holes(f),
        under_water(f),
        meniscus(f),
        crests(f),
        slabs(f),
        cracks(f),
        glass_lines(f),
        opaque_water(f),
        dark_faces(f),
        meniscus_climb(f),
        meniscus_teeth(f),
        jet_width(f),
    ]
}

/// Each measure's overlay colour, by its name.
pub fn colour(name: &str) -> [u8; 3] {
    match name {
        "v streaks" => [255, 0, 255],
        "h streaks" => [255, 140, 0],
        "edges" => [255, 255, 0],
        "holes" => [0, 255, 0],
        "under water" => [255, 0, 0],
        "meniscus" => [0, 255, 255],
        "crests" => [255, 255, 255],
        "slabs" => [60, 120, 255],
        "cracks" => [160, 255, 160],
        "flicker" => [255, 80, 160],
        "glass lines" => [255, 255, 160],
        "opaque water" => [0, 160, 255],
        "dark faces" => [255, 60, 60],
        "meniscus climb" => [255, 200, 0],
        "meniscus teeth" => [255, 0, 200],
        "jet width" => [0, 255, 120],
        _ => [128, 128, 128],
    }
}

/// The frame dimmed to a third with each measure's mask painted over it in its colour, later measures on top.
pub fn overlay(f: &Frame, rgba: &[u8], measures: &[Measure]) -> Vec<u8> {
    let mut out: Vec<u8> = rgba.iter().enumerate().map(|(i, &c)| if i % 4 == 3 { 255 } else { c / 3 }).collect();
    for m in measures {
        let Some(mask) = &m.mask else { continue };
        let c = colour(m.name);
        for (i, _) in mask.iter().enumerate().filter(|(_, b)| **b).take(f.w * f.h) {
            out[4 * i..4 * i + 3].copy_from_slice(&c);
        }
    }
    out
}

/// A connected set of pixels (4-neighbours) and its bounds.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Blob {
    pub px: usize,
    pub x0: usize,
    pub x1: usize,
    pub y0: usize,
    pub y1: usize,
}

impl Blob {
    pub fn tall(&self) -> usize {
        self.y1 - self.y0 + 1
    }
    pub fn wide(&self) -> usize {
        self.x1 - self.x0 + 1
    }
}

/// The 4-connected blobs of `mask`, `w` wide.
pub(crate) fn blobs(mask: &[bool], w: usize) -> Vec<Blob> {
    label(mask, w).0
}

/// The 4-connected blobs of `mask`, `w` wide, and each pixel's blob (`usize::MAX` off the mask).
pub(crate) fn label(mask: &[bool], w: usize) -> (Vec<Blob>, Vec<usize>) {
    let h = mask.len() / w.max(1);
    let mut seen = vec![usize::MAX; mask.len()];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for s in 0..mask.len() {
        if !mask[s] || seen[s] != usize::MAX {
            continue;
        }
        seen[s] = out.len();
        stack.push(s);
        let mut b = Blob { px: 0, x0: s % w, x1: s % w, y0: s / w, y1: s / w };
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            b.px += 1;
            (b.x0, b.x1, b.y0, b.y1) = (b.x0.min(x), b.x1.max(x), b.y0.min(y), b.y1.max(y));
            let n = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
            for j in n.into_iter().flatten() {
                if mask[j] && seen[j] == usize::MAX {
                    seen[j] = out.len();
                    stack.push(j);
                }
            }
        }
        out.push(b);
    }
    (out, seen)
}

/// `mask` keeping only the pixels in a vertical run of at least `n` set pixels.
pub(crate) fn keep_tall(mask: &[bool], w: usize, n: usize) -> Vec<bool> {
    let h = mask.len() / w.max(1);
    let mut out = vec![false; mask.len()];
    for x in 0..w {
        let mut y = 0;
        while y < h {
            if !mask[y * w + x] {
                y += 1;
                continue;
            }
            let y0 = y;
            while y < h && mask[y * w + x] {
                y += 1;
            }
            if y - y0 >= n {
                (y0..y).for_each(|r| out[r * w + x] = true);
            }
        }
    }
    out
}

/// `mask` keeping only the pixels in a horizontal run of at least `n` set pixels.
pub(crate) fn keep_wide(mask: &[bool], w: usize, n: usize) -> Vec<bool> {
    let mut out = vec![false; mask.len()];
    for (row, o) in mask.chunks(w.max(1)).zip(out.chunks_mut(w.max(1))) {
        let mut x = 0;
        while x < row.len() {
            if !row[x] {
                x += 1;
                continue;
            }
            let x0 = x;
            while x < row.len() && row[x] {
                x += 1;
            }
            if x - x0 >= n {
                o[x0..x].iter_mut().for_each(|b| *b = true);
            }
        }
    }
    out
}

/// A frame built from kinds, lumas, flats and columns given per pixel, for the tests.
#[cfg(test)]
pub(crate) fn synth(w: usize, h: usize, px: impl Fn(usize, usize) -> (Kind, f32, u32, u32, Option<f32>)) -> Frame {
    let mut prov = Vec::with_capacity(w * h);
    let mut luma = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (kind, l, flat, col, depth) = px(x, y);
            prov.push(Prov { kind, depth, flat, col });
            luma.push(l);
        }
    }
    Frame::of(w, h, prov, luma)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blobs_and_runs() {
        let w = 6;
        #[rustfmt::skip]
        let m = [
            true, true, false, false, false, true,
            false, true, false, false, false, true,
            false, false, false, true, false, true,
        ];
        let b = blobs(&m, w);
        assert_eq!(b.len(), 3);
        assert_eq!((b[0].px, b[0].wide(), b[0].tall()), (3, 2, 2));
        assert_eq!(b[1].tall(), 3);
        let t = keep_tall(&m, w, 3);
        assert_eq!(t.iter().filter(|b| **b).count(), 3);
        assert!(t[5] && t[11] && t[17]);
        let wide = keep_wide(&m, w, 2);
        assert_eq!(wide.iter().filter(|b| **b).count(), 2);
    }

    #[test]
    fn frame_checks_sizes() {
        assert!(Frame::new(2, 2, &[0; 16], &[0; 4]).is_ok());
        assert!(Frame::new(2, 2, &[0; 12], &[0; 4]).is_err());
    }
}
