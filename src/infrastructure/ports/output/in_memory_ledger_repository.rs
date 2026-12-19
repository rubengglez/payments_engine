use std::collections::{BTreeMap, HashMap};

use crate::domain::{
    account::Account,
    client_id::ClientId,
    client_ledger::{ClientLedger, TransactionEntry},
    ports::output::ledger_repository::{LedgerRepository, RepositoryError},
    tx_id::TxId,
};

#[derive(Debug, Default)]
pub struct InMemoryLedgerRepository {
    accounts: BTreeMap<ClientId, Account>,
    entries: HashMap<(ClientId, TxId), TransactionEntry>,
}

impl LedgerRepository for InMemoryLedgerRepository {
    fn get(
        &self,
        client_id: ClientId,
        tx_id: TxId,
    ) -> Result<Option<ClientLedger>, RepositoryError> {
        let Some(account) = self.accounts.get(&client_id) else {
            return Ok(None);
        };
        let entry = self
            .entries
            .get(&(client_id, tx_id))
            .map(|entry| (tx_id, *entry));
        Ok(Some(ClientLedger::populate(account.clone(), entry)))
    }

    fn save(&mut self, ledger: &ClientLedger) -> Result<(), RepositoryError> {
        let client_id = ledger.client_id();
        self.accounts.insert(client_id, ledger.account().clone());
        for (tx_id, entry) in ledger.transactions() {
            self.entries.insert((client_id, tx_id), entry);
        }
        Ok(())
    }

    fn all(&self) -> Result<Vec<Account>, RepositoryError> {
        Ok(self.accounts.values().cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{amount::Amount, command::Command, positive_amount::PositiveAmount};

    const CLIENT: ClientId = ClientId(1);

    fn deposit(tx: u32, whole: i64) -> Command {
        Command::Deposit {
            client: CLIENT,
            tx: TxId(tx),
            amount: PositiveAmount::new(Amount::from(whole)).unwrap(),
        }
    }

    fn repository() -> InMemoryLedgerRepository {
        let mut ledger = ClientLedger::new(CLIENT);
        ledger.apply(deposit(1, 10)).unwrap();
        ledger.apply(deposit(2, 3)).unwrap();
        let mut repository = InMemoryLedgerRepository::default();
        repository.save(&ledger).unwrap();
        repository
    }

    #[test]
    fn should_load_the_account_and_only_the_requested_entry() {
        let ledger = repository().get(CLIENT, TxId(2)).unwrap().unwrap();

        assert_eq!(ledger.account().available(), Amount::from(13));
        assert_eq!(
            ledger.transactions().map(|(id, _)| id).collect::<Vec<_>>(),
            [TxId(2)]
        );
    }

    #[test]
    fn should_load_no_entry_for_an_unknown_transaction() {
        let ledger = repository().get(CLIENT, TxId(9)).unwrap().unwrap();

        assert_eq!(ledger.transactions().count(), 0);
    }

    #[test]
    fn should_return_none_for_an_unknown_client() {
        assert_eq!(repository().get(ClientId(9), TxId(1)).unwrap(), None);
    }

    #[test]
    fn should_keep_entries_it_did_not_load_when_saving() {
        let mut repository = repository();
        let mut ledger = repository.get(CLIENT, TxId(3)).unwrap().unwrap();
        ledger.apply(deposit(3, 1)).unwrap();
        repository.save(&ledger).unwrap();

        assert!(
            repository
                .get(CLIENT, TxId(1))
                .unwrap()
                .unwrap()
                .entry(TxId(1))
                .is_some()
        );
        assert_eq!(repository.all().unwrap()[0].available(), Amount::from(14));
    }
}
