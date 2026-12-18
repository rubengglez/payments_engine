use std::{io, io::Write};

use crate::domain::{account::Account, ports::output::account_writer::AccountWriter};

pub struct StdioAccountWriter;

impl AccountWriter for StdioAccountWriter {
    fn write_accounts(&mut self, accounts: &[Account]) -> io::Result<()> {
        write_accounts_to(&mut io::stdout().lock(), accounts)
    }
}

pub fn write_accounts_to(out: &mut impl Write, accounts: &[Account]) -> io::Result<()> {
    writeln!(out, "client, available, held, total, locked")?;
    for account in accounts {
        let total = account.total().map_err(io::Error::other)?;
        writeln!(
            out,
            "{}, {}, {}, {}, {}",
            account.client_id(),
            account.available(),
            account.held(),
            total,
            account.is_locked(),
        )?;
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::client_id::ClientId;

    #[test]
    fn writes_header_and_one_row_per_account() {
        let mut account = Account::new(ClientId(1));
        account.credit("1.5".parse().unwrap()).unwrap();

        let mut out = Vec::new();
        write_accounts_to(&mut out, &[account]).unwrap();

        assert_eq!(
            String::from_utf8(out).unwrap(),
            "client, available, held, total, locked\n1, 1.5, 0.0, 1.5, false\n"
        );
    }
}
