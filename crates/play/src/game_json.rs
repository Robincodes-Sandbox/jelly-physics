//! The game as JSON for the page and the checks (pixel-game-4#274): the mode and phase, whose turn and the seconds
//! left, each seat (its controller, team, health, whether out, where it is, the CPU's record), the turns played and
//! where the shots came down.

use crate::game::{Game, Mode, Phase};

impl Game {
    pub fn json(&self) -> String {
        let (phase, left_s, winner) = match self.phase {
            Phase::Aim { left_s } => ("aim", left_s, -1),
            Phase::Settle { t_s, .. } => ("settle", t_s, -1),
            Phase::Over { winner } => ("over", 0.0, winner.map_or(-1, i64::from)),
        };
        let current = self.seats.get(self.current).map_or(-1, |q| i64::from(q.host));
        let seats: Vec<String> = self
            .seats
            .iter()
            .map(|q| {
                let at = q.view.as_ref().map_or("null".into(), |v| format!("[{:.2},{:.2}]", v.centre[0], v.centre[1]));
                // The share of its parts' mass it has lost (negative where a lodged round outweighs what was struck).
                let lost = q.view.as_ref().map_or(1.0, |v| 1.0 - v.mass_kg / q.mass0.max(f64::MIN_POSITIVE));
                format!(
                    r#"{{"host":{},"team":{},"ctl":"{}","health":{:.4},"lost":{:.6},"out":{},"at":{},"cpu":{}}}"#,
                    q.host,
                    q.team,
                    q.ctl.name(),
                    q.health,
                    lost,
                    q.out,
                    at,
                    q.ctl.report().unwrap_or_else(|| "null".into())
                )
            })
            .collect();
        let log: Vec<String> = self
            .log
            .iter()
            .map(|t| format!(r#"{{"n":{},"host":{},"aim_s":{:.3},"fired":{},"settle_s":{:.3}}}"#, t.n, t.host, t.aim_s, t.fired, t.settle_s))
            .collect();
        let landings: Vec<String> = self
            .landings
            .iter()
            .map(|l| format!(r#"{{"host":{},"at":[{:.2},{:.2}],"struck":{},"t_s":{:.3}}}"#, l.host, l.at[0], l.at[1], l.struck.map_or(-1, i64::from), l.t_s))
            .collect();
        format!(
            r#"{{"mode":"{}","phase":"{}","left_s":{:.3},"winner":{},"current":{},"turn":{},"clock_s":{:.3},"aim_s":{},"body_m_s":{:.4},"matter_m_s":{:.4},"seats":[{}],"log":[{}],"landings":[{}]}}"#,
            if self.mode == Mode::Turns { "turns" } else { "realtime" },
            phase,
            left_s,
            winner,
            current,
            self.turn_n,
            self.clock_s,
            self.turns.aim_s,
            self.body_m_s,
            self.matter_m_s,
            seats.join(","),
            log.join(","),
            landings.join(",")
        )
    }
}
