//! Which passes the box needs, from the materials in it (ADR 0171). The friction and the viscosity each sweep the whole
//! grid, so a pass left on after its last particle has gone is paid for on every substep. A birth turns its pass on
//! before the tick that carries it (pour, place, emit, shape); the particles' own ids, read back with the fastest
//! speed, turn it on for a material that heat made and off once none is left.

use super::Live;
use crate::taken::MATERIALS;

/// Readings in a row without a family before its pass stops: a quarter of a second at 60 a second, so matter boiling
/// or freezing at the edge does not switch it back and forth.
const CLEAR_READINGS: u32 = 15;

/// Readings in a row that found no grain, and no viscous liquid.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Census {
    no_grains: u32,
    no_viscous: u32,
}

/// One family's pass after a reading: `found` turns it on, `CLEAR_READINGS` without it turn it off.
fn judge(on: bool, found: bool, clear: &mut u32) -> bool {
    *clear = if found { 0 } else { clear.saturating_add(1) };
    found || (on && *clear < CLEAR_READINGS)
}

impl Live {
    /// Sets the passes from the ids present at an earlier tick, a bit an id. Matter born since is not in them, so a
    /// reading behind a birth can only turn a pass on.
    pub(super) fn census(&mut self, ids: [u32; 2]) {
        let taken = &self.matter.taken;
        let any = |is: &dyn Fn(u32) -> bool| (1..MATERIALS as u32).any(|m| ids[m as usize / 32] >> (m % 32) & 1 == 1 && is(m));
        let (grains, viscous) = (any(&|m| taken.is_grain(m)), any(&|m| taken.is_viscous(m)));
        if self.rb.offered != self.offered_at_stats || !self.placed.is_empty() {
            self.present = Census::default();
            self.matter.grains |= grains;
            self.matter.viscous |= viscous;
            return;
        }
        let had = self.matter.grains;
        self.matter.grains = judge(had, grains, &mut self.present.no_grains);
        self.matter.viscous = judge(self.matter.viscous, viscous, &mut self.present.no_viscous);
        if had && !self.matter.grains {
            self.matter.forget_friction();
        }
    }

    /// Whether the friction and the viscosity run: (grains, viscous).
    pub fn passes_on(&self) -> (bool, bool) {
        (self.matter.grains, self.matter.viscous)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_stops_only_after_a_run_of_empty_readings() {
        let mut clear = 0;
        assert!(judge(false, true, &mut clear), "matter that heat made turns its pass on");
        for _ in 1..CLEAR_READINGS {
            assert!(judge(true, false, &mut clear));
        }
        assert!(judge(true, true, &mut clear), "one found again starts the count over");
        for _ in 1..CLEAR_READINGS {
            assert!(judge(true, false, &mut clear));
        }
        assert!(!judge(true, false, &mut clear));
    }
}
