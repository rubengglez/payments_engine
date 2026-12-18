use crate::domain::{client_id::ClientId, error::TransactionError, money::Money};

/// A client's single asset account.
///
/// Keyed by `ClientId`. Invariants: `held` is never negative, and `total = available + held`
/// always fits in `Money`. `available` may be negative (see ADR 0001).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    client_id: ClientId,
    available: Money,
    held: Money,
    locked: bool,
}

impl Account {
    pub fn new(client_id: ClientId) -> Self {
        Self {
            client_id,
            available: Money::ZERO,
            held: Money::ZERO,
            locked: false,
        }
    }

    pub fn client_id(&self) -> ClientId {
        self.client_id
    }

    pub fn available(&self) -> Money {
        self.available
    }

    pub fn held(&self) -> Money {
        self.held
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn total(&self) -> Result<Money, TransactionError> {
        self.available
            .checked_add(self.held)
            .ok_or(TransactionError::ArithmeticOverflow)
    }

    /// Adds funds to `available`. Rejected on a locked account.
    pub fn credit(&mut self, amount: Money) -> Result<(), TransactionError> {
        self.ensure_unlocked()?;
        let available = self
            .available
            .checked_add(amount)
            .ok_or(TransactionError::ArithmeticOverflow)?;
        // The total must also fit, so later reads of `total` cannot overflow.
        available
            .checked_add(self.held)
            .ok_or(TransactionError::ArithmeticOverflow)?;
        self.available = available;
        Ok(())
    }

    /// Removes funds from `available`. Rejected on a locked account or when funds are insufficient.
    pub fn debit(&mut self, amount: Money) -> Result<(), TransactionError> {
        self.ensure_unlocked()?;
        if self.available < amount {
            return Err(TransactionError::InsufficientFunds);
        }
        self.available = self
            .available
            .checked_sub(amount)
            .ok_or(TransactionError::ArithmeticOverflow)?;
        Ok(())
    }

    /// Moves `amount` from `available` to `held`. Available may go negative.
    pub fn hold(&mut self, amount: Money) -> Result<(), TransactionError> {
        let available = self
            .available
            .checked_sub(amount)
            .ok_or(TransactionError::ArithmeticOverflow)?;
        let held = self
            .held
            .checked_add(amount)
            .ok_or(TransactionError::ArithmeticOverflow)?;
        self.available = available;
        self.held = held;
        Ok(())
    }

    /// Moves `amount` from `held` back to `available`.
    pub fn release(&mut self, amount: Money) -> Result<(), TransactionError> {
        let held = self
            .held
            .checked_sub(amount)
            .ok_or(TransactionError::ArithmeticOverflow)?;
        let available = self
            .available
            .checked_add(amount)
            .ok_or(TransactionError::ArithmeticOverflow)?;
        self.held = held;
        self.available = available;
        Ok(())
    }

    /// Removes `amount` from `held` for good and locks the account.
    pub fn chargeback(&mut self, amount: Money) -> Result<(), TransactionError> {
        self.held = self
            .held
            .checked_sub(amount)
            .ok_or(TransactionError::ArithmeticOverflow)?;
        self.locked = true;
        Ok(())
    }

    fn ensure_unlocked(&self) -> Result<(), TransactionError> {
        if self.locked {
            Err(TransactionError::AccountLocked)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn money(whole: i64) -> Money {
        Money::from(whole)
    }

    fn account() -> Account {
        Account::new(ClientId(1))
    }

    #[test]
    fn dispute_hold_and_release_keep_total_unchanged() {
        let mut account = account();
        account.credit(money(10)).unwrap();

        account.hold(money(4)).unwrap();
        assert_eq!(account.available(), money(6));
        assert_eq!(account.held(), money(4));
        assert_eq!(account.total().unwrap(), money(10));

        account.release(money(4)).unwrap();
        assert_eq!(account.available(), money(10));
        assert_eq!(account.held(), Money::ZERO);
    }

    #[test]
    fn hold_can_drive_available_negative() {
        let mut account = account();
        account.credit(money(10)).unwrap();
        account.debit(money(10)).unwrap();

        account.hold(money(10)).unwrap();
        assert_eq!(account.available(), money(-10));
        assert_eq!(account.total().unwrap(), Money::ZERO);
    }

    #[test]
    fn debit_rejects_insufficient_funds_without_changes() {
        let mut account = account();
        account.credit(money(1)).unwrap();

        assert_eq!(
            account.debit(money(2)),
            Err(TransactionError::InsufficientFunds)
        );
        assert_eq!(account.available(), money(1));
    }

    #[test]
    fn chargeback_removes_held_funds_and_locks() {
        let mut account = account();
        account.credit(money(10)).unwrap();
        account.hold(money(10)).unwrap();

        account.chargeback(money(10)).unwrap();
        assert!(account.is_locked());
        assert_eq!(account.held(), Money::ZERO);
        assert_eq!(account.total().unwrap(), Money::ZERO);
    }

    #[test]
    fn locked_account_rejects_credit_and_debit() {
        let mut account = account();
        account.credit(money(10)).unwrap();
        account.hold(money(10)).unwrap();
        account.chargeback(money(10)).unwrap();

        assert_eq!(
            account.credit(money(1)),
            Err(TransactionError::AccountLocked)
        );
        assert_eq!(
            account.debit(money(1)),
            Err(TransactionError::AccountLocked)
        );
    }

    #[test]
    fn credit_rejects_overflowing_total_without_changes() {
        let max: Money = "79228162514264337593543950335".parse().unwrap();
        let mut account = account();
        account.credit(max).unwrap();

        assert_eq!(
            account.credit(money(1)),
            Err(TransactionError::ArithmeticOverflow)
        );
        assert_eq!(account.available(), max);
    }
}
