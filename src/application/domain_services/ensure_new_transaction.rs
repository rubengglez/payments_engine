use crate::domain::{
    error::TransactionError, ports::output::transaction_repository::TransactionRepository,
    tx_id::TxId,
};

pub(crate) fn check_transaction_does_not_exist(
    transactions: &dyn TransactionRepository,
    id: TxId,
) -> Result<(), TransactionError> {
    if transactions.find(id)?.is_some() {
        Err(TransactionError::DuplicateTransaction(id))
    } else {
        Ok(())
    }
}
