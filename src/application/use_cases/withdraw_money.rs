use crate::{
    application::domain_services::check_transaction_does_not_exist,
    domain::{
        account::Account,
        client_id::ClientId,
        error::TransactionError,
        ports::output::{
            account_repository::AccountRepository, transaction_repository::TransactionRepository,
        },
        positive_amount::PositiveAmount,
        transaction::{Transaction, TransactionKind},
        tx_id::TxId,
    },
};

pub fn withdraw_money(
    accounts: &mut dyn AccountRepository,
    transactions: &mut dyn TransactionRepository,
    client_id: ClientId,
    id: TxId,
    amount: PositiveAmount,
) -> Result<(), TransactionError> {
    check_transaction_does_not_exist(transactions, id)?;

    let mut account = accounts
        .find(client_id)?
        .unwrap_or_else(|| Account::new(client_id));
    account.debit(amount.value())?;
    accounts.save(account)?;

    transactions.save(Transaction {
        id,
        kind: TransactionKind::Withdrawal,
        amount: amount.value(),
        client_id,
    })?;
    Ok(())
}
