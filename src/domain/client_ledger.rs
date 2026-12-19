use std::collections::HashMap;

use thiserror::Error;

use crate::domain::{
    account::{Account, AccountError},
    amount::Amount,
    client_id::ClientId,
    command::Command,
    positive_amount::PositiveAmount,
    tx_id::TxId,
};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ClientLedgerError {
    #[error(transparent)]
    Account(#[from] AccountError),
    #[error("command for client {command} applied to the ledger of client {ledger}")]
    WrongClient { ledger: ClientId, command: ClientId },
    #[error("transaction {0} already exists")]
    DuplicateTransaction(TxId),
    #[error("transaction {0} does not exist")]
    UnknownTransaction(TxId),
    #[error("transaction {0} is a withdrawal and cannot be disputed")]
    NotDisputable(TxId),
    #[error("transaction {0} is already under dispute")]
    AlreadyDisputed(TxId),
    #[error("transaction {0} is not under dispute")]
    NotDisputed(TxId),
    #[error("transaction {0} was already charged back")]
    AlreadyChargedBack(TxId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepositState {
    Normal,
    Disputed,
    ChargedBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionEntry {
    Deposit { amount: Amount, state: DepositState },
    Withdrawal { amount: Amount },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientLedger {
    account: Account,
    transactions: HashMap<TxId, TransactionEntry>,
}

impl ClientLedger {
    pub fn new(client_id: ClientId) -> Self {
        Self {
            account: Account::new(client_id),
            transactions: HashMap::new(),
        }
    }

    // Used to populate a ledger from storage.
    pub fn populate(
        account: Account,
        transactions: impl IntoIterator<Item = (TxId, TransactionEntry)>,
    ) -> Self {
        Self {
            account,
            transactions: transactions.into_iter().collect(),
        }
    }

    pub fn client_id(&self) -> ClientId {
        self.account.client_id()
    }

    pub fn account(&self) -> &Account {
        &self.account
    }

    pub fn transactions(&self) -> impl Iterator<Item = (TxId, TransactionEntry)> + '_ {
        self.transactions.iter().map(|(id, entry)| (*id, *entry))
    }

    pub fn apply(&mut self, command: Command) -> Result<(), ClientLedgerError> {
        self.ensure_same_client(command.client())?;
        match command {
            Command::Deposit { tx, amount, .. } => self.deposit(tx, amount),
            Command::Withdrawal { tx, amount, .. } => self.withdraw(tx, amount),
            Command::Dispute { tx, .. } => self.dispute(tx),
            Command::Resolve { tx, .. } => self.resolve(tx),
            Command::Chargeback { tx, .. } => self.chargeback(tx),
        }
    }

    fn deposit(&mut self, id: TxId, amount: PositiveAmount) -> Result<(), ClientLedgerError> {
        self.ensure_new(id)?;
        let amount = Amount::from(amount);
        self.account.credit(amount)?;
        self.transactions.insert(
            id,
            TransactionEntry::Deposit {
                amount,
                state: DepositState::Normal,
            },
        );
        Ok(())
    }

    fn withdraw(&mut self, id: TxId, amount: PositiveAmount) -> Result<(), ClientLedgerError> {
        self.ensure_new(id)?;
        let amount = Amount::from(amount);
        self.account.debit(amount)?;
        self.transactions
            .insert(id, TransactionEntry::Withdrawal { amount });
        Ok(())
    }

    fn dispute(&mut self, id: TxId) -> Result<(), ClientLedgerError> {
        let amount = match self.transactions.get(&id) {
            None => return Err(ClientLedgerError::UnknownTransaction(id)),
            Some(TransactionEntry::Withdrawal { .. }) => {
                return Err(ClientLedgerError::NotDisputable(id));
            }
            Some(TransactionEntry::Deposit {
                state: DepositState::Disputed,
                ..
            }) => return Err(ClientLedgerError::AlreadyDisputed(id)),
            Some(TransactionEntry::Deposit {
                state: DepositState::ChargedBack,
                ..
            }) => return Err(ClientLedgerError::AlreadyChargedBack(id)),
            Some(TransactionEntry::Deposit {
                amount,
                state: DepositState::Normal,
            }) => *amount,
        };
        self.account.hold(amount)?;
        self.set_state(id, DepositState::Disputed);
        Ok(())
    }

    fn resolve(&mut self, id: TxId) -> Result<(), ClientLedgerError> {
        let amount = self.disputed_amount(id)?;
        self.account.release(amount)?;
        self.set_state(id, DepositState::Normal);
        Ok(())
    }

    fn chargeback(&mut self, id: TxId) -> Result<(), ClientLedgerError> {
        let amount = self.disputed_amount(id)?;
        self.account.chargeback(amount)?;
        self.set_state(id, DepositState::ChargedBack);
        Ok(())
    }

    fn ensure_same_client(&self, client_id: ClientId) -> Result<(), ClientLedgerError> {
        if client_id == self.client_id() {
            Ok(())
        } else {
            Err(ClientLedgerError::WrongClient {
                ledger: self.client_id(),
                command: client_id,
            })
        }
    }

    fn ensure_new(&self, id: TxId) -> Result<(), ClientLedgerError> {
        if self.transactions.contains_key(&id) {
            Err(ClientLedgerError::DuplicateTransaction(id))
        } else {
            Ok(())
        }
    }

    fn disputed_amount(&self, id: TxId) -> Result<Amount, ClientLedgerError> {
        match self.transactions.get(&id) {
            None => Err(ClientLedgerError::UnknownTransaction(id)),
            Some(TransactionEntry::Deposit {
                amount,
                state: DepositState::Disputed,
            }) => Ok(*amount),
            Some(_) => Err(ClientLedgerError::NotDisputed(id)),
        }
    }

    fn set_state(&mut self, id: TxId, new_state: DepositState) {
        if let Some(TransactionEntry::Deposit { state, .. }) = self.transactions.get_mut(&id) {
            *state = new_state;
        }
    }

    #[cfg(test)]
    pub fn entry(&self, id: TxId) -> Option<TransactionEntry> {
        self.transactions.get(&id).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENT: ClientId = ClientId(1);

    fn amount(whole: i64) -> Amount {
        Amount::from(whole)
    }

    fn positive(whole: i64) -> PositiveAmount {
        PositiveAmount::new(amount(whole)).unwrap()
    }

    fn ledger() -> ClientLedger {
        ClientLedger::new(CLIENT)
    }

    fn ledger_with_deposit(whole: i64) -> ClientLedger {
        let mut ledger = ledger();
        ledger.deposit(TxId(1), positive(whole)).unwrap();
        ledger
    }

    #[test]
    fn should_reject_a_command_for_another_client() {
        let mut ledger = ledger();
        let deposit = Command::Deposit {
            client: ClientId(2),
            tx: TxId(1),
            amount: positive(10),
        };

        assert_eq!(
            ledger.apply(deposit),
            Err(ClientLedgerError::WrongClient {
                ledger: CLIENT,
                command: ClientId(2),
            })
        );
        assert_eq!(ledger, ClientLedger::new(CLIENT));
    }

    #[test]
    fn should_route_each_command_to_its_rule() {
        let mut ledger = ledger();
        let deposit = Command::Deposit {
            client: CLIENT,
            tx: TxId(1),
            amount: positive(10),
        };
        let withdrawal = Command::Withdrawal {
            client: CLIENT,
            tx: TxId(2),
            amount: positive(4),
        };
        let dispute = Command::Dispute {
            client: CLIENT,
            tx: TxId(1),
        };
        let resolve = Command::Resolve {
            client: CLIENT,
            tx: TxId(1),
        };
        let chargeback = Command::Chargeback {
            client: CLIENT,
            tx: TxId(1),
        };

        ledger.apply(deposit).unwrap();
        ledger.apply(withdrawal).unwrap();
        ledger.apply(dispute).unwrap();
        assert_eq!(ledger.account().available(), amount(-4));
        assert_eq!(ledger.account().held(), amount(10));

        ledger.apply(resolve).unwrap();
        assert_eq!(ledger.account().available(), amount(6));

        ledger.apply(dispute).unwrap();
        ledger.apply(chargeback).unwrap();
        assert!(ledger.account().is_locked());
        assert_eq!(ledger.account().total().unwrap(), amount(-4));
    }

    #[test]
    fn should_credit_available_and_record_the_deposit() {
        let ledger = ledger_with_deposit(5);
        assert_eq!(ledger.account().available(), amount(5));
        assert_eq!(
            ledger.entry(TxId(1)),
            Some(TransactionEntry::Deposit {
                amount: amount(5),
                state: DepositState::Normal,
            })
        );
    }

    #[test]
    fn should_reject_a_reused_id_without_changes() {
        let mut ledger = ledger_with_deposit(1);
        let before = ledger.clone();

        assert_eq!(
            ledger.deposit(TxId(1), positive(5)),
            Err(ClientLedgerError::DuplicateTransaction(TxId(1)))
        );
        assert_eq!(
            ledger.withdraw(TxId(1), positive(1)),
            Err(ClientLedgerError::DuplicateTransaction(TxId(1)))
        );
        assert_eq!(ledger, before);
    }

    #[test]
    fn should_record_no_entry_for_a_rejected_deposit() {
        let max: Amount = "79228162514264337593543950335".parse().unwrap();
        let mut ledger = ledger();
        ledger
            .deposit(TxId(1), PositiveAmount::new(max).unwrap())
            .unwrap();
        let before = ledger.clone();

        assert_eq!(
            ledger.deposit(TxId(2), positive(1)),
            Err(ClientLedgerError::Account(AccountError::Overflow))
        );
        assert_eq!(ledger, before);
    }

    #[test]
    fn should_debit_available_and_record_the_withdrawal() {
        let mut ledger = ledger_with_deposit(5);
        ledger.withdraw(TxId(2), positive(2)).unwrap();
        assert_eq!(ledger.account().available(), amount(3));
        assert_eq!(
            ledger.entry(TxId(2)),
            Some(TransactionEntry::Withdrawal { amount: amount(2) })
        );
    }

    #[test]
    fn should_record_no_entry_for_a_rejected_withdrawal() {
        let mut ledger = ledger_with_deposit(1);
        let before = ledger.clone();

        assert_eq!(
            ledger.withdraw(TxId(2), positive(2)),
            Err(ClientLedgerError::Account(AccountError::InsufficientFunds))
        );
        assert_eq!(ledger, before);
    }

    #[test]
    fn should_move_funds_and_track_state_on_dispute_and_resolve() {
        let mut ledger = ledger_with_deposit(4);

        ledger.dispute(TxId(1)).unwrap();
        assert_eq!(ledger.account().held(), amount(4));
        assert_eq!(
            ledger.entry(TxId(1)),
            Some(TransactionEntry::Deposit {
                amount: amount(4),
                state: DepositState::Disputed,
            })
        );

        ledger.resolve(TxId(1)).unwrap();
        assert_eq!(ledger.account().available(), amount(4));
        assert_eq!(ledger.account().held(), Amount::ZERO);
        assert_eq!(
            ledger.entry(TxId(1)),
            Some(TransactionEntry::Deposit {
                amount: amount(4),
                state: DepositState::Normal,
            })
        );
    }

    #[test]
    fn should_reject_disputing_unknown_withdrawn_or_already_disputed_transactions() {
        let mut ledger = ledger_with_deposit(5);
        ledger.withdraw(TxId(2), positive(1)).unwrap();
        ledger.dispute(TxId(1)).unwrap();
        let before = ledger.clone();

        assert_eq!(
            ledger.dispute(TxId(9)),
            Err(ClientLedgerError::UnknownTransaction(TxId(9)))
        );
        assert_eq!(
            ledger.dispute(TxId(2)),
            Err(ClientLedgerError::NotDisputable(TxId(2)))
        );
        assert_eq!(
            ledger.dispute(TxId(1)),
            Err(ClientLedgerError::AlreadyDisputed(TxId(1)))
        );
        assert_eq!(ledger, before);
    }

    #[test]
    fn should_require_an_open_dispute_to_resolve_or_charge_back() {
        let mut ledger = ledger_with_deposit(5);
        ledger.withdraw(TxId(2), positive(1)).unwrap();
        let before = ledger.clone();

        for id in [TxId(1), TxId(2)] {
            assert_eq!(ledger.resolve(id), Err(ClientLedgerError::NotDisputed(id)));
            assert_eq!(
                ledger.chargeback(id),
                Err(ClientLedgerError::NotDisputed(id))
            );
        }
        assert_eq!(
            ledger.resolve(TxId(9)),
            Err(ClientLedgerError::UnknownTransaction(TxId(9)))
        );
        assert_eq!(ledger, before);
    }

    #[test]
    fn should_treat_a_charged_back_deposit_as_final() {
        let mut ledger = ledger_with_deposit(10);
        ledger.dispute(TxId(1)).unwrap();
        ledger.chargeback(TxId(1)).unwrap();

        assert_eq!(
            ledger.entry(TxId(1)),
            Some(TransactionEntry::Deposit {
                amount: amount(10),
                state: DepositState::ChargedBack,
            })
        );
        assert_eq!(
            ledger.dispute(TxId(1)),
            Err(ClientLedgerError::AlreadyChargedBack(TxId(1)))
        );
        assert_eq!(
            ledger.resolve(TxId(1)),
            Err(ClientLedgerError::NotDisputed(TxId(1)))
        );
    }

    #[test]
    fn should_apply_rules_to_the_entry_of_a_restored_ledger() {
        let mut stored = ledger_with_deposit(10);
        stored.deposit(TxId(2), positive(3)).unwrap();

        let entry = stored.entry(TxId(2)).map(|entry| (TxId(2), entry));
        let mut ledger = ClientLedger::populate(stored.account().clone(), entry);
        ledger.dispute(TxId(2)).unwrap();

        assert_eq!(ledger.account().available(), amount(10));
        assert_eq!(ledger.account().held(), amount(3));
        assert_eq!(ledger.transactions().count(), 1);
    }
}
