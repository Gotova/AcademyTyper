//! Sine and cosine exactly as the app's JavaScript engine computes them (V8's Math.sin and
//! Math.cos are fdlibm 5.3; this is the same code), so pictures that depend on them, like the sky
//! in the room's window, match the app's to the pixel even where a value rounds on a half: at
//! 08:00 Math.cos(-PI / 3) is 0.5000000000000001 and the sun sits a row higher than with 0.5.
//!
//! Only for angles up to 2^19 * PI / 2 (no huge-argument reduction).

const INVPIO2: f64 = core::f64::consts::FRAC_2_PI;
const PIO2_1: f64 = 1.570_796_326_734_125_6; // first 33 bits of pi/2
const PIO2_1T: f64 = 6.077_100_506_506_192e-11; // pi/2 - PIO2_1
const PIO2_2: f64 = 6.077_100_506_303_966e-11; // second 33 bits of pi/2
const PIO2_2T: f64 = 2.022_266_248_795_950_6e-21; // pi/2 - (PIO2_1 + PIO2_2)
const PIO2_3: f64 = 2.022_266_248_711_166_5e-21; // third 33 bits of pi/2
const PIO2_3T: f64 = 8.478_427_660_368_9e-32; // pi/2 - (PIO2_1 + PIO2_2 + PIO2_3)

/// High words of n * pi/2 for n = 1..=4 (fdlibm's table; the sky never needs more).
const NPIO2_HW: [i32; 4] = [0x3FF9_21FB, 0x4009_21FB, 0x4012_D97C, 0x4019_21FB];

fn high(x: f64) -> i32 {
    (x.to_bits() >> 32) as i32
}

pub fn sin(x: f64) -> f64 {
    let ix = high(x) & 0x7FFF_FFFF;
    if ix <= 0x3FE9_21FB {
        return kernel_sin(x, 0.0, false);
    }
    if ix >= 0x7FF0_0000 {
        return f64::NAN;
    }
    let (n, y0, y1) = rem_pio2(x);
    match n & 3 {
        0 => kernel_sin(y0, y1, true),
        1 => kernel_cos(y0, y1),
        2 => -kernel_sin(y0, y1, true),
        _ => -kernel_cos(y0, y1),
    }
}

pub fn cos(x: f64) -> f64 {
    let ix = high(x) & 0x7FFF_FFFF;
    if ix <= 0x3FE9_21FB {
        return kernel_cos(x, 0.0);
    }
    if ix >= 0x7FF0_0000 {
        return f64::NAN;
    }
    let (n, y0, y1) = rem_pio2(x);
    match n & 3 {
        0 => kernel_cos(y0, y1),
        1 => -kernel_sin(y0, y1, true),
        2 => -kernel_cos(y0, y1),
        _ => kernel_sin(y0, y1, true),
    }
}

/// `x` minus the nearest multiple n of pi/2, as a head and a tail: (n, y0, y1).
fn rem_pio2(x: f64) -> (i32, f64, f64) {
    let hx = high(x);
    let ix = hx & 0x7FFF_FFFF;
    if ix <= 0x4002_D97C {
        // |x| < 3pi/4: n = +-1.
        if hx > 0 {
            let mut z = x - PIO2_1;
            if ix != 0x3FF9_21FB {
                let y0 = z - PIO2_1T;
                return (1, y0, (z - y0) - PIO2_1T);
            }
            // Near pi/2: 33 + 33 + 53 bits of pi.
            z -= PIO2_2;
            let y0 = z - PIO2_2T;
            return (1, y0, (z - y0) - PIO2_2T);
        }
        let mut z = x + PIO2_1;
        if ix != 0x3FF9_21FB {
            let y0 = z + PIO2_1T;
            return (-1, y0, (z - y0) + PIO2_1T);
        }
        z += PIO2_2;
        let y0 = z + PIO2_2T;
        return (-1, y0, (z - y0) + PIO2_2T);
    }
    // Medium size.
    let t = x.abs();
    let n = (t * INVPIO2 + 0.5) as i32;
    let f = n as f64;
    let mut r = t - f * PIO2_1;
    let mut w = f * PIO2_1T; // first round, good to 85 bits
    let mut y0 = r - w;
    let quick = (1..=NPIO2_HW.len() as i32).contains(&n) && ix != NPIO2_HW[n as usize - 1];
    if !quick {
        let j = ix >> 20;
        let i = j - ((high(y0) >> 20) & 0x7FF);
        if i > 16 {
            // Second round, good to 118 bits.
            let t = r;
            w = f * PIO2_2;
            r = t - w;
            w = f * PIO2_2T - ((t - r) - w);
            y0 = r - w;
            let i = j - ((high(y0) >> 20) & 0x7FF);
            if i > 49 {
                // Third round, 151 bits.
                let t = r;
                w = f * PIO2_3;
                r = t - w;
                w = f * PIO2_3T - ((t - r) - w);
                y0 = r - w;
            }
        }
    }
    let y1 = (r - y0) - w;
    if hx < 0 { (-n, -y0, -y1) } else { (n, y0, y1) }
}

/// Sine on -pi/4..pi/4; `y` is the tail of `x`, used when `tail`.
fn kernel_sin(x: f64, y: f64, tail: bool) -> f64 {
    const S1: f64 = -1.666_666_666_666_663_2e-1;
    const S2: f64 = 8.333_333_333_322_49e-3;
    const S3: f64 = -1.984_126_982_985_795e-4;
    const S4: f64 = 2.755_731_370_707_006_8e-6;
    const S5: f64 = -2.505_076_025_340_686_3e-8;
    const S6: f64 = 1.589_690_995_211_55e-10;
    let ix = high(x) & 0x7FFF_FFFF;
    if ix < 0x3E40_0000 && x as i32 == 0 {
        return x; // |x| < 2^-27
    }
    let z = x * x;
    let v = z * x;
    let r = S2 + z * (S3 + z * (S4 + z * (S5 + z * S6)));
    if tail { x - ((z * (0.5 * y - v * r) - y) - v * S1) } else { x + v * (S1 + z * r) }
}

/// Cosine on -pi/4..pi/4; `y` is the tail of `x`.
fn kernel_cos(x: f64, y: f64) -> f64 {
    const C1: f64 = 4.166_666_666_666_66e-2;
    const C2: f64 = -1.388_888_888_887_411e-3;
    const C3: f64 = 2.480_158_728_947_673e-5;
    const C4: f64 = -2.755_731_435_139_066_3e-7;
    const C5: f64 = 2.087_572_321_298_175e-9;
    const C6: f64 = -1.135_964_755_778_819_5e-11;
    let ix = high(x) & 0x7FFF_FFFF;
    if ix < 0x3E40_0000 && x as i32 == 0 {
        return 1.0; // |x| < 2^-27
    }
    let z = x * x;
    let r = z * (C1 + z * (C2 + z * (C3 + z * (C4 + z * (C5 + z * C6)))));
    if ix < 0x3FD3_3333 {
        // |x| < 0.3
        return 1.0 - (0.5 * z - (z * r - x * y));
    }
    let qx = if ix > 0x3FE9_0000 { 0.28125 } else { f64::from_bits(((ix - 0x0020_0000) as u64) << 32) };
    let hz = 0.5 * z - qx;
    let a = 1.0 - qx;
    a - (hz - (z * r - x * y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f64::consts::PI;

    #[test]
    fn matches_javascript() {
        // Values from V8 (Node): Math.sin(x), Math.cos(x).
        let cases = [
            (0.0, 0.0, 1.0),
            (-PI / 3.0, -0.866_025_403_784_438_6, 0.500_000_000_000_000_1),
            (PI / 3.0, 0.866_025_403_784_438_6, 0.500_000_000_000_000_1),
            (-PI / 2.0, -1.0, 6.123_233_995_736_766e-17),
            (PI / 2.0, 1.0, 6.123_233_995_736_766e-17),
            (-PI, -1.224_646_799_147_353_2e-16, -1.0),
            (100.0, -0.506_365_641_109_758_8, 0.862_318_872_287_683_9),
        ];
        for (x, s, c) in cases {
            assert_eq!((sin(x), cos(x)), (s, c), "at {x}");
        }
    }
}
