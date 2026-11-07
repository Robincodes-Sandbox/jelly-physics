//! A figure saved and restored (pixel-game-4#300, docs/plans/figure2.md): everything that carries from one tick to
//! the next, the controller's box and motion and the figure's state, fall, health and gait, in the save files' bytes
//! (ADR 0031). The character, its scale and the grid are not written: a figure is restored into one built for the
//! same world, and one saved on another grid or at another size is refused. The pose is drawn again from the state.

use crate::controller::Intent;
use crate::figure::{Figure, State};
use crate::gait::Gait;
use jp_base::bytes::{Reader, Writer};
use jp_play::Matter;

/// The layout's version; a restore refuses any other.
pub const FIGURE_FORMAT: u32 = 1;

fn f2(w: &mut Writer, a: [f32; 2]) {
    w.f32(a[0]);
    w.f32(a[1]);
}

fn r2(r: &mut Reader) -> Result<[f32; 2], String> {
    Ok([r.f32()?, r.f32()?])
}

fn finite(a: &[f32]) -> bool {
    a.iter().all(|x| x.is_finite())
}

impl Figure {
    pub fn save(&self, w: &mut Writer) {
        w.u32(FIGURE_FORMAT);
        w.f32(self.pixel_m);
        w.f32(self.ch.skeleton.height_m);
        let c = &self.ctl;
        w.i32(c.at[0]);
        w.i32(c.at[1]);
        f2(w, c.sub);
        f2(w, c.v);
        w.f32(c.carried_kg);
        w.u8(u8::from(c.crouched) | u8::from(c.grounded) << 1 | u8::from(c.jumped) << 2 | u8::from(c.held) << 3);
        w.u32(c.air_ticks);
        w.i32(c.since_press.map_or(-1, |k| k.min(i32::MAX as u32) as i32));
        w.u8(self.state.code());
        w.f32(self.facing);
        f2(w, [self.gait.phase, self.gait.open]);
        w.f32(self.aim_rad);
        w.u8(u8::from(self.aiming) | u8::from(self.fire) << 1);
        f2(w, self.knock_m_s);
        f2(w, [self.theta, self.omega]);
        f2(w, [self.side, self.timer_s]);
        f2(w, self.last_feet);
        w.u32(self.falls);
        w.f32(self.health);
    }

    /// Restores what `save` wrote into this figure, built for the same world, and draws its pose on `m`. Errs,
    /// changing nothing, for another layout, grid or size, a state code out of range or a value not finite.
    pub fn restore(&mut self, m: &impl Matter, r: &mut Reader) -> Result<(), String> {
        let format = r.u32()?;
        if format != FIGURE_FORMAT {
            return Err(format!("figure: save format {format}, this build reads {FIGURE_FORMAT}"));
        }
        let (pixel_m, height_m) = (r.f32()?, r.f32()?);
        if pixel_m != self.pixel_m || height_m != self.ch.skeleton.height_m {
            return Err(format!("figure: saved on a {pixel_m} m grid at {height_m} m tall, not this world's"));
        }
        let mut n = self.clone();
        let c = &mut n.ctl;
        c.at = [r.i32()?, r.i32()?];
        c.sub = r2(r)?;
        c.v = r2(r)?;
        c.carried_kg = r.f32()?;
        let bits = r.u8()?;
        (c.crouched, c.grounded, c.jumped, c.held) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0);
        c.air_ticks = r.u32()?;
        let since = r.i32()?;
        c.since_press = u32::try_from(since).ok();
        let code = r.u8()?;
        n.state = State::from_code(code).ok_or_else(|| format!("figure: state code {code}"))?;
        n.facing = if r.f32()? < 0.0 { -1.0 } else { 1.0 };
        let [phase, open] = r2(r)?;
        n.gait = Gait { phase, open };
        n.aim_rad = r.f32()?;
        let bits = r.u8()?;
        (n.aiming, n.fire) = (bits & 1 != 0, bits & 2 != 0);
        n.knock_m_s = r2(r)?;
        [n.theta, n.omega] = r2(r)?;
        [n.side, n.timer_s] = r2(r)?;
        n.last_feet = r2(r)?;
        n.falls = r.u32()?;
        n.health = r.f32()?;
        let c = &n.ctl;
        let all = [c.sub[0], c.sub[1], c.v[0], c.v[1], c.carried_kg, phase, open, n.aim_rad, n.theta, n.omega, n.side, n.timer_s, n.health];
        if !finite(&all) || !finite(&n.knock_m_s) || !finite(&n.last_feet) {
            return Err("figure: a saved value is not finite".into());
        }
        n.health = n.health.clamp(0.0, 1.0);
        n.pose(m, &Intent::default());
        *self = n;
        Ok(())
    }
}
