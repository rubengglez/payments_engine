use thiserror::Error;

use crate::domain::{
    account::Account, client_id::ClientId, client_ledger::ClientLedger, tx_id::TxId,
};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("storage failure: {0}")]
pub struct RepositoryError(pub String);

pub trait LedgerRepository {
    fn get(
        &self,
        client_id: ClientId,
        tx_id: TxId,
    ) -> Result<Option<ClientLedger>, RepositoryError>;

    fn save(&mut self, ledger: &ClientLedger) -> Result<(), RepositoryError>;

    fn all(&self) -> Result<Vec<Account>, RepositoryError>;
}
