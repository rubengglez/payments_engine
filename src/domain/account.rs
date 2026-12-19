use thiserror::Error;

use crate::domain::{amount::Amount, client_id::ClientId};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AccountError {
    #[error("account is locked")]
    Locked,
    #[error("insufficient available funds")]
    InsufficientFunds,
    #[error("arithmetic overflow")]
    Overflow,
}

/// Invariants: `held` is never negative, and `total = available + held` always fits in `Amount`.
/// `available` may be negative. Only `ClientLedger` changes an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    client_id: ClientId,
    available: Amount,
    held: Amount,
    locked: bool,
}

impl Account {
    pub fn new(client_id: ClientId) -> Self {
        Self {
            client_id,
            available: Amount::ZERO,
            held: Amount::ZERO,
            locked: false,
        }
    }

    pub fn client_id(&self) -> ClientId {
        self.client_id
    }

    pub fn available(&self) -> Amount {
        self.available
    }

    pub fn held(&self) -> Amount {
        self.held
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn total(&self) -> Result<Amount, AccountError> {
        add(self.available, self.held)
    }

    pub(super) fn credit(&mut self, amount: impl Into<Amount>) -> Result<(), AccountError> {
        let amount = amount.into();
        self.ensure_unlocked()?;
        let available = add(self.available, amount)?;
        add(available, self.held)?;
        self.available = available;
        Ok(())
    }

    pub(super) fn debit(&mut self, amount: impl Into<Amount>) -> Result<(), AccountError> {
        let amount = amount.into();
        self.ensure_unlocked()?;
        if self.available < amount {
            return Err(AccountError::InsufficientFunds);
        }
        self.available = sub(self.available, amount)?;
        Ok(())
    }

    pub(super) fn hold(&mut self, amount: impl Into<Amount>) -> Result<(), AccountError> {
        let amount = amount.into();
        let available = sub(self.available, amount)?;
        let held = add(self.held, amount)?;
        self.available = available;
        self.held = held;
        Ok(())
    }

    pub(super) fn release(&mut self, amount: impl Into<Amount>) -> Result<(), AccountError> {
        let amount = amount.into();
        let held = sub(self.held, amount)?;
        let available = add(self.available, amount)?;
        self.held = held;
        self.available = available;
        Ok(())
    }

    pub(super) fn chargeback(&mut self, amount: impl Into<Amount>) -> Result<(), AccountError> {
        let amount = amount.into();
        self.held = sub(self.held, amount)?;
        self.locked = true;
        Ok(())
    }

    fn ensure_unlocked(&self) -> Result<(), AccountError> {
        if self.locked {
            Err(AccountError::Locked)
        } else {
            Ok(())
        }
    }
}

fn add(left: Amount, right: Amount) -> Result<Amount, AccountError> {
    left.checked_add(right).ok_or(AccountError::Overflow)
}

fn sub(left: Amount, right: Amount) -> Result<Amount, AccountError> {
    left.checked_sub(right).ok_or(AccountError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amount(whole: i64) -> Amount {
        Amount::from(whole)
    }

    fn account() -> Account {
        Account::new(ClientId(1))
    }

    #[test]
    fn should_keep_total_unchanged_on_hold_and_release() {
        let mut account = account();
        account.credit(amount(10)).unwrap();

        account.hold(amount(4)).unwrap();
        assert_eq!(account.available(), amount(6));
        assert_eq!(account.held(), amount(4));
        assert_eq!(account.total().unwrap(), amount(10));

        account.release(amount(4)).unwrap();
        assert_eq!(account.available(), amount(10));
        assert_eq!(account.held(), Amount::ZERO);
    }

    #[test]
    fn should_allow_hold_to_drive_available_negative() {
        let mut account = account();
        account.credit(amount(10)).unwrap();
        account.debit(amount(10)).unwrap();

        account.hold(amount(10)).unwrap();
        assert_eq!(account.available(), amount(-10));
        assert_eq!(account.total().unwrap(), Amount::ZERO);
    }

    #[test]
    fn should_reject_a_debit_with_insufficient_funds_without_changes() {
        let mut account = account();
        account.credit(amount(1)).unwrap();

        assert_eq!(
            account.debit(amount(2)),
            Err(AccountError::InsufficientFunds)
        );
        assert_eq!(account.available(), amount(1));
    }

    #[test]
    fn should_remove_held_funds_and_lock_on_chargeback() {
        let mut account = account();
        account.credit(amount(10)).unwrap();
        account.hold(amount(10)).unwrap();

        account.chargeback(amount(10)).unwrap();
        assert!(account.is_locked());
        assert_eq!(account.held(), Amount::ZERO);
        assert_eq!(account.total().unwrap(), Amount::ZERO);
    }

    #[test]
    fn should_reject_credit_and_debit_on_a_locked_account() {
        let mut account = account();
        account.credit(amount(10)).unwrap();
        account.hold(amount(10)).unwrap();
        account.chargeback(amount(10)).unwrap();

        assert_eq!(account.credit(amount(1)), Err(AccountError::Locked));
        assert_eq!(account.debit(amount(1)), Err(AccountError::Locked));
    }

    #[test]
    fn should_reject_a_credit_that_overflows_the_total_without_changes() {
        let max: Amount = "79228162514264337593543950335".parse().unwrap();
        let mut account = account();
        account.credit(max).unwrap();

        assert_eq!(account.credit(amount(1)), Err(AccountError::Overflow));
        assert_eq!(account.available(), max);
    }

    #[test]
    fn should_reject_a_credit_that_would_be_rounded_without_changes() {
        let max: Amount = "79228162514264337593543950335".parse().unwrap();
        let tiny: Amount = "0.0001".parse().unwrap();
        let mut account = account();
        account.credit(max).unwrap();

        assert_eq!(account.credit(tiny), Err(AccountError::Overflow));
        assert_eq!(account.available(), max);
    }
}
