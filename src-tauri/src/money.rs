use crate::error::{AppError, Result};
use serde::Serialize;

pub const MAX_SAFE: i64 = 9_007_199_254_740_991;

pub fn integer(value: i128) -> Result<i64> {
    if value < -(MAX_SAFE as i128) || value > MAX_SAFE as i128 {
        return Err(AppError::invalid("errors.overflow"));
    }
    Ok(value as i64)
}

pub fn round_div(numerator: i128, denominator: i128) -> Result<i128> {
    if denominator <= 0 { return Err(AppError::invalid("errors.invalid")); }
    let absolute = numerator.checked_abs().ok_or_else(|| AppError::invalid("errors.overflow"))?;
    let rounded = absolute.checked_add(denominator / 2).ok_or_else(|| AppError::invalid("errors.overflow"))? / denominator;
    Ok(if numerator < 0 { -rounded } else { rounded })
}

pub fn nonnegative(value: i64) -> Result<i64> {
    integer(value as i128)?;
    if value < 0 { return Err(AppError::invalid("errors.invalid")); }
    Ok(value)
}

pub fn positive(value: i64) -> Result<i64> {
    nonnegative(value)?;
    if value == 0 { return Err(AppError::invalid("errors.invalid")); }
    Ok(value)
}

pub fn rate(value: i64) -> Result<i64> {
    if !(0..=10_000).contains(&value) { return Err(AppError::invalid("errors.invalid")); }
    Ok(value)
}

pub fn add(left: i64, right: i64) -> Result<i64> { integer(left as i128 + right as i128) }

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Totals { pub ht: i64, pub tax: i64, pub ttc: i64 }

/// Measures of one piece are kept in billionths of the unit.
pub const MEASURE_SCALE: i128 = 1_000_000_000;

/// What a line takes out of stock, in thousandths of the product's unit: pieces x measure for a measured line.
pub fn billed(qty: i64, measure: i64) -> Result<i64> {
    if measure == 0 { return Ok(qty); }
    let product = (qty as i128).checked_mul(measure as i128).ok_or_else(|| AppError::invalid("errors.overflow"))?;
    Ok(integer(round_div(product, MEASURE_SCALE)?)?.max(1))
}

pub fn line_totals(price: i64, qty: i64, tax: i64, discount: i64) -> Result<Totals> {
    measured_totals(price, qty, 0, tax, discount)
}

/// Like `line_totals`; a measured line counts whole pieces and is rounded only once, on the money.
pub fn measured_totals(price: i64, qty: i64, measure: i64, tax: i64, discount: i64) -> Result<Totals> {
    nonnegative(measure)?;
    nonnegative(price)?;
    positive(qty)?;
    rate(tax)?;
    rate(discount)?;
    let gross = if measure == 0 { round_div(price as i128 * qty as i128, 1000)? } else {
        if qty % 1000 != 0 { return Err(AppError::invalid("errors.invalidQuantity")); }
        let amount = (price as i128 * qty as i128).checked_mul(measure as i128).ok_or_else(|| AppError::invalid("errors.overflow"))?;
        round_div(amount, 1000 * MEASURE_SCALE)?
    };
    let ttc = integer(round_div(gross * (10_000 - discount) as i128, 10_000)?)?;
    from_ttc(ttc, tax)
}

pub fn from_ttc(ttc: i64, tax: i64) -> Result<Totals> {
    nonnegative(ttc)?;
    rate(tax)?;
    let ht = integer(round_div(ttc as i128 * 10_000, (10_000 + tax) as i128)?)?;
    Ok(Totals { ht, tax: ttc - ht, ttc })
}

pub fn allocate_discount(totals: &mut [Totals], taxes: &[i64], discount: i64) -> Result<Totals> {
    rate(discount)?;
    if totals.len() != taxes.len() { return Err(AppError::internal()); }
    let gross = totals.iter().try_fold(0, |sum, line| add(sum, line.ttc))?;
    let target = integer(round_div(gross as i128 * (10_000 - discount) as i128, 10_000)?)?;
    let mut cumulative = 0_i64;
    let mut allocated = 0_i64;
    let mut sum = Totals { ht: 0, tax: 0, ttc: 0 };
    for (line, tax) in totals.iter_mut().zip(taxes) {
        cumulative = add(cumulative, line.ttc)?;
        let next = if gross == 0 { 0 } else { integer(round_div(target as i128 * cumulative as i128, gross as i128)?)? };
        *line = from_ttc(next - allocated, *tax)?;
        allocated = next;
        sum.ht = add(sum.ht, line.ht)?;
        sum.tax = add(sum.tax, line.tax)?;
        sum.ttc = add(sum.ttc, line.ttc)?;
    }
    Ok(sum)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_typescript_half_away() {
        assert_eq!(round_div(-5, 2).unwrap(), -3);
        assert_eq!(round_div(5, 2).unwrap(), 3);
        assert_eq!(line_totals(11900, 250, 1900, 1000).unwrap(), Totals { ht: 2250, tax: 428, ttc: 2678 });
        assert!(line_totals(MAX_SAFE, MAX_SAFE, 0, 0).is_err());
    }
    #[test]
    fn allocation_preserves_exact_total() {
        let mut totals = [from_ttc(1, 1900).unwrap(); 3];
        let total = allocate_discount(&mut totals, &[1900; 3], 5000).unwrap();
        assert_eq!(total.ttc, 2);
        assert_eq!(totals.iter().map(|line| line.ttc).sum::<i64>(), 2);
    }

    #[test]
    fn gross_is_rounded_before_discount_and_tax() {
        assert_eq!(line_totals(1, 500, 0, 5000).unwrap(), Totals { ht: 1, tax: 0, ttc: 1 });
        assert_eq!(line_totals(119, 1000, 1900, 0).unwrap(), Totals { ht: 100, tax: 19, ttc: 119 });
        assert_eq!(line_totals(MAX_SAFE, 1000, 0, 0).unwrap().ttc, MAX_SAFE);
        assert_eq!(line_totals(MAX_SAFE, MAX_SAFE, 10000, 10000).unwrap(), Totals { ht: 0, tax: 0, ttc: 0 });
    }

    #[test]
    fn rounding_and_safe_integer_boundaries_are_checked() {
        for (numerator, denominator, expected) in [(1, 2, 1), (-1, 2, -1), (1, 3, 0), (-2, 3, -1), (0, 7, 0)] {
            assert_eq!(round_div(numerator, denominator).unwrap(), expected);
        }
        assert!(round_div(1, 0).is_err());
        assert!(round_div(i128::MIN, 1).is_err());
        assert!(add(MAX_SAFE, 1).is_err());
        assert!(add(-MAX_SAFE, -1).is_err());
        for (price, qty, tax, discount) in [(-1, 1000, 0, 0), (1, 0, 0, 0), (1, 1000, 10001, 0), (1, 1000, 0, -1)] {
            assert!(line_totals(price, qty, tax, discount).is_err());
        }
    }
}