use std::collections::HashMap;

use crate::domain::{
    error::RepositoryError, ports::output::transaction_repository::TransactionRepository,
    transaction::Transaction, tx_id::TxId,
};

#[derive(Debug, Default)]
pub struct InMemoryTransactionRepository {
    transactions: HashMap<TxId, Transaction>,
}

impl TransactionRepository for InMemoryTransactionRepository {
    fn find(&self, id: TxId) -> Result<Option<Transaction>, RepositoryError> {
        Ok(self.transactions.get(&id).copied())
    }

    fn save(&mut self, transaction: Transaction) -> Result<(), RepositoryError> {
        self.transactions.insert(transaction.id, transaction);
        Ok(())
    }
}
