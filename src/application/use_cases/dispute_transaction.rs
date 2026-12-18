use crate::{
    application::domain_services::owned_transaction,
    domain::{
        client_id::ClientId,
        dispute::Dispute,
        error::TransactionError,
        ports::output::{
            account_repository::AccountRepository, dispute_repository::DisputeRepository,
            transaction_repository::TransactionRepository,
        },
        transaction::TransactionKind,
        tx_id::TxId,
    },
};

/// Moves a deposit's amount from available to held and opens a dispute on it.
pub fn dispute_transaction(
    accounts: &mut dyn AccountRepository,
    transactions: &dyn TransactionRepository,
    disputes: &mut dyn DisputeRepository,
    client_id: ClientId,
    id: TxId,
) -> Result<(), TransactionError> {
    let original = owned_transaction(transactions, client_id, id)?;
    if original.kind == TransactionKind::Withdrawal {
        return Err(TransactionError::NotDisputable(id));
    }
    if disputes.has_charged_back(id)? {
        return Err(TransactionError::AlreadyChargedBack(id));
    }
    if disputes.find_open(id)?.is_some() {
        return Err(TransactionError::AlreadyDisputed(id));
    }

    let mut account = accounts
        .find(client_id)?
        .ok_or(TransactionError::UnknownTransaction(id))?;
    account.hold(original.amount)?;
    accounts.save(account)?;

    let dispute_id = disputes.next_id()?;
    disputes.save(Dispute::open(dispute_id, id))?;
    Ok(())
}
