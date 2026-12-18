use std::{env, fs::File, process};

use payments_engine::{
    application::{AppState, process_transactions},
    infrastructure::ports::{
        input::csv_input::CsvTransactions,
        output::{
            in_memory_account_repository::InMemoryAccountRepository,
            in_memory_dispute_repository::InMemoryDisputeRepository,
            in_memory_transaction_repository::InMemoryTransactionRepository,
            stdio_account_writer::StdioAccountWriter,
        },
    },
};

fn main() {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: payments_engine <transactions.csv>");
        process::exit(2);
    };

    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) => {
            eprintln!("error: cannot open {path}: {error}");
            process::exit(1);
        }
    };

    let input = Box::new(CsvTransactions::new(file));
    let mut output = StdioAccountWriter;
    let mut state = AppState::new(
        InMemoryAccountRepository::default(),
        InMemoryTransactionRepository::default(),
        InMemoryDisputeRepository::default(),
    );

    let result = process_transactions(&mut state, input, &mut output);

    if let Err(error) = result {
        eprintln!("error: {error}");
        process::exit(1);
    }
}
