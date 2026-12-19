use thiserror::Error;

use crate::{
    application::execute_command::execute_command,
    domain::{
        client_ledger::ClientLedgerError,
        ports::{
            input::transaction_collection::{TransactionCollection, TransactionReadError},
            output::{
                account_writer::{AccountWriter, AccountWriterError},
                ledger_repository::{LedgerRepository, RepositoryError},
                skipped_row_reporter::{SkippedRow, SkippedRowReporter},
            },
        },
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProcessError {
    #[error(transparent)]
    Rejected(#[from] ClientLedgerError),
    #[error(transparent)]
    Input(#[from] TransactionReadError),
    #[error(transparent)]
    Repository(#[from] RepositoryError),
    #[error(transparent)]
    Output(#[from] AccountWriterError),
}

impl ProcessError {
    fn into_skipped_row(self) -> Result<SkippedRow, ProcessError> {
        match self {
            ProcessError::Rejected(error) => Ok(SkippedRow::Rejected(error)),
            ProcessError::Input(TransactionReadError::Malformed(reason)) => {
                Ok(SkippedRow::Malformed(reason))
            }
            error => Err(error),
        }
    }
}

pub fn process_transactions(
    ledgers: &mut dyn LedgerRepository,
    input: Box<dyn TransactionCollection>,
    writer: &mut dyn AccountWriter,
    reporter: &mut dyn SkippedRowReporter,
) -> Result<(), ProcessError> {
    for item in input.transactions() {
        let result = item
            .map_err(ProcessError::from)
            .and_then(|command| execute_command(ledgers, command));
        if let Err(error) = result {
            reporter.report(error.into_skipped_row()?);
        }
    }

    let accounts = ledgers.all()?;
    writer.write_accounts(&accounts)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{
            account::{Account, AccountError},
            amount::Amount,
            client_id::ClientId,
            client_ledger::ClientLedger,
            command::Command,
            positive_amount::PositiveAmount,
            tx_id::TxId,
        },
        infrastructure::ports::output::in_memory_ledger_repository::InMemoryLedgerRepository,
    };

    struct VecCollection(Vec<Result<Command, TransactionReadError>>);

    impl TransactionCollection for VecCollection {
        fn transactions(
            self: Box<Self>,
        ) -> Box<dyn Iterator<Item = Result<Command, TransactionReadError>>> {
            Box::new(self.0.into_iter())
        }
    }

    #[derive(Default)]
    struct RecordingWriter(Vec<Account>);

    impl AccountWriter for RecordingWriter {
        fn write_accounts(&mut self, accounts: &[Account]) -> Result<(), AccountWriterError> {
            self.0 = accounts.to_vec();
            Ok(())
        }
    }

    #[derive(Default)]
    struct RecordingReporter(Vec<SkippedRow>);

    impl SkippedRowReporter for RecordingReporter {
        fn report(&mut self, row: SkippedRow) {
            self.0.push(row);
        }
    }

    struct FailingRepository;

    impl LedgerRepository for FailingRepository {
        fn get(&self, _: ClientId, _: TxId) -> Result<Option<ClientLedger>, RepositoryError> {
            Err(RepositoryError("db down".into()))
        }

        fn save(&mut self, _: &ClientLedger) -> Result<(), RepositoryError> {
            Ok(())
        }

        fn all(&self) -> Result<Vec<Account>, RepositoryError> {
            Ok(Vec::new())
        }
    }

    fn amount(amount: i64) -> Amount {
        Amount::from(amount)
    }

    fn positive(amount: i64) -> PositiveAmount {
        PositiveAmount::new(Amount::from(amount)).unwrap()
    }

    fn deposit(client: u16, tx: u32, amount: i64) -> Command {
        Command::Deposit {
            client: ClientId(client),
            tx: TxId(tx),
            amount: positive(amount),
        }
    }

    fn withdrawal(client: u16, tx: u32, amount: i64) -> Command {
        Command::Withdrawal {
            client: ClientId(client),
            tx: TxId(tx),
            amount: positive(amount),
        }
    }

    fn dispute(client: u16, tx: u32) -> Command {
        Command::Dispute {
            client: ClientId(client),
            tx: TxId(tx),
        }
    }

    fn resolve(client: u16, tx: u32) -> Command {
        Command::Resolve {
            client: ClientId(client),
            tx: TxId(tx),
        }
    }

    fn chargeback(client: u16, tx: u32) -> Command {
        Command::Chargeback {
            client: ClientId(client),
            tx: TxId(tx),
        }
    }

    fn rejected(error: impl Into<ClientLedgerError>) -> SkippedRow {
        SkippedRow::Rejected(error.into())
    }

    struct Run {
        result: Result<(), ProcessError>,
        accounts: Vec<Account>,
        skipped: Vec<SkippedRow>,
    }

    impl Run {
        fn find_account(&self, client: u16) -> Option<&Account> {
            self.accounts
                .iter()
                .find(|account| account.client_id() == ClientId(client))
        }

        fn account(&self, client: u16) -> &Account {
            self.find_account(client).expect("account exists")
        }
    }

    fn run(
        ledgers: &mut dyn LedgerRepository,
        rows: Vec<Result<Command, TransactionReadError>>,
    ) -> Run {
        let mut writer = RecordingWriter::default();
        let mut reporter = RecordingReporter::default();
        let result = process_transactions(
            ledgers,
            Box::new(VecCollection(rows)),
            &mut writer,
            &mut reporter,
        );
        Run {
            result,
            accounts: writer.0,
            skipped: reporter.0,
        }
    }

    fn run_commands(commands: Vec<Command>) -> Run {
        let mut ledgers = InMemoryLedgerRepository::default();
        run(&mut ledgers, commands.into_iter().map(Ok).collect())
    }

    #[test]
    fn should_skip_rejected_and_malformed_rows_and_write_every_account() {
        let mut ledgers = InMemoryLedgerRepository::default();
        let rows = vec![
            Ok(deposit(1, 1, 5)),
            Ok(withdrawal(1, 2, 9)),
            Err(TransactionReadError::Malformed("bad row".into())),
            Ok(deposit(2, 3, 1)),
            Ok(deposit(3, 4, 5)),
            Ok(withdrawal(3, 5, 4)),
        ];

        let outcome = run(&mut ledgers, rows);

        assert_eq!(outcome.result, Ok(()));
        assert_eq!(
            outcome.skipped,
            vec![
                rejected(AccountError::InsufficientFunds),
                SkippedRow::Malformed("bad row".into()),
            ]
        );
        assert_eq!(outcome.accounts.len(), 3);
        assert_eq!(outcome.account(1).available(), amount(5));
        assert_eq!(outcome.account(2).available(), amount(1));
        assert_eq!(outcome.account(3).available(), amount(1));
    }

    #[test]
    fn should_report_nothing_when_every_row_is_applied() {
        let outcome = run_commands(vec![deposit(1, 1, 5), dispute(1, 1)]);

        assert_eq!(outcome.result, Ok(()));
        assert!(outcome.skipped.is_empty());
        // It was disputed, so the available balance is 0 and the held balance is 5.
        assert_eq!(outcome.account(1).available(), amount(0));
        assert_eq!(outcome.account(1).held(), amount(5));
    }

    #[test]
    fn should_stop_on_a_storage_failure() {
        let mut ledgers = FailingRepository;

        let outcome = run(&mut ledgers, vec![Ok(deposit(1, 1, 5))]);

        assert_eq!(
            outcome.result,
            Err(ProcessError::Repository(RepositoryError("db down".into())))
        );
        assert!(outcome.accounts.is_empty());
        assert!(outcome.skipped.is_empty());
    }

    #[test]
    fn should_stop_on_a_read_failure() {
        let mut ledgers = InMemoryLedgerRepository::default();
        let failure = TransactionReadError::Read("disk error".into());

        let outcome = run(&mut ledgers, vec![Err(failure.clone())]);

        assert_eq!(outcome.result, Err(ProcessError::Input(failure)));
        assert!(outcome.accounts.is_empty());
        assert!(outcome.skipped.is_empty());
    }

    #[test]
    fn should_create_no_account_when_a_withdrawal_from_an_unknown_client_is_rejected() {
        let outcome = run_commands(vec![withdrawal(9, 1, 1)]);

        assert_eq!(
            outcome.skipped,
            vec![rejected(AccountError::InsufficientFunds)]
        );
        assert_eq!(outcome.find_account(9), None);
    }

    #[test]
    fn should_return_funds_to_available_when_a_dispute_is_resolved() {
        let mut ledgers = InMemoryLedgerRepository::default();

        let disputed = run(&mut ledgers, vec![Ok(deposit(1, 1, 3)), Ok(dispute(1, 1))]);
        assert!(disputed.skipped.is_empty());
        assert_eq!(disputed.account(1).available(), Amount::ZERO);
        assert_eq!(disputed.account(1).held(), amount(3));

        let resolved = run(&mut ledgers, vec![Ok(resolve(1, 1))]);
        assert!(resolved.skipped.is_empty());
        assert_eq!(resolved.account(1).available(), amount(3));
        assert_eq!(resolved.account(1).held(), Amount::ZERO);
    }

    #[test]
    fn should_remove_held_funds_and_lock_the_account_on_chargeback() {
        let outcome = run_commands(vec![deposit(1, 1, 3), dispute(1, 1), chargeback(1, 1)]);

        assert!(outcome.skipped.is_empty());
        assert!(outcome.account(1).is_locked());
        assert_eq!(outcome.account(1).total().unwrap(), Amount::ZERO);
    }

    #[test]
    fn should_drive_available_negative_when_a_withdrawn_deposit_is_disputed() {
        let outcome = run_commands(vec![deposit(1, 1, 10), withdrawal(1, 2, 10), dispute(1, 1)]);

        assert!(outcome.skipped.is_empty());
        assert_eq!(outcome.account(1).available(), amount(-10));
        assert_eq!(outcome.account(1).held(), amount(10));
    }

    #[test]
    fn should_allow_disputing_a_resolved_deposit_again() {
        let outcome = run_commands(vec![
            deposit(1, 1, 1),
            dispute(1, 1),
            resolve(1, 1),
            dispute(1, 1),
        ]);

        assert!(outcome.skipped.is_empty());
        assert_eq!(outcome.account(1).held(), amount(1));
    }

    #[test]
    fn should_reject_disputing_the_same_deposit_twice() {
        let outcome = run_commands(vec![deposit(1, 1, 1), dispute(1, 1), dispute(1, 1)]);

        assert_eq!(
            outcome.skipped,
            vec![rejected(ClientLedgerError::AlreadyDisputed(TxId(1)))]
        );
        assert_eq!(outcome.account(1).held(), amount(1));
    }

    #[test]
    fn should_require_an_open_dispute_to_resolve_or_charge_back() {
        let outcome = run_commands(vec![deposit(1, 1, 1), resolve(1, 1), chargeback(1, 1)]);

        assert_eq!(
            outcome.skipped,
            vec![
                rejected(ClientLedgerError::NotDisputed(TxId(1))),
                rejected(ClientLedgerError::NotDisputed(TxId(1))),
            ]
        );
        assert_eq!(outcome.account(1).available(), amount(1));
        assert!(!outcome.account(1).is_locked());
    }

    #[test]
    fn should_reject_disputing_a_charged_back_deposit() {
        let outcome = run_commands(vec![
            deposit(1, 1, 1),
            dispute(1, 1),
            chargeback(1, 1),
            dispute(1, 1),
        ]);

        assert_eq!(
            outcome.skipped,
            vec![rejected(ClientLedgerError::AlreadyChargedBack(TxId(1)))]
        );
    }

    #[test]
    fn should_only_let_the_owning_client_dispute() {
        let outcome = run_commands(vec![deposit(1, 1, 1), deposit(2, 2, 1), dispute(2, 1)]);

        assert_eq!(
            outcome.skipped,
            vec![rejected(ClientLedgerError::UnknownTransaction(TxId(1)))]
        );
        assert_eq!(outcome.account(1).held(), Amount::ZERO);
        assert_eq!(outcome.account(2).held(), Amount::ZERO);
    }

    #[test]
    fn should_create_no_account_when_an_unknown_client_disputes() {
        let outcome = run_commands(vec![dispute(9, 1)]);

        assert_eq!(
            outcome.skipped,
            vec![rejected(ClientLedgerError::UnknownTransaction(TxId(1)))]
        );
        assert_eq!(outcome.find_account(9), None);
    }

    #[test]
    fn should_reject_disputing_a_withdrawal() {
        let outcome = run_commands(vec![deposit(1, 1, 5), withdrawal(1, 2, 2), dispute(1, 2)]);

        assert_eq!(
            outcome.skipped,
            vec![rejected(ClientLedgerError::NotDisputable(TxId(2)))]
        );
    }

    #[test]
    fn should_reject_duplicate_transaction_ids() {
        let outcome = run_commands(vec![deposit(1, 1, 1), deposit(1, 1, 2)]);

        assert_eq!(
            outcome.skipped,
            vec![rejected(ClientLedgerError::DuplicateTransaction(TxId(1)))]
        );
        assert_eq!(outcome.account(1).available(), amount(1));
    }

    #[test]
    fn should_reject_deposits_and_withdrawals_on_a_locked_account() {
        let outcome = run_commands(vec![
            deposit(1, 1, 1),
            dispute(1, 1),
            chargeback(1, 1),
            deposit(1, 2, 1),
            withdrawal(1, 3, 1),
        ]);

        assert_eq!(
            outcome.skipped,
            vec![
                rejected(AccountError::Locked),
                rejected(AccountError::Locked),
            ]
        );
    }
}
