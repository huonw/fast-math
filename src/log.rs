/// Compute a fast approximation of the base-2 logarithm of `x`.
///
/// The maximum relative error across all positive f32s (including
/// denormals) is less than 0.022. The maximum absolute error is less
/// than 0.009.
///
/// If `x` is negative, or NaN, `log2` returns `NaN`.
///
/// See also `log2_raw` which only works on positive, finite,
/// non-denormal floats, but is 30-40% faster.
///
///
/// |               | Time (ns) |
/// |--------------:|----------------|
/// |    `x.log2()` | 14.3           |
/// |     `log2(x)` | 4.0            |
/// | `log2_raw(x)` | 2.7            |
#[inline]
pub fn log2(x: f32) -> f32 {
    let raw_bits = x.to_bits();
    let is_normal = raw_bits.wrapping_sub(0x0080_0000) < 0x7f00_0000;

    let (bits, exp_bias) = if is_normal {
        (raw_bits, 0i32)
    } else {
        // Normalize positive subnormals without FP multiplication (which could
        // overflow for large normal x): `((bits & 0x7fffff) | 1.0) - 1.0 == x * 2^126`.
        let sub_norm = f32::from_bits((raw_bits & 0x007f_ffff) | 0x3f80_0000) - 1.0;
        (sub_norm.to_bits(), -126)
    };

    let shifted = bits.wrapping_sub(0x3f40_0000);
    let add_exp = (((shifted as i32) >> 23) + exp_bias) as f32;
    let normalised = f32::from_bits((shifted & 0x007f_ffff).wrapping_add(0x3f40_0000)) - 1.0;

    const A: f32 = -0.6296735;
    const B: f32 = 1.466967;
    let n2 = normalised * normalised;
    let res = (add_exp + B * normalised) + A * n2;

    if is_normal {
        res
    } else {
        // Handle +inf -> +inf, NaN -> NaN, negative -> NaN, +/-0.0 -> -inf;
        // positive subnormals pass through `res`.
        let res = if x < f32::INFINITY { res } else { x };
        let neg_mask = ((raw_bits as i32) >> 31) as u32;
        let res = f32::from_bits(res.to_bits() | neg_mask);
        if x == 0.0 {
            f32::NEG_INFINITY
        } else {
            res
        }
    }
}

/// Compute a fast approximation of the base-2 logarithm of **positive,
/// finite, non-denormal** `x`.
///
/// This will return unspecified nonsense if `x` is doesn't not
/// satisfy those constraints. Use `log2` if correct handling is
/// required (at the expense of some speed).
///
/// The maximum relative error across all valid input is less than
/// 0.022. The maximum absolute error is less than 0.009.
///
/// |               | Time (ns) |
/// |--------------:|----------------|
/// |    `x.log2()` | 14.3           |
/// |     `log2(x)` | 4.0            |
/// | `log2_raw(x)` | 2.7            |
#[inline]
pub fn log2_raw(x: f32) -> f32 {
    let bits = x.to_bits();
    debug_assert!(bits.wrapping_sub(0x0080_0000) < 0x7f00_0000);

    let shifted = bits.wrapping_sub(0x3f40_0000);
    let add_exp = ((shifted as i32) >> 23) as f32;
    let normalised = f32::from_bits((shifted & 0x007f_ffff).wrapping_add(0x3f40_0000)) - 1.0;
    const A: f32 = -0.6296735;
    const B: f32 = 1.466967;
    let n2 = normalised * normalised;
    (add_exp + B * normalised) + A * n2
}

#[cfg(test)]
mod tests {
    use super::*;
    use quickcheck as qc;
    use std::f32 as f;
    use ieee754::Ieee754;

    #[test]
    fn log2_rel_err_qc() {
        fn prop(x: f32) -> qc::TestResult {
            if !(x > 0.0) { return qc::TestResult::discard() }

            let e = log2(x);
            let t = x.log2();

            qc::TestResult::from_bool(e.rel_error(t).abs() < 0.025)
        }
        qc::quickcheck(prop as fn(f32) -> qc::TestResult)
    }
    const PREC: u32 = 1 << 20;
    #[test]
    fn log2_rel_err_exhaustive() {
        let mut max = 0.0;
        for i in 0..PREC + 1 {
            for j in -5..6 {
                let x = (1.0 + i as f32 / PREC as f32) * 2f32.powi(j * 20);
                let e = log2(x);
                let t = x.log2();
                let rel = e.rel_error(t).abs();
                if rel > max { max = rel }
                assert!(rel < 0.025 && (e - t).abs() < 0.009,
                        "{:.8}: {:.8}, {:.8}. {:.4}", x, e, t, rel);
            }
        }
        println!("maximum {}", max);
    }

    #[test]
    fn edge_cases() {
        assert!(log2(f::NAN).is_nan());
        assert!(log2(-1.0).is_nan());
        assert!(log2(f::NEG_INFINITY).is_nan());
        assert_eq!(log2(f::INFINITY), f::INFINITY);
        assert_eq!(log2(0.0), f::NEG_INFINITY);
        assert_eq!(log2(f32::recompose_raw(false, 0, 1)), -149.0);
    }

    #[test]
    fn denormals() {
        fn prop(x: u8, y: u16) -> bool {
            let signif = ((x as u32) << 16) | (y as u32);
            let mut x = f32::recompose_raw(false, 1, signif);

            for _ in 0..23 {
                assert!(x > 0.0);
                let log = x.log2();
                let e = log2(x);
                let rel = e.rel_error(log).abs();
                if rel >= 0.025 || (e - log).abs() > 0.009 {
                    return false
                }

                x /= 2.0;
            }
            true
        }
        qc::quickcheck(prop as fn(u8, u16) -> bool)
    }

    #[test]
    fn log2_special_values_and_boundaries() {
        // Custom-payload and negative NaNs must propagate as NaN.
        for &bits in &[
            0x7fc0_0000u32,
            0x7fc0_1234u32,
            0xffc0_5678u32,
            0x7f80_0001u32,
            0xffff_ffffu32,
        ] {
            assert!(log2(f32::from_bits(bits)).is_nan());
        }

        // Negative values (including negative subnormals and -inf) return NaN.
        for &x in &[
            -f32::from_bits(1),
            -f32::from_bits(0x007f_ffff),
            -f32::from_bits(0x0080_0000),
            -1.0,
            -f32::from_bits(0x7f7f_ffff),
            f32::from_bits(0xff80_0000),
        ] {
            assert!(log2(x).is_nan(), "log2({}) should be NaN", x);
        }

        // Zero (+/-0.0) -> -inf, +inf -> +inf.
        assert_eq!(log2(0.0), f32::from_bits(0xff80_0000));
        assert_eq!(log2(-0.0), f32::from_bits(0xff80_0000));
        assert_eq!(log2(f32::from_bits(0x7f80_0000)), f32::from_bits(0x7f80_0000));

        // Exact powers of two across subnormal and normal exponents.
        assert_eq!(log2(f32::from_bits(1)), -149.0);
        for shift in 0..23u32 {
            let x = f32::from_bits(1u32 << shift);
            assert_eq!(log2(x), -149.0 + shift as f32);
        }
        for exp in 1..=254u32 {
            let x = f32::from_bits(exp << 23);
            let expected = exp as i32 - 127;
            assert_eq!(log2(x), expected as f32);
            assert_eq!(log2_raw(x), expected as f32);
        }

        // Subnormal/normal and mantissa-split (0x400000 = 1.5) boundaries.
        for &bits in &[
            0x007f_fffeu32,
            0x007f_ffffu32,
            0x0080_0000u32,
            0x0080_0001u32,
            0x3fbf_ffffu32,
            0x3fc0_0000u32,
            0x3fc0_0001u32,
            0x7f7f_fffeu32,
            0x7f7f_ffffu32,
        ] {
            let x = f32::from_bits(bits);
            let got = log2(x);
            let ref_v = (x as f64).log2() as f32;
            let abs = (got - ref_v).abs();
            let rel = if ref_v == 0.0 { abs } else { abs / ref_v.abs() };
            assert!(
                abs < 0.009 && rel < 0.022,
                "bits={:#010x}: got={}, ref={}, abs={}, rel={}",
                bits,
                got,
                ref_v,
                abs,
                rel
            );
            if bits >= 0x0080_0000 {
                assert_eq!(got.to_bits(), log2_raw(x).to_bits());
            }
        }
    }

    #[test]
    fn log2_broad_normal_and_subnormal_sweep_vs_f64() {
        // Sweep all 254 normal exponents with 256 mantissa samples each (including split point).
        for exp in 1..=254u32 {
            for k in 0..256u32 {
                let mant = (k << 15) | ((k & 7) << 2);
                let x = f32::from_bits((exp << 23) | mant);
                let got = log2(x);
                let raw = log2_raw(x);
                assert_eq!(got.to_bits(), raw.to_bits());
                let ref_v = (x as f64).log2() as f32;
                let abs = (got - ref_v).abs();
                let rel = if ref_v == 0.0 { abs } else { abs / ref_v.abs() };
                assert!(
                    abs < 0.009 && rel < 0.022,
                    "x={}: got={}, ref={}, abs={}, rel={}",
                    x,
                    got,
                    ref_v,
                    abs,
                    rel
                );
            }
        }

        // Sweep positive subnormals across all 23 leading-bit classes.
        for bit in 0..23u32 {
            let base = 1u32 << bit;
            let stride = (base >> 8).max(1);
            let mut m = 0u32;
            while m < base {
                let x = f32::from_bits(base | m);
                let got = log2(x);
                let ref_v = (x as f64).log2() as f32;
                let abs = (got - ref_v).abs();
                let rel = abs / ref_v.abs();
                assert!(
                    abs < 0.009 && rel < 0.022,
                    "subnormal {:#010x}: got={}, ref={}, abs={}, rel={}",
                    base | m,
                    got,
                    ref_v,
                    abs,
                    rel
                );
                m += stride;
            }
        }
    }
}
