use std::{env, process};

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

fn main() {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: payments_engine <transactions.csv>");
        process::exit(2);
    };

    let input = match CsvTransactionCollection::new(&path) {
        Ok(input) => Box::new(input),
        Err(error) => {
            eprintln!("error: {error}");
            process::exit(1);
        }
    };
    let mut output = StdioAccountWriter::stdout();
    let mut reporter = StderrSkippedRowReporter;
    let mut ledgers = InMemoryLedgerRepository::default();

    if let Err(error) = process_transactions(&mut ledgers, input, &mut output, &mut reporter) {
        eprintln!("error: {error}");
        process::exit(1);
    }
}
