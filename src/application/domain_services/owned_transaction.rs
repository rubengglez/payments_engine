use crate::domain::{
    client_id::ClientId, error::TransactionError,
    ports::output::transaction_repository::TransactionRepository, transaction::Transaction,
    tx_id::TxId,
};

/// Returns a stored transaction, provided it belongs to `client_id`.
pub(crate) fn owned_transaction(
    transactions: &dyn TransactionRepository,
    client_id: ClientId,
    id: TxId,
) -> Result<Transaction, TransactionError> {
    let transaction = transactions
        .find(id)?
        .ok_or(TransactionError::UnknownTransaction(id))?;
    if transaction.client_id != client_id {
        return Err(TransactionError::ClientMismatch(id));
    }
    Ok(transaction)
}
