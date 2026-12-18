use std::collections::BTreeMap;

use crate::domain::{
    account::Account, client_id::ClientId, error::RepositoryError,
    ports::output::account_repository::AccountRepository,
};

#[derive(Debug, Default)]
pub struct InMemoryAccountRepository {
    accounts: BTreeMap<ClientId, Account>,
}

impl AccountRepository for InMemoryAccountRepository {
    fn find(&self, client_id: ClientId) -> Result<Option<Account>, RepositoryError> {
        Ok(self.accounts.get(&client_id).cloned())
    }

    fn save(&mut self, account: Account) -> Result<(), RepositoryError> {
        self.accounts.insert(account.client_id(), account);
        Ok(())
    }

    fn all(&self) -> Result<Vec<Account>, RepositoryError> {
        Ok(self.accounts.values().cloned().collect())
    }
}
