use std::{fs::File, io, path::Path};

use csv::{ReaderBuilder, Trim};
use serde::Deserialize;
use thiserror::Error;

use crate::domain::{
    amount::AmountError,
    client_id::ClientId,
    command::Command,
    ports::input::transaction_collection::{TransactionCollection, TransactionReadError},
    positive_amount::PositiveAmount,
    tx_id::TxId,
};

#[derive(Debug, Error)]
#[error("cannot open {path}: {source}")]
pub struct CsvTransactionCollectionError {
    path: String,
    source: io::Error,
}

#[derive(Debug, Error)]
enum RowError {
    #[error("unknown transaction type `{0}`")]
    UnknownType(String),
    #[error("amount is missing")]
    MissingAmount,
    #[error(transparent)]
    Amount(#[from] AmountError),
}

#[derive(Debug, Deserialize)]
struct RawRecord {
    r#type: String,
    client: u16,
    tx: u32,
    amount: Option<String>,
}

pub struct CsvTransactionCollection {
    reader: csv::Reader<File>,
}

impl CsvTransactionCollection {
    pub fn new(path: impl AsRef<Path>) -> Result<Self, CsvTransactionCollectionError> {
        let path = path.as_ref();
        let file = File::open(path).map_err(|source| CsvTransactionCollectionError {
            path: path.display().to_string(),
            source,
        })?;
        let reader = ReaderBuilder::new()
            .trim(Trim::All)
            .flexible(true)
            .from_reader(file);
        Ok(Self { reader })
    }
}

impl TransactionCollection for CsvTransactionCollection {
    fn transactions(
        self: Box<Self>,
    ) -> Box<dyn Iterator<Item = Result<Command, TransactionReadError>>> {
        Box::new(self.reader.into_deserialize::<RawRecord>().map(
            |row| -> Result<Command, TransactionReadError> {
                let raw = row.map_err(read_error)?;
                to_command(raw).map_err(|error| TransactionReadError::Malformed(error.to_string()))
            },
        ))
    }
}

fn read_error(error: csv::Error) -> TransactionReadError {
    if error.is_io_error() {
        TransactionReadError::Read(error.to_string())
    } else {
        TransactionReadError::Malformed(error.to_string())
    }
}

fn to_command(raw: RawRecord) -> Result<Command, RowError> {
    let client = ClientId(raw.client);
    let tx = TxId(raw.tx);

    match raw.r#type.to_ascii_lowercase().as_str() {
        "deposit" => Ok(Command::Deposit {
            client,
            tx,
            amount: parse_amount(raw.amount.as_deref())?,
        }),
        "withdrawal" => Ok(Command::Withdrawal {
            client,
            tx,
            amount: parse_amount(raw.amount.as_deref())?,
        }),
        "dispute" => Ok(Command::Dispute { client, tx }),
        "resolve" => Ok(Command::Resolve { client, tx }),
        "chargeback" => Ok(Command::Chargeback { client, tx }),
        _ => Err(RowError::UnknownType(raw.r#type)),
    }
}

fn parse_amount(raw: Option<&str>) -> Result<PositiveAmount, RowError> {
    match raw.map(str::trim).filter(|value| !value.is_empty()) {
        None => Err(RowError::MissingAmount),
        Some(value) => Ok(PositiveAmount::new(value.parse()?)?),
    }
}
