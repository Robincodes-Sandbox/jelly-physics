//! The crossing read back every tick (ADR 0050 stage C): one pair of neighbouring flats a tick in turn, a unit per
//! column of the pair's back flat `b`. Into
//!
//! - `cross.csv`, a row a tick: the pair, units with any flow, the sums of the discharge q and of its size, the
//!   quanta asked for each way (b particles; a positive want is a to b, a gives four a particles for each when a is
//!   the front), the grain trades among them, and units holding a viscous front;
//! - `units.csv`, a row per unit with anything in it: q, the accumulator, want, whether it trades grains, the levels
//!   ea and eb over the flat level, the viscous front, and the grains' accumulator, discharge and excess.
//!
//! A unit `u` is the back column `u`; with `wd` columns, it sits (u - wd / 2) of the back's pixels from the middle,
//! and for pair 0 holds the front's columns 2u - wd / 2 and the next.

use jp_gpu::Live;
use std::fmt::Write as _;

const UNIT_WORDS: usize = 16;

pub struct Depth {
    pub cross: String,
    pub units: String,
}

impl Depth {
    pub fn new() -> Depth {
        Depth {
            cross: String::from("tick,t,pair,flowing,q_sum,q_abs,want_ab,want_ba,grain_trades,fronts\n"),
            units: String::from("tick,pair,u,q,acc,want,grain,ea,eb,front,gacc,gq,gex\n"),
        }
    }

    pub fn record(&mut self, live: &Live, tick: u64, t: f32) -> Result<(), String> {
        let (pair, _, units) = live.crossing()?;
        let f = |u: usize, w: usize| f32::from_bits(units[UNIT_WORDS * u + w]);
        let (mut flowing, mut qs, mut qa, mut ab, mut ba, mut gt, mut fronts) = (0, 0.0f64, 0.0f64, 0i64, 0i64, 0, 0);
        for u in 0..units.len() / UNIT_WORDS {
            let (q, want, grain, front, gq) = (f(u, 0), units[UNIT_WORDS * u + 2] as i32, units[UNIT_WORDS * u + 11], f(u, 8), f(u, 13));
            if q == 0.0 && want == 0 && gq == 0.0 && front == 0.0 {
                continue;
            }
            flowing += usize::from(q != 0.0 || gq != 0.0);
            qs += f64::from(q);
            qa += f64::from(q.abs());
            if want > 0 {
                ab += i64::from(want)
            } else {
                ba -= i64::from(want)
            }
            gt += usize::from(grain == 1 && want != 0);
            fronts += usize::from(front != 0.0);
            let _ = writeln!(
                self.units,
                "{tick},{pair},{u},{q:.6},{:.4},{want},{grain},{:.3},{:.3},{front:.4},{:.4},{gq:.6},{:.4}",
                f(u, 1),
                f(u, 5),
                f(u, 6),
                f(u, 12),
                f(u, 14)
            );
        }
        let _ = writeln!(self.cross, "{tick},{t:.4},{pair},{flowing},{qs:.6},{qa:.6},{ab},{ba},{gt},{fronts}");
        Ok(())
    }
}
