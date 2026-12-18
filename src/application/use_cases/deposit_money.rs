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

pub fn deposit_money(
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
    account.credit(amount.value())?;
    accounts.save(account)?;

    transactions.save(Transaction {
        id,
        kind: TransactionKind::Deposit,
        amount: amount.value(),
        client_id,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        error::RepositoryError,
        money::Money,
        ports::output::{
            account_repository::MockAccountRepository,
            transaction_repository::MockTransactionRepository,
        },
    };
    use mockall::predicate::eq;

    const CLIENT: ClientId = ClientId(1);
    const TX: TxId = TxId(10);

    fn amount(whole: i64) -> PositiveAmount {
        PositiveAmount::new(Money::from(whole)).unwrap()
    }

    fn account_with(whole: i64) -> Account {
        let mut account = Account::new(CLIENT);
        account.credit(Money::from(whole)).unwrap();
        account
    }

    #[test]
    fn creates_account_and_stores_deposit_for_new_client() {
        let mut transactions = MockTransactionRepository::new();
        transactions
            .expect_find()
            .with(eq(TX))
            .returning(|_| Ok(None));
        transactions
            .expect_save()
            .withf(|t| {
                *t == Transaction {
                    id: TX,
                    kind: TransactionKind::Deposit,
                    amount: Money::from(5),
                    client_id: CLIENT,
                }
            })
            .times(1)
            .returning(|_| Ok(()));

        let mut accounts = MockAccountRepository::new();
        accounts
            .expect_find()
            .with(eq(CLIENT))
            .returning(|_| Ok(None));
        accounts
            .expect_save()
            .withf(|a| a.client_id() == CLIENT && a.available() == Money::from(5))
            .times(1)
            .returning(|_| Ok(()));

        deposit_money(&mut accounts, &mut transactions, CLIENT, TX, amount(5)).unwrap();
    }

    #[test]
    fn adds_to_existing_account_balance() {
        let mut transactions = MockTransactionRepository::new();
        transactions.expect_find().returning(|_| Ok(None));
        transactions.expect_save().returning(|_| Ok(()));

        let mut accounts = MockAccountRepository::new();
        accounts
            .expect_find()
            .returning(|_| Ok(Some(account_with(3))));
        accounts
            .expect_save()
            .withf(|a| a.available() == Money::from(7))
            .times(1)
            .returning(|_| Ok(()));

        deposit_money(&mut accounts, &mut transactions, CLIENT, TX, amount(4)).unwrap();
    }

    #[test]
    fn rejects_duplicate_transaction_without_touching_accounts() {
        let existing = Transaction {
            id: TX,
            kind: TransactionKind::Deposit,
            amount: Money::from(1),
            client_id: CLIENT,
        };
        let mut transactions = MockTransactionRepository::new();
        transactions
            .expect_find()
            .returning(move |_| Ok(Some(existing)));
        transactions.expect_save().never();

        // No expectations: any call to the account repository panics.
        let mut accounts = MockAccountRepository::new();

        let result = deposit_money(&mut accounts, &mut transactions, CLIENT, TX, amount(5));

        assert_eq!(result, Err(TransactionError::DuplicateTransaction(TX)));
    }

    #[test]
    fn does_not_store_transaction_when_credit_overflows() {
        let max: Money = "79228162514264337593543950335".parse().unwrap();
        let mut full = Account::new(CLIENT);
        full.credit(max).unwrap();

        let mut transactions = MockTransactionRepository::new();
        transactions.expect_find().returning(|_| Ok(None));
        transactions.expect_save().never();

        let mut accounts = MockAccountRepository::new();
        accounts
            .expect_find()
            .returning(move |_| Ok(Some(full.clone())));
        accounts.expect_save().never();

        let result = deposit_money(&mut accounts, &mut transactions, CLIENT, TX, amount(1));

        assert_eq!(result, Err(TransactionError::ArithmeticOverflow));
    }

    #[test]
    fn propagates_account_repository_error() {
        let mut transactions = MockTransactionRepository::new();
        transactions.expect_find().returning(|_| Ok(None));
        transactions.expect_save().never();

        let mut accounts = MockAccountRepository::new();
        accounts
            .expect_find()
            .returning(|_| Err(RepositoryError("db down".into())));

        let result = deposit_money(&mut accounts, &mut transactions, CLIENT, TX, amount(5));

        assert_eq!(
            result,
            Err(TransactionError::Repository(RepositoryError(
                "db down".into()
            )))
        );
    }
}
