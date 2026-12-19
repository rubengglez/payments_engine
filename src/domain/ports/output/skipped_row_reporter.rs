use thiserror::Error;

use crate::domain::client_ledger::ClientLedgerError;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SkippedRow {
    #[error(transparent)]
    Rejected(#[from] ClientLedgerError),
    #[error("malformed transaction: {0}")]
    Malformed(String),
}

pub trait SkippedRowReporter {
    fn report(&mut self, row: SkippedRow);
}
