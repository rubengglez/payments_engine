use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use payments_engine::{
    application::process_transactions::process_transactions,
    infrastructure::ports::{
        input::csv_transaction_collection::CsvTransactionCollection,
        output::{
            in_memory_ledger_repository::InMemoryLedgerRepository,
            stderr_skipped_row_reporter::StderrSkippedRowReporter,
            stdio_account_writer::StdioAccountWriter,
        },
    },
};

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

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn run_fixture(name: &str) -> String {
    let input = Box::new(CsvTransactionCollection::new(fixture(name)).unwrap());
    let mut ledgers = InMemoryLedgerRepository::default();

    let buffer = SharedBuffer::default();
    let mut writer = StdioAccountWriter::new(buffer.clone());
    process_transactions(
        &mut ledgers,
        input,
        &mut writer,
        &mut StderrSkippedRowReporter,
    )
    .unwrap();

    String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap()
}

fn expected(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).unwrap()
}

#[test]
fn should_produce_expected_balances_for_the_spec_example() {
    let output = run_fixture("spec_example.csv");

    assert_eq!(output, expected("spec_example.expected.csv"));
}

#[test]
fn should_produce_expected_balances_for_disputes_chargebacks_and_rejections() {
    let output = run_fixture("disputes.csv");

    assert_eq!(output, expected("disputes.expected.csv"));
}
