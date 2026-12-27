use core::f32::consts as f;

#[derive(Clone, Copy)]
enum Base {
    E,
    Two,
}
impl Base {
    #[inline(always)]
    fn scale_to_log2(self, x: f32) -> f32 {
        match self {
            Base::E => x * f::LOG2_E,
            Base::Two => x,
        }
    }
}

// 1.5 * 2^23 = 0x4b40_0000: adding this rounds any |v| <= 2^22 to the nearest
// integer with its low 9 bits directly encoding `n` in two's complement
// (since the low 22 bits of MAGIC are zero).
const MAGIC: f32 = 12582912.0;
const C0: f32 = 0.33718944;
const C1: f32 = 0.6576363;
const C2: f32 = 1.0017247;

#[inline(always)]
fn exp_raw_impl(x: f32, base: Base) -> f32 {
    let y = base.scale_to_log2(x);
    let z = (y - 0.5) + MAGIC;
    let floor_f = z - MAGIC;
    let frac = y - floor_f;

    let f2 = frac * frac;
    let approx = (C2 + C1 * frac) + C0 * f2;
    f32::from_bits(approx.to_bits().wrapping_add(z.to_bits().wrapping_shl(23)))
}

#[inline(always)]
fn exp_impl(x: f32, base: Base) -> f32 {
    // Clamp in log2 space using NaN-propagating comparisons (single max/min):
    // - y <= -126.99999 -> n = -127 -> scale = 0.0 -> result = 0.0
    // - y >= 128.0      -> n = +128 -> scale = +inf -> result = +inf
    // - y is NaN        -> yc = NaN -> approx = NaN -> approx * scale = NaN
    const LOWER_LOG2: f32 = -126.99999;
    const UPPER_LOG2: f32 = 128.0;

    let y = base.scale_to_log2(x);
    let yc = if y < LOWER_LOG2 { LOWER_LOG2 } else { y };
    let yc = if yc > UPPER_LOG2 { UPPER_LOG2 } else { yc };

    let z = (yc - 0.5) + MAGIC;
    let floor_f = z - MAGIC;
    let frac = yc - floor_f;

    let f2 = frac * frac;
    let approx = (C2 + C1 * frac) + C0 * f2;
    let scale = f32::from_bits(z.to_bits().wrapping_add(127).wrapping_shl(23));
    approx * scale
}

/// Compute a fast approximation to 2<sup><code>x</code></sup> for
/// -151 &le; `x` &le; 151.
///
/// This will return unspecified nonsense if `x` does not satisfy
/// those requirements. Use `exp2` if correct handling is required (at
/// the expense of some speed).
///
/// The maximum relative error for inputs for which the result is
/// normal (`x` &ge; -128) is less than 0.011. For `x` < -128, the
/// relative error in the (subnormal) result can be as large as 1.
#[inline]
pub fn exp2_raw(x: f32) -> f32 {
    exp_raw_impl(x, Base::Two)
}

/// Compute a fast approximation to 2<sup><code>x</code></sup>.
///
/// The maximum relative error for inputs for which the result is
/// normal (`x` &ge; -128) is less than 0.011. For `x` < -128, the
/// relative error in the (subnormal) result can be as large as 1.
///
/// If `x` is NaN, `exp2` returns NaN.
///
/// See also `exp2_raw` which only works on -151 &le; `x` &le; 151,
/// but is % faster.
#[inline]
pub fn exp2(x: f32) -> f32 {
    exp_impl(x, Base::Two)
}

/// Compute a fast approximation to *e*<sup><code>x</code></sup> for
/// -104 &le; `x` &le; 104.
///
/// This will return unspecified nonsense if `x` does not satisfy
/// those requirements. Use `exp` if correct handling is required (at
/// the expense of some speed).
///
/// The maximum relative error for inputs for which the result is
/// normal (`x` &ge; -128 ln(2) &approx; -88.7) is less than
/// 0.011. For `x` < -128 ln(2), the relative error in the (subnormal)
/// result can be as large as 1.
#[inline]
pub fn exp_raw(x: f32) -> f32 {
    exp_raw_impl(x, Base::E)
}

/// Compute a fast approximation to *e*<sup><code>x</code></sup>.
///
/// The maximum relative error for inputs for which the result is
/// normal (`x` &ge; -128 ln 2 &approx; -88.7) is less than
/// 0.011. For `x` < -128 ln 2, the relative error in the (subnormal)
/// result can be as large as 1.
///
/// If `x` is NaN, `exp` returns NaN.
///
/// See also `exp_raw` which only works on -104 &le; `x` &le; 104,
/// but is % faster.
#[inline]
pub fn exp(x: f32) -> f32 {
    exp_impl(x, Base::E)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ieee754::Ieee754;
    use std::num;

    const PREC: u32 = 1 << 19;

    #[test]
    fn exp_rel_err_exhaustive() {
        let mut max = 0.0;
        for i in 0..PREC + 1 {
            for j in -5..6 {
                for &sign in &[-1.0, 1.0] {
                    let x = sign * (1.0 + i as f32 / PREC as f32) * 2f32.powi(j * 2);
                    let e = exp(x);
                    let t = x.exp();
                    let rel = e.rel_error(t).abs();

                    if t.classify() == num::FpCategory::Subnormal {
                        // subnormal should be approximately right
                        assert!(rel <= 1.0,
                                "{:.8}: e = {:.8e}, t = {:.8e}. {:.4}", x, e, t, rel);                  } else {
                        if rel > max { max = rel }
                        // e == t handles the infinity case
                        assert!(rel <= 0.002,
                                "{:.8}: e = {:.8e}, t = {:.8e}. {:.4}", x, e, t, rel);
                    }
                }
            }
        }
        println!("maximum {}", max);
    }

    #[test]
    fn exp2_rel_err_exhaustive() {
        let mut max = 0.0;
        for i in 0..PREC + 1 {
            for j in -5..6 {
                for &sign in &[-1.0, 1.0] {
                    let x = sign * (1.0 + i as f32 / PREC as f32) * 2f32.powi(j * 2);
                    let e = exp2(x);
                    let t = x.exp2();
                    let rel = e.rel_error(t).abs();
                    if t.classify() == num::FpCategory::Subnormal {
                        // subnormal should be approximately right
                        assert!(rel <= 1.0,
                                "{:.8}: e = {:.8e}, t = {:.8e}. {:.4}", x, e, t, rel);                  } else {
                        if rel > max { max = rel }
                        // e == t handles the infinity case
                        assert!(rel <= 0.002,
                                "{:.8}: e = {:.8e}, t = {:.8e}. {:.4}", x, e, t, rel);
                    }
                }
            }
        }
        println!("maximum {}", max);
    }

    #[test]
    fn exp_edge_cases() {
        assert!(exp(f32::NAN).is_nan());
        assert_eq!(exp(f32::NEG_INFINITY), 0.0);
        assert!((exp(0.0) - 1.0).abs() < 0.002);
        assert_eq!(exp(f32::INFINITY), f32::INFINITY);
    }

    #[test]
    fn exp2_edge_cases() {
        assert!(exp2(f32::NAN).is_nan());
        assert_eq!(exp2(f32::NEG_INFINITY), 0.0);
        assert!((exp2(0.0) - 1.0).abs() < 0.002);
        assert_eq!(exp2(f32::INFINITY), f32::INFINITY);
    }

    #[test]
    fn exp_clamp_boundaries_and_special_values() {
        // Custom-payload and negative NaNs must propagate as NaN.
        for &bits in &[
            0x7fc0_0000u32,
            0x7fc0_1234u32,
            0xffc0_5678u32,
            0x7f80_0001u32,
            0xffff_ffffu32,
        ] {
            let nan = f32::from_bits(bits);
            assert!(exp(nan).is_nan(), "exp failed NaN for {:#010x}", bits);
            assert!(exp2(nan).is_nan(), "exp2 failed NaN for {:#010x}", bits);
        }

        // Exact special values and extreme finite inputs.
        assert_eq!(exp(-0.0), exp(0.0));
        assert_eq!(exp2(-0.0), exp2(0.0));
        assert_eq!(exp(f32::MIN), 0.0);
        assert_eq!(exp2(f32::MIN), 0.0);
        assert_eq!(exp(f32::MAX), f32::INFINITY);
        assert_eq!(exp2(f32::MAX), f32::INFINITY);

        // Underflow, normal/subnormal transition, integer/half-integer ties,
        // and overflow boundaries for exp2.
        let exp2_boundaries = [
            -150.0f32,
            -128.0,
            -127.0,
            f32::from_bits((-127.0f32).to_bits() - 1),
            -126.5,
            f32::from_bits((-126.0f32).to_bits() + 1),
            -126.0,
            f32::from_bits((-126.0f32).to_bits() - 1),
            -2.0,
            -1.5,
            -1.0,
            -0.5,
            -1e-8,
            -1e-30,
            -f32::MIN_POSITIVE,
            f32::MIN_POSITIVE,
            1e-8,
            0.5,
            1.0 - 1e-7,
            1.0,
            1.0 + 1e-7,
            2.0,
            127.0,
            127.5,
            f32::from_bits(128.0f32.to_bits() - 1),
            128.0,
            f32::from_bits(128.0f32.to_bits() + 1),
            200.0,
        ];
        for &x in &exp2_boundaries {
            let e = exp2(x);
            let t = (x as f64).exp2() as f32;
            assert!(!e.is_nan() && e >= 0.0, "exp2({}) = {}", x, e);
            if t == f32::INFINITY {
                assert_eq!(e, f32::INFINITY, "exp2({}) should overflow", x);
            } else if t == 0.0 {
                assert_eq!(e, 0.0, "exp2({}) should underflow to 0", x);
            } else if t.classify() == num::FpCategory::Subnormal {
                let rel = ((e - t) / t).abs();
                assert!(rel <= 1.0, "exp2({}) subnormal rel={}", x, rel);
            } else {
                let rel = ((e - t) / t).abs();
                assert!(rel <= 0.002, "exp2({}) = {}, ref={}, rel={}", x, e, t, rel);
            }
        }

        // Underflow, normal/subnormal transition, and overflow boundaries for exp.
        let exp_boundaries = [
            -120.0f32, -89.0, -88.72284, -88.0297, -87.33655, -87.33654, -10.0, -1.0, -1e-8, 0.0,
            1e-8, 1.0, 10.0, 88.72283, 88.72284, 89.0, 200.0,
        ];
        for &x in &exp_boundaries {
            let e = exp(x);
            let t = (x as f64).exp() as f32;
            assert!(!e.is_nan() && e >= 0.0, "exp({}) = {}", x, e);
            if t == f32::INFINITY {
                assert_eq!(e, f32::INFINITY, "exp({}) should overflow", x);
            } else if t == 0.0 {
                assert_eq!(e, 0.0, "exp({}) should underflow to 0", x);
            } else if t.classify() == num::FpCategory::Subnormal {
                let rel = ((e - t) / t).abs();
                assert!(rel <= 1.0, "exp({}) subnormal rel={}", x, rel);
            } else {
                let rel = ((e - t) / t).abs();
                assert!(rel <= 0.002, "exp({}) = {}, ref={}, rel={}", x, e, t, rel);
            }
        }
    }

    #[test]
    fn exp_raw_and_full_broad_sweep_vs_f64() {
        // Broad sweep across [-140, 140] for exp2 / exp and valid raw domains.
        let steps = 200_000i32;
        for i in -steps..=steps {
            let x2 = (i as f32) * (140.0 / steps as f32);
            let e2 = exp2(x2);
            let t2 = (x2 as f64).exp2() as f32;
            if t2 == f32::INFINITY {
                assert_eq!(e2, f32::INFINITY);
            } else if t2 == 0.0 {
                assert_eq!(e2, 0.0);
            } else if t2.classify() == num::FpCategory::Subnormal {
                assert!(((e2 - t2) / t2).abs() <= 1.0);
            } else {
                assert!(((e2 - t2) / t2).abs() <= 0.002);
            }
            if (-126.0..127.99).contains(&x2) {
                let r2 = exp2_raw(x2);
                assert!(((r2 - t2) / t2).abs() <= 0.002);
            }

            let xe = (i as f32) * (100.0 / steps as f32);
            let ee = exp(xe);
            let te = (xe as f64).exp() as f32;
            if te == f32::INFINITY {
                assert_eq!(ee, f32::INFINITY);
            } else if te == 0.0 {
                assert_eq!(ee, 0.0);
            } else if te.classify() == num::FpCategory::Subnormal {
                assert!(((ee - te) / te).abs() <= 1.0);
            } else {
                assert!(((ee - te) / te).abs() <= 0.002);
            }
            if (-87.0..=88.5).contains(&xe) {
                let re = exp_raw(xe);
                assert!(((re - te) / te).abs() <= 0.002);
            }
        }
    }
}
