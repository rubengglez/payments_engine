use thiserror::Error;

use crate::domain::tx_id::TxId;

/// A storage backend failed. The in-memory repositories never produce this.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("storage failure: {0}")]
pub struct RepositoryError(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TransactionError {
    #[error("unknown transaction type `{0}`")]
    UnknownType(String),
    #[error("amount is missing")]
    MissingAmount,
    #[error("invalid amount `{0}`")]
    InvalidAmount(String),
    #[error("amount must be positive")]
    NonPositiveAmount,
    #[error("account is locked")]
    AccountLocked,
    #[error("insufficient available funds")]
    InsufficientFunds,
    #[error("transaction {0} already exists")]
    DuplicateTransaction(TxId),
    #[error("transaction {0} does not exist")]
    UnknownTransaction(TxId),
    #[error("client does not own transaction {0}")]
    ClientMismatch(TxId),
    #[error("transaction {0} is a withdrawal and cannot be disputed")]
    NotDisputable(TxId),
    #[error("transaction {0} is already under dispute")]
    AlreadyDisputed(TxId),
    #[error("transaction {0} is not under dispute")]
    NotDisputed(TxId),
    #[error("transaction {0} was already charged back")]
    AlreadyChargedBack(TxId),
    #[error("arithmetic overflow")]
    ArithmeticOverflow,
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}
