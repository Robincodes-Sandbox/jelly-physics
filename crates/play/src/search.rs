//! The CPU's search for a shot (pixel-game-4#273): over each weapon's elevation and charge, a grid across the lay
//! limits and the charge's range, then rounds of steps about the best, each step halved when no neighbour is better.
//! Every candidate is flown by the `Oracle`, the engine's own preview, so a plan is the arc the shot will fly. A few
//! candidates a tick (`evals_per_tick`), so a search spreads over ticks and never stalls a frame.

use crate::control::{HostView, Oracle};
use crate::cpu::CpuRow;
use crate::mounts::POWER_MIN;

/// A shot planned: the weapon's slot and gun row, the elevation over the host's horizon, the bore it gives from +x,
/// the charge, where the arc ends (world pixels), whether it met something and whether that was the target, how far
/// the end is from the target's centre, pixels, and the score it is ranked by (`Search::score`, pixels, less better).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub slot: u32,
    pub row: usize,
    pub elev: f32,
    pub bore: f32,
    pub power: f32,
    pub end: [f32; 2],
    pub hit: bool,
    pub on_target: bool,
    pub miss_px: f32,
    pub score_px: f32,
}

impl Plan {
    /// Better: on the target beats meeting something else, which beats meeting nothing; then the lower score.
    pub fn beats(&self, other: &Plan) -> bool {
        let rank = |p: &Plan| u8::from(p.hit) + u8::from(p.on_target);
        rank(self) > rank(other) || (rank(self) == rank(other) && self.score_px < other.score_px)
    }

    pub fn json(&self) -> String {
        format!(
            r#"{{"slot":{},"row":{},"elev_deg":{:.3},"power":{:.4},"end":[{:.2},{:.2}],"hit":{},"on_target":{},"miss_px":{:.2},"score_px":{:.2}}}"#,
            self.slot,
            self.row,
            self.elev.to_degrees(),
            self.power,
            self.end[0],
            self.end[1],
            self.hit,
            self.on_target,
            self.miss_px,
            self.score_px
        )
    }
}

pub struct Search {
    weapons: Vec<(u32, usize)>,
    wi: usize,
    queue: Vec<(f32, f32)>,
    round: u32,
    rounds: u32,
    grid: (u32, u32),
    step: (f32, f32),
    first_step: (f32, f32),
    limits: ((f32, f32), (f32, f32)),
    /// The best of the weapon being searched, and of all so far.
    here: Option<Plan>,
    improved: bool,
    /// What a full charge is worth over the least, pixels of score (`CpuRow::charge_worth_m`).
    charge_worth_px: f32,
    pub best: Option<Plan>,
    pub evals: u32,
}

impl Search {
    /// A search over `weapons` (slot, gun row) on `me`, across its lay limits and the whole charge, at `pixel_m` a pixel.
    pub fn new(row: &CpuRow, me: &HostView, weapons: Vec<(u32, usize)>, pixel_m: f32) -> Search {
        // A host that fires at full charge (a figure's hand) is searched over its elevation alone.
        let grid = (row.grid_elevations.max(2), if me.full_charge { 1 } else { row.grid_powers.max(2) });
        let limits = ((me.elev_min, me.elev_max.max(me.elev_min)), (if me.full_charge { 1.0 } else { POWER_MIN }, 1.0));
        let step = ((limits.0.1 - limits.0.0) / (grid.0 - 1) as f32, (limits.1.1 - limits.1.0) / grid.1.saturating_sub(1).max(1) as f32);
        let mut s = Search {
            weapons,
            wi: 0,
            queue: Vec::new(),
            round: 0,
            rounds: row.refine_rounds,
            grid,
            step,
            first_step: step,
            limits,
            here: None,
            improved: false,
            charge_worth_px: row.charge_worth_m.max(0.0) / pixel_m.max(f32::MIN_POSITIVE),
            best: None,
            evals: 0,
        };
        s.fill();
        s
    }

    fn fill(&mut self) {
        let ((e0, _), (p0, _)) = self.limits;
        for i in 0..self.grid.0 {
            for j in 0..self.grid.1 {
                self.queue.push((e0 + self.step.0 * i as f32, p0 + self.step.1 * j as f32));
            }
        }
    }

    /// The steps about the weapon's best for the next round.
    fn neighbours(&mut self) {
        let Some(b) = self.here.as_ref() else { return };
        let ((e0, e1), (p0, p1)) = self.limits;
        let (de, dp) = self.step;
        let (e, p) = (b.elev, b.power);
        let n = [(e, (p + dp).min(p1)), (e, (p - dp).max(p0)), ((e + de).min(e1), p), ((e - de).max(e0), p)];
        self.queue.extend(n.into_iter().filter(|&q| q != (e, p)));
    }

    /// Up to `n` candidates flown toward host `target`'s centre `want` (world pixels). True once the search is over,
    /// `best` its answer.
    pub fn run(&mut self, me: &HostView, target: Option<u32>, want: [f32; 2], n: u32, oracle: &mut dyn Oracle) -> bool {
        let mut left = n.max(1);
        while left > 0 {
            let Some(&(slot, row)) = self.weapons.get(self.wi) else { return true };
            let Some((e, p)) = self.queue.pop() else {
                if !self.next_round() {
                    return true;
                }
                continue;
            };
            left -= 1;
            self.evals += 1;
            let bore = me.bore_for(e);
            let a = oracle.arc(me.id, row, me.muzzle_for(bore), bore, p);
            let miss_px = (a.end[0] - want[0]).hypot(a.end[1] - want[1]);
            let on_target = a.hit && target.is_some() && oracle.host_at(a.end) == target;
            let score_px = self.score(&a, want, on_target, miss_px, p);
            let plan = Plan { slot, row, elev: e, bore, power: p, end: a.end, hit: a.hit, on_target, miss_px, score_px };
            if self.here.as_ref().is_none_or(|h| plan.beats(h)) {
                self.here = Some(plan);
                self.improved = true;
            }
        }
        false
    }

    /// A shot on the target scores how far its centre is off the line the round was flying when it struck, so a
    /// shot into the middle of the target beats one that grazes its edge and an error either way still strikes; any
    /// other scores how far it ends from the centre. Less charge costs up to `charge_worth_px`: a hard shot strikes
    /// harder and flies flatter, so the error carries it less far.
    fn score(&self, a: &crate::preview::Arc, want: [f32; 2], on_target: bool, miss_px: f32, power: f32) -> f32 {
        let charge = (1.0 - power).max(0.0) / (1.0 - POWER_MIN) * self.charge_worth_px;
        let back = a.points.len().saturating_sub(4);
        let line = match a.points.get(back) {
            Some(q) if on_target => {
                let d = [a.end[0] - q[0], a.end[1] - q[1]];
                let len = d[0].hypot(d[1]);
                if len > 0.0 { ((want[0] - a.end[0]) * d[1] - (want[1] - a.end[1]) * d[0]).abs() / len } else { miss_px }
            }
            _ => miss_px,
        };
        line + charge
    }

    /// The queue is empty: the next round of steps, or the next weapon, or the end (false). A weapon whose best is
    /// on the target ends the search.
    fn next_round(&mut self) -> bool {
        if self.round < self.rounds {
            if !self.improved {
                self.step = (self.step.0 * 0.5, self.step.1 * 0.5);
            }
            self.round += 1;
            self.improved = false;
            self.neighbours();
            if !self.queue.is_empty() {
                return true;
            }
        }
        if let Some(h) = self.here.take() {
            let good = h.on_target;
            if self.best.as_ref().is_none_or(|b| h.beats(b)) {
                self.best = Some(h);
            }
            if good {
                return false;
            }
        }
        self.wi += 1;
        self.round = 0;
        self.improved = false;
        self.step = self.first_step;
        if self.wi >= self.weapons.len() {
            return false;
        }
        self.fill();
        true
    }
}
