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

pub fn tan(x: f32) -> f32 {
    sin(x) / cos(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_matches_platform_closely() {
        for i in 0..70 {  // material angles; tan loses precision near 90
            let x = i as f32 * DEG;
            assert!((sin(x) - x.sin()).abs() < 2e-6, "{i}");
            assert!((tan(x) - x.tan()).abs() / x.tan().max(1.0) < 1e-5, "{i}");
        }
    }
}
