use std::io;

use crate::domain::account::Account;

/// Output port: receives the final state of every account.
pub trait AccountWriter {
    fn write_accounts(&mut self, accounts: &[Account]) -> io::Result<()>;
}
