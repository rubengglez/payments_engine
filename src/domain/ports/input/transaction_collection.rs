use thiserror::Error;

use crate::domain::command::Command;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TransactionReadError {
    #[error("malformed transaction: {0}")]
    Malformed(String),
    #[error("failed to read transactions: {0}")]
    Read(String),
}

pub trait TransactionCollection {
    fn transactions(
        self: Box<Self>,
    ) -> Box<dyn Iterator<Item = Result<Command, TransactionReadError>>>;
}
