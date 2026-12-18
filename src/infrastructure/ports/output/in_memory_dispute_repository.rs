use std::collections::HashMap;

use crate::domain::{
    dispute::{Dispute, DisputeState},
    dispute_id::DisputeId,
    error::RepositoryError,
    ports::output::dispute_repository::DisputeRepository,
    tx_id::TxId,
};

#[derive(Debug, Default)]
pub struct InMemoryDisputeRepository {
    last_id: u64,
    disputes: HashMap<DisputeId, Dispute>,
    by_transaction: HashMap<TxId, Vec<DisputeId>>,
}

impl InMemoryDisputeRepository {
    fn disputes_for(&self, transaction_id: TxId) -> impl Iterator<Item = &Dispute> + '_ {
        self.by_transaction
            .get(&transaction_id)
            .into_iter()
            .flatten()
            .filter_map(|id| self.disputes.get(id))
    }
}

impl DisputeRepository for InMemoryDisputeRepository {
    fn next_id(&mut self) -> Result<DisputeId, RepositoryError> {
        self.last_id += 1;
        Ok(DisputeId(self.last_id))
    }

    fn find_open(&self, transaction_id: TxId) -> Result<Option<Dispute>, RepositoryError> {
        Ok(self
            .disputes_for(transaction_id)
            .find(|dispute| dispute.state() == DisputeState::Open)
            .copied())
    }

    fn has_charged_back(&self, transaction_id: TxId) -> Result<bool, RepositoryError> {
        Ok(self
            .disputes_for(transaction_id)
            .any(|dispute| dispute.state() == DisputeState::ChargedBack))
    }

    fn save(&mut self, dispute: Dispute) -> Result<(), RepositoryError> {
        let ids = self
            .by_transaction
            .entry(dispute.transaction_id())
            .or_default();
        if !ids.contains(&dispute.id()) {
            ids.push(dispute.id());
        }
        self.disputes.insert(dispute.id(), dispute);
        Ok(())
    }
}
