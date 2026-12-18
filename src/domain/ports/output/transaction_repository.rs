use crate::domain::{error::RepositoryError, transaction::Transaction, tx_id::TxId};

/// Output port: storage for deposits and withdrawals.
#[cfg_attr(test, mockall::automock)]
pub trait TransactionRepository {
    fn find(&self, id: TxId) -> Result<Option<Transaction>, RepositoryError>;

    /// Inserts a transaction under its ID.
    fn save(&mut self, transaction: Transaction) -> Result<(), RepositoryError>;
}
