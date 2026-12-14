//! Optional setup section after the gelatin records. Reference rigid bodies by their order on disk.
use super::{GpuView, Mask, Pose, Reader, push_f32, push_u32};
use jp_bodies::Pin;
use jp_play::robots::{LIMIT, Robot};
use jp_play::runner::{MAX_SPEED, Runner};

const MAGIC: &[u8; 4] = b"WKS1";

pub(super) fn write(view: &GpuView, out: &mut Vec<u8>) {
    let bodies = &view.sim.bodies;
    let n = bodies.pins().count();
    if n == 0 && view.player.is_none() && view.robots.is_empty() {
        return;
    }
    out.extend_from_slice(MAGIC);
    push_u32(out, n as u32);
    for (id, q) in bodies.pins() {
        let i = super::saved_bodies(view).position(|(b, _)| b.id == id);
        push_u32(out, i.map_or(u32::MAX, |i| i as u32));
        out.push(q.mode as u8);
        out.push(u8::from(q.burnt));
        for f in [q.local_m[0], q.local_m[1], q.at_m[0], q.at_m[1], q.zero, q.drive, q.strength, q.heat, q.stroke_s, q.strain] {
            push_f32(out, f);
        }
    }
    out.push(u8::from(view.player.is_some()));
    if let Some(p) = &view.player {
        let r = &p.state;
        out.push(r.frame as u8);
        out.push(p.slot);
        for f in [r.at[0], r.at[1], r.v[0], r.v[1], r.health, r.burning, r.air_s, r.temp_k, r.wet] {
            push_f32(out, f);
        }
    }
    if !view.robots.is_empty() {
        out.extend_from_slice(b"BOT1");
        push_u32(out, view.robots.len() as u32);
        for e in &view.robots {
            let r = &e.state;
            out.push(u8::from(r.flying));
            out.push(u8::from(r.left));
            for f in [r.at[0], r.at[1], r.v[0], r.v[1], r.hp, r.age, r.retreat, r.flash, r.phase] {
                push_f32(out, f);
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Setup {
    robots: Vec<Robot>,
    mounts: Vec<(usize, Pin)>,
    player: Option<(Runner, u8)>,
}

fn fields<const N: usize>(r: &mut Reader<'_>) -> Result<[f32; N], String> {
    let mut a = [0.; N];
    for v in &mut a {
        *v = r.f32()?;
        if !v.is_finite() {
            return Err("non-finite workshop value".into());
        }
    }
    Ok(a)
}

pub(super) fn read(tail: &mut &[u8], bodies: &[(Pose, Mask)], view: &GpuView) -> Result<Setup, String> {
    let mut setup = Setup::default();
    let Some(section) = tail.strip_prefix(MAGIC) else { return Ok(setup) };
    let mut r = Reader::new(section);
    let s = view.sim.settings.pixel_size_m;
    let count = r.u32()? as usize;
    if count > crate::workshop::LIMIT || count > bodies.len() {
        return Err("invalid pin count".into());
    }
    for _ in 0..count {
        let i = r.u32()? as usize;
        let Some((p, mask)) = bodies.get(i) else { return Err("unknown pin owner".into()) };
        let mode = crate::workshop::mode(r.u8()?).ok_or("unknown pin type")?;
        let burnt = r.u8()? != 0;
        let [x, y, a, b, zero, drive, strength, heat, stroke_s, strain] = fields(&mut r)?;
        let err = (a - p.x_m - x * p.cos + y * p.sin).hypot(b - p.y_m - x * p.sin - y * p.cos);
        if mask.at((x / s).floor() as i32, (y / s).floor() as i32) == 0
            || !err.is_finite()
            || err > 4. * s
            || !(-3.15..=3.15).contains(&zero)
            || drive.abs() > 1.
            || !(0.2..=3.).contains(&strength)
            || !(0.0..=0.72).contains(&stroke_s)
            || !(0.0..=1.).contains(&heat)
            || !(0.0..=1.).contains(&strain)
            || setup.mounts.iter().any(|(owner, _)| *owner == i)
        {
            return Err("invalid pin state".into());
        }
        setup.mounts.push((i, Pin { mode, burnt, local_m: [x, y], at_m: [a, b], zero, drive, strength, heat, stroke_s, strain, load: 0., torque_nm: 0. }));
    }
    if r.u8()? != 0 {
        let frame = r.u8()? as usize;
        let slot = r.u8()?;
        let [x, y, u, v, hp, burn, air, temp, wet] = fields(&mut r)?;
        if frame >= 12
            || !(1..=5).contains(&slot)
            || u.abs().max(v.abs()) > MAX_SPEED + 0.5
            || !(-128.0..=view.sensed.w as f32 + 128.).contains(&x)
            || !(-128.0..=view.sensed.h as f32 + 512.).contains(&y)
        {
            return Err("invalid player state".into());
        }
        let mut actor = Runner::new([x, y], view.play_density());
        actor.frame = frame;
        actor.v = [u, v];
        actor.health = hp.clamp(0., 100.);
        actor.burning = burn.clamp(0., 2.);
        actor.air_s = air.clamp(0., 60.);
        actor.temp_k = temp.clamp(150., 1500.);
        actor.wet = wet.clamp(0., 1.);
        setup.player = Some((actor, slot));
    }
    if section[r.at..].starts_with(b"BOT1") {
        r.at += 4;
        let n = r.u32()? as usize;
        if n > LIMIT {
            return Err("invalid robot count".into());
        }
        for _ in 0..n {
            let flying = r.u8()?;
            let left = r.u8()?;
            let [x, y, u, v, hp, age, retreat, flash, phase] = fields(&mut r)?;
            if flying > 1
                || left > 1
                || !(0.0..=100.).contains(&hp)
                || age < 0.
                || !(0.0..=1.3).contains(&retreat)
                || !(0.0..=1.).contains(&flash)
                || !(0.0..2.).contains(&phase)
                || u.abs().max(v.abs()) > MAX_SPEED
                || !(-128.0..=view.sensed.w as f32 + 128.).contains(&x)
                || !(-128.0..=view.sensed.h as f32 + 512.).contains(&y)
            {
                return Err("invalid robot state".into());
            }
            setup.robots.push(Robot { flying: flying == 1, left: left == 1, at: [x, y], v: [u, v], hp, age, retreat, flash, phase });
        }
    }
    *tail = &section[r.at..];
    Ok(setup)
}

impl Setup {
    pub(super) fn restore(self, view: &mut GpuView, ids: &[Option<u32>]) {
        let s = view.sim.settings.pixel_size_m;
        for (i, pin) in self.mounts {
            if let Some(id) = ids[i] {
                view.sim.bodies.bind_pin(id, pin, s);
            }
        }
        if let Some((actor, slot)) = self.player {
            view.put_player(actor, slot);
        }
        for robot in self.robots {
            view.put_robot(robot);
        }
    }
}
