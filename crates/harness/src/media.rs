//! PNG and MP4 output through ffmpeg (a tool on the machine, not a crate dependency). Raw RGBA goes in on stdin;
//! frames are scaled up with nearest-neighbour so pixels stay crisp.

use jp_render::Image;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn ffmpeg(args: &[&str], frames: &[&Image]) -> Result<(), String> {
    let Some(first) = frames.first() else { return Ok(()) };
    let size = format!("{}x{}", first.w, first.h);
    let mut child = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size])
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("ffmpeg: no stdin")?;
    for f in frames {
        stdin.write_all(&f.rgba).map_err(|e| format!("ffmpeg: {e}"))?;
    }
    #[allow(clippy::drop_non_drop, reason = "closes ffmpeg's stdin natively; on wasm32 the type has no Drop")]
    drop(stdin);
    let status = child.wait().map_err(|e| format!("ffmpeg: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("ffmpeg exited with {status}")) }
}

pub fn png(path: &Path, img: &Image, scale: u32) -> Result<(), String> {
    let vf = format!("scale=iw*{scale}:ih*{scale}:flags=neighbor");
    let p = path.to_string_lossy();
    ffmpeg(&["-i", "-", "-vf", &vf, "-frames:v", "1", &p], &[img])
}

pub fn mp4(path: &Path, frames: &[Image], fps: u32, scale: u32) -> Result<(), String> {
    let vf = format!("scale=trunc(iw*{scale}/2)*2:trunc(ih*{scale}/2)*2:flags=neighbor");
    let r = fps.to_string();
    let p = path.to_string_lossy();
    let refs: Vec<&Image> = frames.iter().collect();
    ffmpeg(&["-r", &r, "-i", "-", "-vf", &vf, "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18", "-movflags", "+faststart", &p], &refs)
}

/// Stacks images vertically with a separator row between them.
pub fn stack(images: &[&Image], gap: usize) -> Image {
    let w = images.iter().map(|i| i.w).max().unwrap_or(1);
    let h = images.iter().map(|i| i.h).sum::<usize>() + gap * images.len().saturating_sub(1);
    let mut out = Image::new(w, h);
    for px in out.rgba.as_chunks_mut::<4>().0 {
        px[..3].copy_from_slice(&[60, 62, 66]);
    }
    let mut row = 0;
    for i in images {
        out.blit(i, 0, row);
        row += i.h + gap;
    }
    out
}
