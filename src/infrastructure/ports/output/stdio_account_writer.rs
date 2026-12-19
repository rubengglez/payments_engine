use std::io::{self, Stdout, Write};

use crate::domain::{
    account::Account,
    ports::output::account_writer::{AccountWriter, AccountWriterError},
};

pub struct StdioAccountWriter<W: Write> {
    out: W,
}

impl StdioAccountWriter<Stdout> {
    pub fn stdout() -> Self {
        Self::new(io::stdout())
    }
}

impl<W: Write> StdioAccountWriter<W> {
    pub fn new(out: W) -> Self {
        Self { out }
    }

    fn write_csv(&mut self, accounts: &[Account]) -> io::Result<()> {
        writeln!(self.out, "client, available, held, total, locked")?;
        for account in accounts {
            let total = account.total().map_err(io::Error::other)?;
            writeln!(
                self.out,
                "{}, {}, {}, {}, {}",
                account.client_id(),
                account.available(),
                account.held(),
                total,
                account.is_locked(),
            )?;
        }
        self.out.flush()
    }
}

impl<W: Write> AccountWriter for StdioAccountWriter<W> {
    fn write_accounts(&mut self, accounts: &[Account]) -> Result<(), AccountWriterError> {
        self.write_csv(accounts)
            .map_err(|error| AccountWriterError(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        client_id::ClientId, client_ledger::ClientLedger, command::Command,
        positive_amount::PositiveAmount, tx_id::TxId,
    };

    #[test]
    fn should_write_a_header_and_one_row_per_account() {
        let mut ledger = ClientLedger::new(ClientId(1));
        ledger
            .apply(Command::Deposit {
                client: ClientId(1),
                tx: TxId(1),
                amount: PositiveAmount::new("1.5".parse().unwrap()).unwrap(),
            })
            .unwrap();

        let mut writer = StdioAccountWriter::new(Vec::new());
        writer.write_accounts(&[ledger.account().clone()]).unwrap();

        assert_eq!(
            String::from_utf8(writer.out).unwrap(),
            "client, available, held, total, locked\n1, 1.5, 0.0, 1.5, false\n"
        );
    }
}
