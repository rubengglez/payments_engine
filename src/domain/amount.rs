use std::{fmt, str::FromStr};

use rust_decimal::Decimal;
use thiserror::Error;

const MAX_DECIMAL_PLACES: u32 = 4;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AmountError {
    #[error("invalid amount `{0}`")]
    Invalid(String),
    #[error("amount must be positive")]
    NotPositive,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Amount(Decimal);

impl Amount {
    pub const ZERO: Amount = Amount(Decimal::ZERO);

    pub fn is_positive(self) -> bool {
        self.0 > Decimal::ZERO
    }

    pub fn checked_add(self, other: Amount) -> Option<Amount> {
        self.exact(other, self.0.checked_add(other.0))
    }

    pub fn checked_sub(self, other: Amount) -> Option<Amount> {
        self.exact(other, self.0.checked_sub(other.0))
    }

    // rust_decimal rounds instead of failing when a result is too large to keep
    // every decimal place. An exact sum or difference always keeps the larger
    // scale of its inputs, so a smaller scale means the result was rounded.
    fn exact(self, other: Amount, result: Option<Decimal>) -> Option<Amount> {
        let scale = self.0.scale().max(other.0.scale());
        result.filter(|value| value.scale() >= scale).map(Amount)
    }
}

impl From<i64> for Amount {
    fn from(whole: i64) -> Amount {
        Amount(Decimal::from(whole))
    }
}

impl FromStr for Amount {
    type Err = AmountError;

    fn from_str(input: &str) -> Result<Amount, AmountError> {
        let plain = input
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+'));
        Decimal::from_str(input)
            .ok()
            .map(|value| value.normalize())
            .filter(|value| plain && value.scale() <= MAX_DECIMAL_PLACES)
            .map(Amount)
            .ok_or_else(|| AmountError::Invalid(input.to_string()))
    }
}

impl fmt::Display for Amount {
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

    fn amount(input: &str) -> Amount {
        input.parse().unwrap()
    }

    #[test]
    fn should_parse_whole_and_fractional_amounts() {
        assert_eq!(amount("1"), Amount::from(1));
        assert_eq!(amount("1.5").to_string(), "1.5");
        assert_eq!(amount("2.0200").to_string(), "2.02");
        assert_eq!(amount("0.0001").to_string(), "0.0001");
        assert_eq!(amount("-0.0001").to_string(), "-0.0001");
        assert_eq!(amount("1."), Amount::from(1));
        assert_eq!(amount(".5").to_string(), "0.5");
    }

    #[test]
    fn should_ignore_trailing_zeros_past_the_fourth_place() {
        assert_eq!(amount("1.00000"), Amount::from(1));
        assert_eq!(amount("2.50000").to_string(), "2.5");
        assert_eq!(amount("0.123400").to_string(), "0.1234");
    }

    #[test]
    fn should_reject_malformed_amounts() {
        for input in [
            "", "-", "+", "abc", "1e5", "1.2.3", "1.23456", "--1", "1,5", "1_0", "1E5", " 1",
        ] {
            assert!(
                matches!(input.parse::<Amount>(), Err(AmountError::Invalid(_))),
                "expected `{input}` to be rejected"
            );
        }
    }

    #[test]
    fn should_format_without_meaningless_trailing_zeros() {
        assert_eq!(Amount::ZERO.to_string(), "0.0");
        assert_eq!(amount("2").to_string(), "2.0");
        assert_eq!(amount("2.0000").to_string(), "2.0");
        assert_eq!(amount("2.02").to_string(), "2.02");
        assert_eq!(amount("1.2345").to_string(), "1.2345");
        assert_eq!(amount("-0.0001").to_string(), "-0.0001");
        assert_eq!(amount("-4").to_string(), "-4.0");
    }

    #[test]
    fn should_report_overflow_in_checked_operations() {
        let max = amount("79228162514264337593543950335");
        assert_eq!(max.checked_add(Amount::from(1)), None);
        assert_eq!(
            Amount::ZERO
                .checked_sub(max)
                .and_then(|m| m.checked_sub(Amount::from(1))),
            None
        );
    }

    #[test]
    fn should_report_overflow_when_a_result_would_be_rounded() {
        let max = amount("79228162514264337593543950335");
        let large = amount("7922816251426433759354395.0335");
        let tiny = amount("0.0001");

        assert_eq!(max.checked_add(tiny), None);
        assert_eq!(max.checked_sub(tiny), None);
        assert_eq!(large.checked_add(tiny), None);
    }

    #[test]
    fn should_keep_every_decimal_place_in_exact_results() {
        assert_eq!(amount("1.5").checked_add(amount("0.5")), Some(amount("2")));
        assert_eq!(
            amount("2.0001").checked_sub(amount("0.0001")),
            Some(amount("2"))
        );
        assert_eq!(
            amount("0.0001").checked_add(amount("0.0002")),
            Some(amount("0.0003"))
        );
    }
}
