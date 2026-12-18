use crate::domain::{account::Account, client_id::ClientId, error::RepositoryError};

/// Output port: storage for client accounts.
#[cfg_attr(test, mockall::automock)]
pub trait AccountRepository {
    fn find(&self, client_id: ClientId) -> Result<Option<Account>, RepositoryError>;

    /// Inserts or replaces the account for its client.
    fn save(&mut self, account: Account) -> Result<(), RepositoryError>;

    /// Every account, ordered by client ID.
    fn all(&self) -> Result<Vec<Account>, RepositoryError>;
}
