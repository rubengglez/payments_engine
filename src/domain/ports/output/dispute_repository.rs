use crate::domain::{dispute::Dispute, dispute_id::DisputeId, error::RepositoryError, tx_id::TxId};

/// Output port: storage for disputes.
pub trait DisputeRepository {
    /// Allocates an ID for a new dispute.
    fn next_id(&mut self) -> Result<DisputeId, RepositoryError>;

    /// The dispute on `transaction_id` that is currently open, if any.
    fn find_open(&self, transaction_id: TxId) -> Result<Option<Dispute>, RepositoryError>;

    /// Whether any dispute on `transaction_id` has been charged back.
    fn has_charged_back(&self, transaction_id: TxId) -> Result<bool, RepositoryError>;

    /// Inserts or replaces a dispute by its ID.
    fn save(&mut self, dispute: Dispute) -> Result<(), RepositoryError>;
}
