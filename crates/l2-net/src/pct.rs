//! `PctOf`, here because `l2-sim` and `l2-kingdom` both use it and share only this crate (#147).

/// `PctOf(a, b) = a * 100 / b`, and **0 when `b` is 0** — `0x00404DC1`.
/// The product is 32-bit: `shl eax,2` (`0x00404DCA`) and two `lea eax,[eax+eax*4]`, then
/// `cdq; idiv` (`0x00404DE3`), so it wraps past `a` = 21,474,836 `[V]`.
#[inline]
pub fn pct_of(a: i32, b: i32) -> i32 {
    if b == 0 {
        0
    } else {
        a.wrapping_mul(100).wrapping_div(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `PctOf` `0x00404DCA`-`0x00404DE4`. Ablation: `wrapping_mul(100)` widened to `i64`.
    #[test]
    fn pct_of_wraps_at_32_bits_as_the_original_does() {
        assert_eq!(pct_of(21_474_836, 100), 21_474_836);
        assert_eq!(pct_of(21_474_837, 100), -21_474_835);
        assert_eq!(pct_of(5, 0), 0);
    }
}
