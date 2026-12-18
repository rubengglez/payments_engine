use std::io;

use thiserror::Error;

use crate::{
    application::{
        chargeback_dispute, deposit_money, dispute_transaction, resolve_dispute, withdraw_money,
    },
    domain::{
        command::Command,
        error::{RepositoryError, TransactionError},
        ports::{
            input::transaction_collection::{TransactionCollection, TransactionReadError},
            output::{
                account_repository::AccountRepository, account_writer::AccountWriter,
                dispute_repository::DisputeRepository,
                transaction_repository::TransactionRepository,
            },
        },
    },
};

pub struct AppState {
    pub accounts: Box<dyn AccountRepository>,
    pub transactions: Box<dyn TransactionRepository>,
    pub disputes: Box<dyn DisputeRepository>,
}

impl AppState {
    pub fn new(
        accounts: impl AccountRepository + 'static,
        transactions: impl TransactionRepository + 'static,
        disputes: impl DisputeRepository + 'static,
    ) -> Self {
        Self {
            accounts: Box::new(accounts),
            transactions: Box::new(transactions),
            disputes: Box::new(disputes),
        }
    }
}

#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("failed to read transactions: {0}")]
    Read(#[source] io::Error),
    #[error("failed to write accounts: {0}")]
    Write(#[source] io::Error),
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

pub fn process_command(state: &mut AppState, command: Command) -> Result<(), TransactionError> {
    match command {
        Command::Deposit { client, tx, amount } => deposit_money(
            &mut *state.accounts,
            &mut *state.transactions,
            client,
            tx,
            amount,
        ),
        Command::Withdrawal { client, tx, amount } => withdraw_money(
            &mut *state.accounts,
            &mut *state.transactions,
            client,
            tx,
            amount,
        ),
        Command::Dispute { client, tx } => dispute_transaction(
            &mut *state.accounts,
            &*state.transactions,
            &mut *state.disputes,
            client,
            tx,
        ),
        Command::Resolve { client, tx } => resolve_dispute(
            &mut *state.accounts,
            &*state.transactions,
            &mut *state.disputes,
            client,
            tx,
        ),
        Command::Chargeback { client, tx } => chargeback_dispute(
            &mut *state.accounts,
            &*state.transactions,
            &mut *state.disputes,
            client,
            tx,
        ),
    }
}

pub fn process_transactions(
    state: &mut AppState,
    input: Box<dyn TransactionCollection>,
    writer: &mut dyn AccountWriter,
) -> Result<(), ProcessError> {
    for item in input.transactions() {
        match item {
            Ok(command) => {
                if let Err(error) = process_command(state, command) {
                    eprintln!("warning: skipped transaction: {error}");
                }
            }
            Err(TransactionReadError::Malformed(reason)) => {
                eprintln!("warning: skipped transaction: {reason}")
            }
            Err(TransactionReadError::Read(error)) => return Err(ProcessError::Read(error)),
        }
    }

    let accounts = state.accounts.all()?;
    writer
        .write_accounts(&accounts)
        .map_err(ProcessError::Write)
}
