//! # Fixed-Point Math & Precision-Safe Arithmetic
//!
//! This module provides precision-safe mathematical primitives designed for deterministic
//! smart contract execution on the Soroban VM. It handles fixed-point scaling, decimal
//! conversion, and intermediate multiplication without precision loss or silent overflow.
//!
//! ## Mathematical Envelope & Boundaries
//!
//! The protocol uses a standard fixed-point scale factor of [`FIXED_POINT`] = `10_000_000` ($10^7$).
//! When multiplying an `amount` by a `price` before dividing by a divisor `d`:
//!
//! - **Intermediate Product**: `a * b` is evaluated in 128-bit signed integer space (`i128`).
//! - **Maximum Safe Multiplicand**: For price $\approx 1.0\text{ USD}$ (`10_000_000`), the maximum safe single
//!   token amount before multiplication overflow is $\lfloor \text{i128::MAX} / 10^7 \rfloor \approx 1.7014 \times 10^{31}$
//!   stroops, exceeding total circulating supplies by over 13 orders of magnitude.
//! - **Overflow Protection**: All functions verify intermediate multiplications using `checked_mul`
//!   and ceiling offsets using `checked_add`, returning [`Error::Overflow`] on boundary violations.

use crate::Error;

/// Fixed-point denominator used throughout the protocol (matches `ORACLE_PRICE_DECIMALS`).
///
/// All price values returned by the oracle and internal fiat valuations are scaled by this factor.
/// For example, a price of `1.0 USD` is represented as `10_000_000` ($10^7$).
///
/// # Overflow Prevention & Safety Envelope
/// When multiplying an `amount` by a `price` before dividing by `FIXED_POINT`,
/// the intermediate product `amount * price` must fit within signed 128-bit bounds (`i128`).
///
/// - `i128::MAX` $= 2^{127} - 1 \approx 1.7014118 \times 10^{38}$
/// - Maximum safe `amount` at unit price: $\approx \text{i128::MAX} / \text{FIXED\_POINT} \approx 1.7014 \times 10^{31}$ stroops.
///
/// Callers should always use [`checked_mul_div_floor`] / [`checked_mul_div_ceil`] or their
/// corresponding wrappers rather than performing inline unchecked multiplication, ensuring
/// boundary safety is verified consistently.
pub const FIXED_POINT: i128 = 10_000_000;

/// Multiply `a` by `b`, then floor-divide by `d` with checked intermediate multiplication.
///
/// # Arithmetic
/// Computes the mathematical floor division:
/// $$\left\lfloor \frac{a \times b}{d} \right\rfloor$$
///
/// # Overflow Prevention
/// 1. **Intermediate Product**: Uses [`i128::checked_mul`] to catch multiplication overflow before division.
///    If `a * b` exceeds `i128::MAX` or is less than `i128::MIN`, the function returns [`Error::Overflow`]
///    instead of triggering an unhandled WASM panic.
/// 2. **Divisor Validation**: Divisor `d` must be positive. Non-positive divisors return [`Error::InvalidDivisor`].
///
/// # Rounding Semantics (True Mathematical Floor)
/// - **Positive Products**: Standard integer truncation (`product / d`) naturally truncates toward zero,
///   which is identical to the mathematical floor for non-negative results.
/// - **Negative Products**: For negative products with a non-zero remainder, standard integer truncation
///   rounds toward zero (upward). This function subtracts 1 when `product < 0 && product % d != 0` to
///   guarantee true mathematical floor semantics ($\lfloor -10.5 \rfloor = -11$).
///
/// # Arguments
/// * `a` – Multiplicand (e.g. token amount or base value in `i128`).
/// * `b` – Multiplier (e.g. fixed-point price or scaling factor in `i128`).
/// * `d` – Divisor (e.g. `FIXED_POINT` or decimal denominator; must be positive).
///
/// # Returns
/// * `Ok(i128)` – The floored result $\lfloor (a \times b) / d \rfloor$.
/// * `Err(Error::Overflow)` – If the intermediate multiplication `a * b` overflows `i128`.
/// * `Err(Error::InvalidDivisor)` – If `d` is not positive.
///
/// # Examples
///
/// The crate is `cdylib`-only, so these examples cannot run as doctests.
/// Equivalent unit tests live in the `tests` submodule below.
///
/// ```ignore
/// use crate::math::{checked_mul_div_floor, FIXED_POINT};
///
/// // 7 * 3 / 2 = 10.5 -> floor -> 10
/// assert_eq!(checked_mul_div_floor(7, 3, 2).unwrap(), 10);
///
/// // Negative: -7 * 3 / 2 = -10.5 -> floor -> -11
/// assert_eq!(checked_mul_div_floor(-7, 3, 2).unwrap(), -11);
///
/// // Exact division: 6 * 2 / 3 = 4
/// assert_eq!(checked_mul_div_floor(6, 2, 3).unwrap(), 4);
/// ```
pub fn checked_mul_div_floor(a: i128, b: i128, d: i128) -> Result<i128, Error> {
    if d <= 0 {
        return Err(Error::InvalidDivisor);
    }
    // Issue #966: use checked_mul to prevent silent overflow on large deposits
    let product = a.checked_mul(b).ok_or(Error::Overflow)?;
    let quotient = product.checked_div(d).ok_or(Error::Overflow)?;
    // Rust truncates toward zero; a negative non-integral quotient needs rounding down.
    if product < 0 && product % d != 0 {
        quotient.checked_sub(1).ok_or(Error::Overflow)
    } else {
        Ok(quotient)
    }
}

/// Multiply `a` by `b`, then floor-divide by `d`, panicking on overflow.
///
/// This is an ergonomic wrapper around [`checked_mul_div_floor`]. It should only be
/// used when inputs are strictly validated prior to invocation or where a contract
/// panic is intended.
///
/// # Panics
/// Panics if the intermediate product `a * b` overflows `i128` or `d` is not positive.
///
/// # Arguments
/// * `a` – Multiplicand.
/// * `b` – Multiplier.
/// * `d` – Divisor (must be positive).
#[inline]
pub fn mul_div_floor(a: i128, b: i128, d: i128) -> i128 {
    checked_mul_div_floor(a, b, d).expect("mul_div_floor overflow or invalid divisor")
}

/// Multiply `a` by `b`, then ceiling-divide by `d` with checked intermediate arithmetic.
///
/// # Arithmetic
/// Computes the mathematical ceiling division:
/// $$\left\lceil \frac{a \times b}{d} \right\rceil$$
///
/// # Overflow Prevention
/// 1. **Intermediate Product**: Uses [`i128::checked_mul`] to catch `a * b` overflow.
/// 2. **Divisor Validation**: Divisor `d` must be positive. Non-positive divisors return [`Error::InvalidDivisor`].
///
/// # Rounding Semantics (Mathematical Ceiling)
/// - **Positive Products**: A non-zero remainder increments the truncated quotient.
/// - **Negative Products**: Truncation toward zero already gives the mathematical ceiling.
///
/// # Arguments
/// * `a` – Multiplicand.
/// * `b` – Multiplier.
/// * `d` – Divisor (must be positive).
///
/// # Returns
/// * `Ok(i128)` – The ceiling result $\lceil (a \times b) / d \rceil$.
/// * `Err(Error::Overflow)` – If the intermediate multiplication `a * b` overflows `i128`.
/// * `Err(Error::InvalidDivisor)` – If `d` is not positive.
///
/// # Examples
///
/// The crate is `cdylib`-only, so these examples cannot run as doctests.
/// Equivalent unit tests live in the `tests` submodule below.
///
/// ```ignore
/// use crate::math::checked_mul_div_ceil;
///
/// // 7 * 3 / 2 = 10.5 -> ceil -> 11
/// assert_eq!(checked_mul_div_ceil(7, 3, 2).unwrap(), 11);
///
/// // Exact: 6 * 2 / 3 = 4 -> ceil -> 4
/// assert_eq!(checked_mul_div_ceil(6, 2, 3).unwrap(), 4);
/// ```
pub fn checked_mul_div_ceil(a: i128, b: i128, d: i128) -> Result<i128, Error> {
    if d <= 0 {
        return Err(Error::InvalidDivisor);
    }
    // Issue #966: use checked_mul to prevent silent overflow on large deposits
    let product = a.checked_mul(b).ok_or(Error::Overflow)?;
    let quotient = product.checked_div(d).ok_or(Error::Overflow)?;
    if product > 0 && product % d != 0 {
        quotient.checked_add(1).ok_or(Error::Overflow)
    } else {
        Ok(quotient)
    }
}

/// Multiply `a` by `b`, then ceiling-divide by `d`, panicking on overflow.
///
/// Ergonomic wrapper around [`checked_mul_div_ceil`].
///
/// # Panics
/// Panics if multiplication overflows `i128` or `d` is not positive.
///
/// # Arguments
/// * `a` – Multiplicand.
/// * `b` – Multiplier.
/// * `d` – Divisor (must be positive).
#[inline]
pub fn mul_div_ceil(a: i128, b: i128, d: i128) -> i128 {
    checked_mul_div_ceil(a, b, d).expect("mul_div_ceil overflow or invalid divisor")
}

/// Scale `amount` by the fraction `(numerator / denominator)`, rounding down.
///
/// This is a convenience wrapper around [`mul_div_floor`] that expresses the standard
/// "apply fractional fee/rate to an amount" pattern readably.
///
/// # Arithmetic
/// $$\left\lfloor \frac{\text{amount} \times \text{numerator}}{\text{denominator}} \right\rfloor$$
///
/// # Overflow Prevention
/// Delegates directly to [`mul_div_floor`], inheriting intermediate product checks.
///
/// # Arguments
/// * `amount` – The base amount to scale in `i128`.
/// * `numerator` – Numerator of the scaling fraction.
/// * `denominator` – Denominator of the scaling fraction (must not be zero).
///
/// # Examples
///
/// The crate is `cdylib`-only, so these examples cannot run as doctests.
/// Equivalent unit tests live in the `tests` submodule below.
///
/// ```ignore
/// use crate::math::scale_floor;
///
/// // Scale 1000 by 3/4 -> 750
/// assert_eq!(scale_floor(1000, 3, 4), 750);
///
/// // Scale 1001 by 3/4 -> 750.75 -> floor -> 750
/// assert_eq!(scale_floor(1001, 3, 4), 750);
/// ```
#[inline]
pub fn scale_floor(amount: i128, numerator: i128, denominator: i128) -> i128 {
    mul_div_floor(amount, numerator, denominator)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use soroban_sdk::{Env, I256};

    #[test]
    fn checked_mul_div_rejects_non_positive_divisors() {
        assert_eq!(checked_mul_div_floor(1, 1, 0), Err(Error::InvalidDivisor));
        assert_eq!(checked_mul_div_ceil(1, 1, 0), Err(Error::InvalidDivisor));
        assert_eq!(
            checked_mul_div_floor(i128::MIN, 1, -1),
            Err(Error::InvalidDivisor)
        );
        assert_eq!(
            checked_mul_div_ceil(i128::MIN, 1, -1),
            Err(Error::InvalidDivisor)
        );
    }

    #[test]
    fn checked_mul_div_handles_i128_max_without_offset_overflow() {
        assert_eq!(checked_mul_div_floor(i128::MAX, 1, 1), Ok(i128::MAX));
        assert_eq!(checked_mul_div_ceil(i128::MAX, 1, 2), Ok(1_i128 << 126));
        assert_eq!(checked_mul_div_floor(i128::MIN, 1, 1), Ok(i128::MIN));
        assert_eq!(checked_mul_div_ceil(i128::MIN, 1, 1), Ok(i128::MIN));
    }

    #[test]
    fn checked_mul_div_ceil_rounds_negative_toward_positive_infinity() {
        assert_eq!(checked_mul_div_ceil(-21, 1, 2), Ok(-10));
    }

    fn i256_reference(a: i128, b: i128, d: i128) -> (i128, i128) {
        let env = Env::default();
        let wide_product = I256::from_i128(&env, a).mul(&I256::from_i128(&env, b));
        let wide_divisor = I256::from_i128(&env, d);
        let quotient = wide_product.div(&wide_divisor);
        let has_remainder = wide_product.rem_euclid(&wide_divisor).to_i128() != Some(0);
        let negative_product = (a < 0) != (b < 0);

        let floor = if negative_product && has_remainder {
            quotient.sub(&I256::from_i32(&env, 1))
        } else {
            quotient.clone()
        };
        let ceil = if !negative_product && has_remainder {
            quotient.add(&I256::from_i32(&env, 1))
        } else {
            quotient
        };

        (floor.to_i128().unwrap(), ceil.to_i128().unwrap())
    }

    proptest! {
        #[test]
        fn checked_mul_div_matches_i256_reference(
            a in any::<i64>(),
            b in any::<i64>(),
            d in 1_i64..=i64::MAX,
        ) {
            let a = i128::from(a);
            let b = i128::from(b);
            let d = i128::from(d);
            let (floor, ceil) = i256_reference(a, b, d);
            prop_assert_eq!(checked_mul_div_floor(a, b, d), Ok(floor));
            prop_assert_eq!(checked_mul_div_ceil(a, b, d), Ok(ceil));
        }

        #[test]
        fn checked_mul_div_matches_i256_reference_at_i128_bounds(
            a in any::<i128>(),
            b in -1_i128..=1,
            d in 1_i128..=i128::MAX,
        ) {
            if a.checked_mul(b).is_none() {
                prop_assert_eq!(checked_mul_div_floor(a, b, d), Err(Error::Overflow));
                prop_assert_eq!(checked_mul_div_ceil(a, b, d), Err(Error::Overflow));
            } else {
                let (floor, ceil) = i256_reference(a, b, d);
                prop_assert_eq!(checked_mul_div_floor(a, b, d), Ok(floor));
                prop_assert_eq!(checked_mul_div_ceil(a, b, d), Ok(ceil));
            }
        }
    }

    // ── mul_div_floor ─────────────────────────────────────────────────────

    #[test]
    fn mul_div_floor_exact_division() {
        // 6 * 2 / 3 = 4 exactly — no rounding needed
        assert_eq!(mul_div_floor(6, 2, 3), 4);
    }

    #[test]
    fn mul_div_floor_rounds_down_positive() {
        // 7 * 3 / 2 = 10.5 → floor → 10
        assert_eq!(mul_div_floor(7, 3, 2), 10);
    }

    #[test]
    fn mul_div_floor_rounds_down_negative() {
        // -7 * 3 / 2 = -10.5 → floor → -11
        assert_eq!(mul_div_floor(-7, 3, 2), -11);
    }

    #[test]
    fn mul_div_floor_zero_numerator() {
        assert_eq!(mul_div_floor(0, 999, 7), 0);
    }

    #[test]
    fn mul_div_floor_identity() {
        // a * d / d == a for any non-zero d
        assert_eq!(mul_div_floor(42, 100, 100), 42);
    }

    // ── mul_div_ceil ──────────────────────────────────────────────────────

    #[test]
    fn mul_div_ceil_exact_division() {
        // 6 * 2 / 3 = 4 exactly — ceiling equals floor
        assert_eq!(mul_div_ceil(6, 2, 3), 4);
    }

    #[test]
    fn mul_div_ceil_rounds_up_positive() {
        // 7 * 3 / 2 = 10.5 → ceil → 11
        assert_eq!(mul_div_ceil(7, 3, 2), 11);
    }

    #[test]
    fn mul_div_ceil_negative_product() {
        // -7 * 3 / 2 = -10.5 → ceil → -10
        assert_eq!(mul_div_ceil(-7, 3, 2), -10);
    }

    #[test]
    fn mul_div_ceil_zero_numerator() {
        assert_eq!(mul_div_ceil(0, 999, 7), 0);
    }

    // ── scale_floor ───────────────────────────────────────────────────────

    #[test]
    fn scale_floor_three_quarters() {
        // 1000 * 3/4 = 750 exactly
        assert_eq!(scale_floor(1000, 3, 4), 750);
    }

    #[test]
    fn scale_floor_rounds_down() {
        // 1001 * 3/4 = 750.75 → floor → 750
        assert_eq!(scale_floor(1001, 3, 4), 750);
    }

    // ── Overflow boundary awareness ───────────────────────────────────────

    #[test]
    fn mul_div_floor_large_values_stay_in_range() {
        // Simulate a realistic protocol scenario:
        // amount = 1_000_000_000 (1 billion stroops)
        // price  = FIXED_POINT   (1.0 in fixed-point)
        // divisor = FIXED_POINT
        // Expected: 1_000_000_000
        let amount: i128 = 1_000_000_000;
        let price = FIXED_POINT;
        let result = mul_div_floor(amount, price, FIXED_POINT);
        assert_eq!(result, amount);
    }

    #[test]
    fn mul_div_floor_large_deposit_amount() {
        // Issue #966: verify large but safe deposit amounts work correctly
        let amount: i128 = 1_000_000_000_000_000; // 1 quadrillion stroops
        let price = FIXED_POINT;
        let result = mul_div_floor(amount, price, FIXED_POINT);
        assert_eq!(result, amount);
    }

    #[test]
    #[should_panic(expected = "overflow")]
    fn mul_div_floor_panics_on_overflow() {
        // Issue #966: ensure overflow is caught, not silently wrapped
        mul_div_floor(i128::MAX, 2, 1);
    }

    #[test]
    #[should_panic(expected = "overflow")]
    fn mul_div_ceil_panics_on_overflow() {
        // Issue #966: ensure overflow is caught in ceil variant too
        mul_div_ceil(i128::MAX, 2, 1);
    }
}
