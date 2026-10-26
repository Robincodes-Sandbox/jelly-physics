//! The only maths the simulation may call beyond `+ - * /`. `sqrt` and `floor` are exact under IEEE 754 on every
//! target; transcendentals will be added here from a pure-software library, never the platform's.

#[inline]
pub fn sqrt(x: f32) -> f32 {
    x.sqrt()
}

#[inline]
pub fn floor(x: f32) -> f32 {
    x.floor()
}

#[inline]
pub fn floor_i32(x: f32) -> i32 {
    x.floor() as i32
}

/// Degrees to radians with an exact constant, so tables can be written in degrees.
pub const DEG: f32 = core::f32::consts::PI / 180.0;

/// sin and tan of small angles for material constants, by a fixed odd polynomial (|x| <= pi/2, error under 1e-6).
/// Deterministic everywhere because it is only multiplies and adds in a fixed order.
pub fn sin(x: f32) -> f32 {
    let x2 = x * x;
    let mut t = x;
    let mut sum = x;
    let mut k = 1.0f32;
    for _ in 0..7 {
        t = -t * x2 / ((k + 1.0) * (k + 2.0));
        sum += t;
        k += 2.0;
    }
    sum
}

pub fn cos(x: f32) -> f32 {
    sqrt((1.0 - sin(x) * sin(x)).max(0.0))
}

/// sin and cos of any angle, for directions that turn all the way round (the hose's aim, ADR 0051): `x` is brought
/// into [-pi, pi), then reflected about +-pi/2 into the polynomials' range, cos taking the sign of the side it was on,
/// and cos by its own even series (`cos` above loses digits near pi/2). `sin` and `cos` stay as they are, since
/// material constants and the reference hashes use them.
pub fn sin_cos(x: f32) -> (f32, f32) {
    const PI: f32 = core::f32::consts::PI;
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let x = x - 2.0 * PI * floor_i32((x + PI) / (2.0 * PI)) as f32;
    if x > 0.5 * PI {
        (sin(PI - x), -even_cos(PI - x))
    } else if x < -0.5 * PI {
        (sin(-PI - x), -even_cos(-PI - x))
    } else {
        (sin(x), even_cos(x))
    }
}

/// cos by its even series, |x| <= pi/2, in the same fixed order as `sin`.
fn even_cos(x: f32) -> f32 {
    let x2 = x * x;
    let mut t = 1.0f32;
    let mut sum = 1.0f32;
    let mut k = 0.0f32;
    for _ in 0..7 {
        t = -t * x2 / ((k + 1.0) * (k + 2.0));
        sum += t;
        k += 2.0;
    }
    sum
}

pub fn tan(x: f32) -> f32 {
    sin(x) / cos(x)
}

const LN2: f32 = core::f32::consts::LN_2;

/// Natural logarithm for x > 0 (0 and below give the log of the smallest normal): x = m 2^e with m in
/// [sqrt(1/2), sqrt(2)), ln m = 2 atanh((m - 1) / (m + 1)) by its odd series. Relative error under 1e-6.
pub fn ln(x: f32) -> f32 {
    let x = x.max(f32::MIN_POSITIVE);
    let bits = x.to_bits();
    let mut e = ((bits >> 23) & 0xff) as i32 - 127;
    let mut m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    if m > core::f32::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 1.0f32;
    for _ in 0..6 {
        term *= t2;
        k += 2.0;
        sum += term / k;
    }
    e as f32 * LN2 + 2.0 * sum
}

/// e^x, clamped to the normal range: x = k ln 2 + r with |r| <= ln 2 / 2, e^r by its Taylor series, times 2^k.
pub fn exp(x: f32) -> f32 {
    let x = x.clamp(-87.0, 88.0);
    let k = floor(x / LN2 + 0.5);
    let r = x - k * LN2;
    let mut term = 1.0f32;
    let mut sum = 1.0f32;
    let mut n = 0.0f32;
    for _ in 0..9 {
        n += 1.0;
        term = term * r / n;
        sum += term;
    }
    sum * f32::from_bits(((k as i32 + 127) as u32) << 23)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_matches_platform_closely() {
        for i in 0..70 {
            // material angles; tan loses precision near 90
            let x = i as f32 * DEG;
            assert!((sin(x) - x.sin()).abs() < 2e-6, "{i}");
            assert!((tan(x) - x.tan()).abs() / x.tan().max(1.0) < 1e-5, "{i}");
        }
    }

    #[test]
    fn sin_cos_turns_all_the_way_round() {
        for i in -720..=720 {
            let x = i as f32 * DEG;
            let (s, c) = sin_cos(x);
            assert!((s - x.sin()).abs() < 1e-5 && (c - x.cos()).abs() < 1e-5, "{i}: {s} {c}");
        }
        assert_eq!(sin_cos(f32::NAN), (0.0, 1.0));
    }

    #[test]
    fn ln_and_exp_match_platform_closely() {
        for i in 1..4000 {
            let x = i as f32 * 0.001;
            assert!((ln(x) - x.ln()).abs() <= 1e-6 * x.ln().abs().max(1.0), "ln {x}");
            let y = (i as f32 - 2000.0) * 0.01;
            assert!((exp(y) - y.exp()).abs() <= 2e-6 * y.exp(), "exp {y}");
        }
        assert!((ln(1e30) - 1e30f32.ln()).abs() < 1e-4);
        assert!((ln(1e-30) - 1e-30f32.ln()).abs() < 1e-4);
    }
}
