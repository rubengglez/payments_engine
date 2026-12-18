use crate::domain::{error::TransactionError, money::Money};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositiveAmount(Money);

impl PositiveAmount {
    pub fn new(money: Money) -> Result<Self, TransactionError> {
        if money.is_positive() {
            Ok(Self(money))
        } else {
            Err(TransactionError::NonPositiveAmount)
        }
    }

    pub fn value(self) -> Money {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_strictly_positive_amounts() {
        let one_unit: Money = "0.0001".parse().unwrap();
        let amount = PositiveAmount::new(one_unit).unwrap();
        assert_eq!(amount.value(), one_unit);
    }

    #[test]
    fn rejects_zero_and_negative_amounts() {
        assert_eq!(
            PositiveAmount::new(Money::ZERO),
            Err(TransactionError::NonPositiveAmount)
        );
        assert_eq!(
            PositiveAmount::new("-0.0001".parse().unwrap()),
            Err(TransactionError::NonPositiveAmount)
        );
    }
}
