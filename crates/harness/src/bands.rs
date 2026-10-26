//! Bands: a measured value against the range a law or experiment allows. The verdict of anything is the worst of
//! what it contains.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Pass,
    /// The measure has no probe yet, so a pass is not evidence.
    Unprobed,
    Wrong,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Pass => "PASS",
            Verdict::Unprobed => "UNPROBED",
            Verdict::Wrong => "WRONG",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A physical law or experiment (brief 9.2).
    Law,
    /// Mass or energy accounting.
    Conservation,
    /// What the eye sees (brief 9.1.6).
    Realism,
}

#[derive(Clone, Debug)]
pub struct Band {
    pub name: String,
    pub kind: Kind,
    pub value: f64,
    pub lo: f64,
    pub hi: f64,
    pub unit: &'static str,
    /// The law and where the range comes from, including whether it has been checked against its source.
    pub basis: &'static str,
    pub measure: &'static str,
    pub verdict: Verdict,
}

#[allow(clippy::too_many_arguments, reason = "one band row's columns, called from tables of literals")]
pub fn judge(name: &str, kind: Kind, value: f64, lo: f64, hi: f64, unit: &'static str, basis: &'static str, measure: &'static str) -> Band {
    let inside = value.is_finite() && value >= lo && value <= hi;
    let verdict = if !inside {
        Verdict::Wrong
    } else if crate::measures::PROBED.contains(&measure) || measure == "exact" {
        Verdict::Pass
    } else {
        Verdict::Unprobed
    };
    Band { name: name.to_string(), kind, value, lo, hi, unit, basis, measure, verdict }
}

pub fn worst(bands: &[Band]) -> Verdict {
    bands.iter().map(|b| b.verdict).max().unwrap_or(Verdict::Pass)
}
