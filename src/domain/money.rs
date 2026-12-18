use std::{fmt, str::FromStr};

use rust_decimal::Decimal;

use crate::domain::error::TransactionError;

const MAX_DECIMAL_PLACES: u32 = 4;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Money(Decimal);

impl Money {
    pub const ZERO: Money = Money(Decimal::ZERO);

    pub fn is_positive(self) -> bool {
        self.0 > Decimal::ZERO
    }

    pub fn checked_add(self, other: Money) -> Option<Money> {
        self.0.checked_add(other.0).map(Money)
    }

    pub fn checked_sub(self, other: Money) -> Option<Money> {
        self.0.checked_sub(other.0).map(Money)
    }
}

impl From<i64> for Money {
    fn from(whole: i64) -> Money {
        Money(Decimal::from(whole))
    }
}

/// Parses a decimal such as `1`, `1.5` or `-0.0001` with at most 4 places after the point.
/// Trailing zeros don't count, so `1.00000` is accepted as `1`.
impl FromStr for Money {
    type Err = TransactionError;

    fn from_str(input: &str) -> Result<Money, TransactionError> {
        let plain = input
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+'));
        Decimal::from_str(input)
            .ok()
            .map(|value| value.normalize())
            .filter(|value| plain && value.scale() <= MAX_DECIMAL_PLACES)
            .map(Money)
            .ok_or_else(|| TransactionError::InvalidAmount(input.to_string()))
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = self.0.normalize();
        if value.scale() == 0 {
            write!(f, "{value}.0")
        } else {
            write!(f, "{value}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn money(input: &str) -> Money {
        input.parse().unwrap()
    }

    #[test]
    fn parses_whole_and_fractional_amounts() {
        assert_eq!(money("1"), Money::from(1));
        assert_eq!(money("1.5").to_string(), "1.5");
        assert_eq!(money("2.0200").to_string(), "2.02");
        assert_eq!(money("0.0001").to_string(), "0.0001");
        assert_eq!(money("-0.0001").to_string(), "-0.0001");
        assert_eq!(money("1."), Money::from(1));
        assert_eq!(money(".5").to_string(), "0.5");
    }

    #[test]
    fn ignores_trailing_zeros_past_the_fourth_place() {
        assert_eq!(money("1.00000"), Money::from(1));
        assert_eq!(money("2.50000").to_string(), "2.5");
        assert_eq!(money("0.123400").to_string(), "0.1234");
    }

    #[test]
    fn rejects_malformed_amounts() {
        for input in [
            "", "-", "+", "abc", "1e5", "1.2.3", "1.23456", "--1", "1,5", "1_0", "1E5", " 1",
        ] {
            assert!(
                matches!(
                    input.parse::<Money>(),
                    Err(TransactionError::InvalidAmount(_))
                ),
                "expected `{input}` to be rejected"
            );
        }
    }

    #[test]
    fn formats_without_meaningless_trailing_zeros() {
        assert_eq!(Money::ZERO.to_string(), "0.0");
        assert_eq!(money("2").to_string(), "2.0");
        assert_eq!(money("2.0000").to_string(), "2.0");
        assert_eq!(money("2.02").to_string(), "2.02");
        assert_eq!(money("1.2345").to_string(), "1.2345");
        assert_eq!(money("-0.0001").to_string(), "-0.0001");
        assert_eq!(money("-4").to_string(), "-4.0");
    }

    #[test]
    fn checked_ops_report_overflow() {
        let max = money("79228162514264337593543950335");
        assert_eq!(max.checked_add(Money::from(1)), None);
        assert_eq!(
            Money::ZERO
                .checked_sub(max)
                .and_then(|m| m.checked_sub(Money::from(1))),
            None
        );
    }
}
