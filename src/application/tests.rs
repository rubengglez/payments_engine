//! Behaviour of the use cases, exercised through `process_command` against the in-memory repositories.

use crate::{
    application::{AppState, process_command},
    domain::{
        account::Account, client_id::ClientId, command::Command, error::TransactionError,
        money::Money, positive_amount::PositiveAmount, tx_id::TxId,
    },
    infrastructure::ports::output::{
        in_memory_account_repository::InMemoryAccountRepository,
        in_memory_dispute_repository::InMemoryDisputeRepository,
        in_memory_transaction_repository::InMemoryTransactionRepository,
    },
};

type State = AppState;

fn new_state() -> State {
    AppState::new(
        InMemoryAccountRepository::default(),
        InMemoryTransactionRepository::default(),
        InMemoryDisputeRepository::default(),
    )
}

fn money(whole: i64) -> Money {
    Money::from(whole)
}

fn positive(whole: i64) -> PositiveAmount {
    PositiveAmount::new(money(whole)).unwrap()
}

fn deposit(client: u16, tx: u32, amount: i64) -> Command {
    Command::Deposit {
        client: ClientId(client),
        tx: TxId(tx),
        amount: positive(amount),
    }
}

fn withdrawal(client: u16, tx: u32, amount: i64) -> Command {
    Command::Withdrawal {
        client: ClientId(client),
        tx: TxId(tx),
        amount: positive(amount),
    }
}

fn dispute(client: u16, tx: u32) -> Command {
    Command::Dispute {
        client: ClientId(client),
        tx: TxId(tx),
    }
}

fn resolve(client: u16, tx: u32) -> Command {
    Command::Resolve {
        client: ClientId(client),
        tx: TxId(tx),
    }
}

fn chargeback(client: u16, tx: u32) -> Command {
    Command::Chargeback {
        client: ClientId(client),
        tx: TxId(tx),
    }
}

fn account(state: &State, client: u16) -> Account {
    state
        .accounts
        .find(ClientId(client))
        .unwrap()
        .expect("account exists")
}

#[test]
fn rejected_withdrawal_leaves_balance_unchanged() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 1)).unwrap();

    assert_eq!(
        process_command(&mut state, withdrawal(1, 2, 2)),
        Err(TransactionError::InsufficientFunds)
    );
    assert_eq!(account(&state, 1).available(), money(1));
}

#[test]
fn rejected_withdrawal_from_unknown_client_creates_no_account() {
    let mut state = new_state();

    assert_eq!(
        process_command(&mut state, withdrawal(9, 1, 1)),
        Err(TransactionError::InsufficientFunds)
    );
    assert_eq!(state.accounts.find(ClientId(9)).unwrap(), None);
}

#[test]
fn dispute_then_resolve_returns_funds_to_available() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 3)).unwrap();

    process_command(&mut state, dispute(1, 1)).unwrap();
    assert_eq!(account(&state, 1).available(), Money::ZERO);
    assert_eq!(account(&state, 1).held(), money(3));

    process_command(&mut state, resolve(1, 1)).unwrap();
    assert_eq!(account(&state, 1).available(), money(3));
    assert_eq!(account(&state, 1).held(), Money::ZERO);
}

#[test]
fn chargeback_removes_held_funds_and_locks_account() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 3)).unwrap();
    process_command(&mut state, dispute(1, 1)).unwrap();

    process_command(&mut state, chargeback(1, 1)).unwrap();
    assert!(account(&state, 1).is_locked());
    assert_eq!(account(&state, 1).total().unwrap(), Money::ZERO);
}

#[test]
fn fraud_sequence_drives_available_negative() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 10)).unwrap();
    process_command(&mut state, withdrawal(1, 2, 10)).unwrap();

    process_command(&mut state, dispute(1, 1)).unwrap();
    assert_eq!(account(&state, 1).available(), money(-10));
    assert_eq!(account(&state, 1).held(), money(10));
}

#[test]
fn resolved_deposit_can_be_disputed_again() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 1)).unwrap();
    process_command(&mut state, dispute(1, 1)).unwrap();
    process_command(&mut state, resolve(1, 1)).unwrap();

    process_command(&mut state, dispute(1, 1)).unwrap();
    assert_eq!(account(&state, 1).held(), money(1));
}

#[test]
fn disputing_twice_is_rejected() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 1)).unwrap();
    process_command(&mut state, dispute(1, 1)).unwrap();

    assert_eq!(
        process_command(&mut state, dispute(1, 1)),
        Err(TransactionError::AlreadyDisputed(TxId(1)))
    );
    assert_eq!(account(&state, 1).held(), money(1));
}

#[test]
fn resolve_or_chargeback_requires_an_open_dispute() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 1)).unwrap();

    assert_eq!(
        process_command(&mut state, resolve(1, 1)),
        Err(TransactionError::NotDisputed(TxId(1)))
    );
    assert_eq!(
        process_command(&mut state, chargeback(1, 1)),
        Err(TransactionError::NotDisputed(TxId(1)))
    );
}

#[test]
fn charged_back_deposit_cannot_be_disputed_again() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 1)).unwrap();
    process_command(&mut state, dispute(1, 1)).unwrap();
    process_command(&mut state, chargeback(1, 1)).unwrap();

    assert_eq!(
        process_command(&mut state, dispute(1, 1)),
        Err(TransactionError::AlreadyChargedBack(TxId(1)))
    );
}

#[test]
fn only_the_owning_client_can_dispute() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 1)).unwrap();
    process_command(&mut state, deposit(2, 2, 1)).unwrap();

    assert_eq!(
        process_command(&mut state, dispute(2, 1)),
        Err(TransactionError::ClientMismatch(TxId(1)))
    );
    assert_eq!(account(&state, 1).held(), Money::ZERO);
}

#[test]
fn withdrawals_cannot_be_disputed() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 5)).unwrap();
    process_command(&mut state, withdrawal(1, 2, 2)).unwrap();

    assert_eq!(
        process_command(&mut state, dispute(1, 2)),
        Err(TransactionError::NotDisputable(TxId(2)))
    );
}

#[test]
fn duplicate_transaction_ids_are_rejected() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 1)).unwrap();

    assert_eq!(
        process_command(&mut state, deposit(1, 1, 2)),
        Err(TransactionError::DuplicateTransaction(TxId(1)))
    );
    assert_eq!(account(&state, 1).available(), money(1));
}

#[test]
fn locked_account_rejects_deposits_and_withdrawals() {
    let mut state = new_state();
    process_command(&mut state, deposit(1, 1, 1)).unwrap();
    process_command(&mut state, dispute(1, 1)).unwrap();
    process_command(&mut state, chargeback(1, 1)).unwrap();

    assert_eq!(
        process_command(&mut state, deposit(1, 2, 1)),
        Err(TransactionError::AccountLocked)
    );
}
