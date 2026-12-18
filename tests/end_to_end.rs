use std::{
    fs::File,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use payments_engine::{
    application::{AppState, process_transactions},
    domain::{account::Account, ports::output::account_writer::AccountWriter},
    infrastructure::ports::{
        input::csv_input::CsvTransactions,
        output::{
            in_memory_account_repository::InMemoryAccountRepository,
            in_memory_dispute_repository::InMemoryDisputeRepository,
            in_memory_transaction_repository::InMemoryTransactionRepository,
            stdio_account_writer::write_accounts_to,
        },
    },
};

/// A cloneable byte buffer, so the test can keep a handle to what the writer wrote.
#[derive(Clone, Default)]
struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

impl Write for SharedBuffer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.lock().unwrap().flush()
    }
}

/// Test double for the stdout writer: same formatting, but into a buffer the test can read.
struct BufferWriter(SharedBuffer);

impl AccountWriter for BufferWriter {
    fn write_accounts(&mut self, accounts: &[Account]) -> io::Result<()> {
        write_accounts_to(&mut self.0, accounts)
    }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Runs the full pipeline on a fixture and returns the CSV output.
fn run_fixture(name: &str) -> String {
    let input = Box::new(CsvTransactions::new(File::open(fixture(name)).unwrap()));
    let mut state = AppState::new(
        InMemoryAccountRepository::default(),
        InMemoryTransactionRepository::default(),
        InMemoryDisputeRepository::default(),
    );

    let buffer = SharedBuffer::default();
    let mut writer = BufferWriter(buffer.clone());
    process_transactions(&mut state, input, &mut writer).unwrap();

    String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap()
}

fn expected(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).unwrap()
}

#[test]
fn spec_example_produces_expected_balances() {
    let output = run_fixture("spec_example.csv");

    assert_eq!(output, expected("spec_example.expected.csv"));
    // Client 2 withdraws 3.0 with only 2.0 available, so that row is rejected.
}

#[test]
fn disputes_chargebacks_and_rejections_produce_expected_balances() {
    let output = run_fixture("disputes.csv");

    assert_eq!(output, expected("disputes.expected.csv"));
    // Skipped: dispute on a withdrawal, insufficient withdrawal, deposit on a locked account,
    // and a zero-amount deposit.
}
