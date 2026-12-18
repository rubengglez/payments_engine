use std::{fs::File, io};

use csv::{ReaderBuilder, Trim};
use serde::Deserialize;

use crate::domain::{
    client_id::ClientId,
    command::Command,
    error::TransactionError,
    ports::input::transaction_collection::{TransactionCollection, TransactionReadError},
    positive_amount::PositiveAmount,
    tx_id::TxId,
};

#[derive(Debug, Deserialize)]
struct RawRecord {
    r#type: String,
    client: u16,
    tx: u32,
    amount: Option<String>,
}

/// Streams commands from a CSV file, one row at a time.
pub struct CsvTransactions {
    reader: csv::Reader<File>,
}

impl CsvTransactions {
    pub fn new(file: File) -> Self {
        let reader = ReaderBuilder::new()
            .trim(Trim::All)
            .flexible(true)
            .from_reader(file);
        Self { reader }
    }
}

impl TransactionCollection for CsvTransactions {
    fn transactions(
        self: Box<Self>,
    ) -> Box<dyn Iterator<Item = Result<Command, TransactionReadError>>> {
        Box::new(self.reader.into_deserialize::<RawRecord>().map(
            |row| -> Result<Command, TransactionReadError> {
                let raw = row?;
                Command::try_from(raw)
                    .map_err(|error| TransactionReadError::Malformed(error.to_string()))
            },
        ))
    }
}

impl From<csv::Error> for TransactionReadError {
    fn from(error: csv::Error) -> Self {
        if let csv::ErrorKind::Io(_) = error.kind() {
            TransactionReadError::Read(io::Error::from(error))
        } else {
            TransactionReadError::Malformed(error.to_string())
        }
    }
}

impl TryFrom<RawRecord> for Command {
    type Error = TransactionError;

    fn try_from(raw: RawRecord) -> Result<Self, Self::Error> {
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
            _ => Err(TransactionError::UnknownType(raw.r#type)),
        }
    }
}

fn parse_amount(raw: Option<&str>) -> Result<PositiveAmount, TransactionError> {
    match raw.map(str::trim).filter(|value| !value.is_empty()) {
        None => Err(TransactionError::MissingAmount),
        Some(value) => PositiveAmount::new(value.parse()?),
    }
}
