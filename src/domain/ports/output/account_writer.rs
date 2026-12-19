use thiserror::Error;

use crate::domain::account::Account;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("failed to write accounts: {0}")]
pub struct AccountWriterError(pub String);

pub trait AccountWriter {
    fn write_accounts(&mut self, accounts: &[Account]) -> Result<(), AccountWriterError>;
}
