use crate::domain::{client_id::ClientId, positive_amount::PositiveAmount, tx_id::TxId};

/// One validated input row. The use cases apply the business rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Deposit {
        client: ClientId,
        tx: TxId,
        amount: PositiveAmount,
    },
    Withdrawal {
        client: ClientId,
        tx: TxId,
        amount: PositiveAmount,
    },
    Dispute {
        client: ClientId,
        tx: TxId,
    },
    Resolve {
        client: ClientId,
        tx: TxId,
    },
    Chargeback {
        client: ClientId,
        tx: TxId,
    },
}
