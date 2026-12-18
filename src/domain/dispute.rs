use crate::domain::{dispute_id::DisputeId, error::TransactionError, tx_id::TxId};

/// Where a dispute is in its lifecycle. `ChargedBack` is final.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisputeState {
    Open,
    Resolved,
    ChargedBack,
}

/// One dispute of a deposit. A deposit can have several disputes over time, because a resolved
/// deposit can be disputed again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dispute {
    id: DisputeId,
    transaction_id: TxId,
    state: DisputeState,
}

impl Dispute {
    pub fn open(id: DisputeId, transaction_id: TxId) -> Self {
        Self {
            id,
            transaction_id,
            state: DisputeState::Open,
        }
    }

    pub fn id(&self) -> DisputeId {
        self.id
    }

    pub fn transaction_id(&self) -> TxId {
        self.transaction_id
    }

    pub fn state(&self) -> DisputeState {
        self.state
    }

    /// Closes an open dispute in the client's favour.
    pub fn resolve(&mut self) -> Result<(), TransactionError> {
        self.close(DisputeState::Resolved)
    }

    /// Closes an open dispute in the bank's favour. The dispute is final afterwards.
    pub fn charge_back(&mut self) -> Result<(), TransactionError> {
        self.close(DisputeState::ChargedBack)
    }

    fn close(&mut self, state: DisputeState) -> Result<(), TransactionError> {
        if self.state != DisputeState::Open {
            return Err(TransactionError::NotDisputed(self.transaction_id));
        }
        self.state = state;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_dispute() -> Dispute {
        Dispute::open(DisputeId(1), TxId(7))
    }

    #[test]
    fn a_new_dispute_is_open_on_its_transaction() {
        let dispute = open_dispute();
        assert_eq!(dispute.id(), DisputeId(1));
        assert_eq!(dispute.transaction_id(), TxId(7));
        assert_eq!(dispute.state(), DisputeState::Open);
    }

    #[test]
    fn resolve_and_charge_back_only_close_an_open_dispute() {
        let mut resolved = open_dispute();
        resolved.resolve().unwrap();
        assert_eq!(resolved.state(), DisputeState::Resolved);
        assert_eq!(
            resolved.charge_back(),
            Err(TransactionError::NotDisputed(TxId(7)))
        );

        let mut charged_back = open_dispute();
        charged_back.charge_back().unwrap();
        assert_eq!(charged_back.state(), DisputeState::ChargedBack);
        assert_eq!(
            charged_back.resolve(),
            Err(TransactionError::NotDisputed(TxId(7)))
        );
    }
}
