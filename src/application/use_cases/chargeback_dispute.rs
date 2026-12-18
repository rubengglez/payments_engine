use crate::{
    application::domain_services::owned_transaction,
    domain::{
        client_id::ClientId,
        error::TransactionError,
        ports::output::{
            account_repository::AccountRepository, dispute_repository::DisputeRepository,
            transaction_repository::TransactionRepository,
        },
        tx_id::TxId,
    },
};

pub fn chargeback_dispute(
    accounts: &mut dyn AccountRepository,
    transactions: &dyn TransactionRepository,
    disputes: &mut dyn DisputeRepository,
    client_id: ClientId,
    id: TxId,
) -> Result<(), TransactionError> {
    let original = owned_transaction(transactions, client_id, id)?;
    let mut dispute = disputes
        .find_open(id)?
        .ok_or(TransactionError::NotDisputed(id))?;

    let mut account = accounts
        .find(client_id)?
        .ok_or(TransactionError::UnknownTransaction(id))?;
    account.chargeback(original.amount)?;
    accounts.save(account)?;

    dispute.charge_back()?;
    disputes.save(dispute)?;
    Ok(())
}
