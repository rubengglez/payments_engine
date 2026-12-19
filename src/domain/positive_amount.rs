use crate::domain::amount::{Amount, AmountError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositiveAmount(Amount);

impl PositiveAmount {
    pub fn new(amount: Amount) -> Result<Self, AmountError> {
        if amount.is_positive() {
            Ok(Self(amount))
        } else {
            Err(AmountError::NotPositive)
        }
    }
}

impl From<PositiveAmount> for Amount {
    fn from(amount: PositiveAmount) -> Self {
        amount.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_accept_strictly_positive_amounts() {
        let one_unit: Amount = "0.0001".parse().unwrap();
        let amount = PositiveAmount::new(one_unit).unwrap();
        assert_eq!(Amount::from(amount), one_unit);
    }

    #[test]
    fn should_reject_zero_and_negative_amounts() {
        assert_eq!(
            PositiveAmount::new(Amount::ZERO),
            Err(AmountError::NotPositive)
        );
        assert_eq!(
            PositiveAmount::new("-0.0001".parse().unwrap()),
            Err(AmountError::NotPositive)
        );
    }
}
