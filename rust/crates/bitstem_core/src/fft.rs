//! In-place radix-2 FFT of `FFT_SIZE` (4096) points.
//!
//! Direct port of BitChord's `KaraokeFft.kt`. The inverse transform scales by `1 / N`.

use std::f32::consts::PI;
use std::sync::OnceLock;

pub const FFT_SIZE: usize = 4096;

struct TwiddleTables {
    cos: Vec<f32>,
    sin: Vec<f32>,
    reversed: Vec<usize>,
}

fn tables() -> &'static TwiddleTables {
    static TABLES: OnceLock<TwiddleTables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let half = FFT_SIZE / 2;
        let mut cos = Vec::with_capacity(half);
        let mut sin = Vec::with_capacity(half);
        for i in 0..half {
            let angle = 2.0 * std::f64::consts::PI * (i as f64) / (FFT_SIZE as f64);
            cos.push(angle.cos() as f32);
            sin.push(angle.sin() as f32);
        }

        let mut reversed = vec![0usize; FFT_SIZE];
        let mut j = 0usize;
        for (i, slot) in reversed.iter_mut().enumerate().skip(1) {
            let mut bit = FFT_SIZE >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j ^= bit;
            *slot = j;
        }

        TwiddleTables { cos, sin, reversed }
    })
}

/// Computes an in-place radix-2 FFT (or inverse FFT when `inverse == true`).
///
/// Both `re` and `im` must have length equal to [`FFT_SIZE`].
pub fn transform(re: &mut [f32], im: &mut [f32], inverse: bool) {
    debug_assert_eq!(re.len(), FFT_SIZE);
    debug_assert_eq!(im.len(), FFT_SIZE);

    let t = tables();
    for i in 0..FFT_SIZE {
        let j = t.reversed[i];
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let sign = if inverse { 1.0f32 } else { -1.0f32 };
    let mut length = 2usize;
    while length <= FFT_SIZE {
        let half = length / 2;
        let stride = FFT_SIZE / length;
        let mut start = 0usize;
        while start < FFT_SIZE {
            for k in 0..half {
                let wr = t.cos[k * stride];
                let wi = sign * t.sin[k * stride];
                let a = start + k;
                let b = a + half;
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
            start += length;
        }
        length <<= 1;
    }

    if inverse {
        let inv_n = 1.0f32 / (FFT_SIZE as f32);
        for i in 0..FFT_SIZE {
            re[i] *= inv_n;
            im[i] *= inv_n;
        }
    }
}

/// Periodic Hann window of length `FFT_SIZE` matching BitChord's `StemCut.kt`.
pub fn periodic_hann_window() -> Vec<f32> {
    (0..FFT_SIZE)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * (i as f32) / (FFT_SIZE as f32)).cos())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_ifft_roundtrip_is_accurate() {
        let original: Vec<f32> = (0..FFT_SIZE)
            .map(|i| {
                let x = i as f32 / FFT_SIZE as f32;
                (2.0 * PI * 7.0 * x).sin() * 0.6 + (2.0 * PI * 53.0 * x).cos() * 0.3
            })
            .collect();

        let mut re = original.clone();
        let mut im = vec![0.0f32; FFT_SIZE];

        transform(&mut re, &mut im, false);
        transform(&mut re, &mut im, true);

        let max_err = original
            .iter()
            .zip(re.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);

        assert!(max_err < 1e-5, "max roundtrip error too high: {max_err}");
    }
}
