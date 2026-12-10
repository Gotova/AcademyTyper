//! Album covers in black and white: scaled to the picture size, stronger contrast, then error
//! diffusion (decided with the user; see SOVEREIGN_GATE.md).

use alloc::vec;
use alloc::vec::Vec;

use crate::frame::{Bitmap, Canvas};

/// Scales a grey picture (one byte per pixel, 0 = black) to an `n` x `n` square, cropping the
/// middle if it isn't square. Each output pixel is the average of the source pixels it covers.
pub fn square_gray(src: &[u8], w: usize, h: usize, n: usize) -> Vec<u8> {
    let side = w.min(h);
    let (ox, oy) = ((w - side) / 2, (h - side) / 2);
    let mut out = vec![0u8; n * n];
    for y in 0..n {
        let (y0, y1) = (oy + y * side / n, (oy + (y + 1) * side / n).max(oy + y * side / n + 1));
        for x in 0..n {
            let (x0, x1) = (ox + x * side / n, (ox + (x + 1) * side / n).max(ox + x * side / n + 1));
            let (mut sum, mut count) = (0u32, 0u32);
            for sy in y0..y1.min(h) {
                for sx in x0..x1.min(w) {
                    sum += src[sy * w + sx] as u32;
                    count += 1;
                }
            }
            out[y * n + x] = (sum / count.max(1)) as u8;
        }
    }
    out
}

/// A grey square picture (from `square_gray`) as black and white: the darkest 3 % become black,
/// the brightest 3 % white, a gentle S-curve in between, then Floyd-Steinberg error diffusion.
pub fn dither(gray: &[u8], n: usize) -> Bitmap {
    let mut sorted = gray.to_vec();
    sorted.sort_unstable();
    let lo = sorted[sorted.len() * 3 / 100] as f32 / 255.0;
    let hi = sorted[(sorted.len() * 97 / 100).min(sorted.len() - 1)] as f32 / 255.0;
    let mut v: Vec<f32> = gray
        .iter()
        .map(|&g| {
            let t = ((g as f32 / 255.0 - lo) / (hi - lo).max(0.01)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        })
        .collect();
    let mut b = Bitmap::new(n as i32, n as i32);
    for y in 0..n {
        for x in 0..n {
            let i = y * n + x;
            let old = v[i];
            let white = old >= 0.5;
            b.set(x as i32, y as i32, !white);
            let err = old - if white { 1.0 } else { 0.0 };
            if x + 1 < n {
                v[i + 1] += err * 7.0 / 16.0;
            }
            if y + 1 < n {
                if x > 0 {
                    v[i + n - 1] += err * 3.0 / 16.0;
                }
                v[i + n] += err * 5.0 / 16.0;
                if x + 1 < n {
                    v[i + n + 1] += err / 16.0;
                }
            }
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grey_ramp_dithers_to_half_ink() {
        let n = 40;
        let src: Vec<u8> = (0..n * n).map(|i| ((i % n) * 255 / (n - 1)) as u8).collect();
        let b = dither(&square_gray(&src, n, n, n), n);
        let ink = b.px.iter().filter(|&&p| p).count();
        assert!((ink as i32 - (n * n / 2) as i32).abs() < (n * n / 10) as i32, "{ink} of {}", n * n);
        // Left edge black, right edge white.
        assert!(b.get(0, 20) && !b.get(n as i32 - 1, 20));
    }

    #[test]
    fn crops_to_a_square() {
        // 4 x 2: left half black, right half white -> the middle 2 x 2 is split.
        let src = [0, 0, 255, 255, 0, 0, 255, 255];
        assert_eq!(square_gray(&src, 4, 2, 2), vec![0, 255, 0, 255]);
    }
}
