use crate::domain::{client_id::ClientId, positive_amount::PositiveAmount, tx_id::TxId};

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

impl Command {
    pub fn client(self) -> ClientId {
        match self {
            Command::Deposit { client, .. }
            | Command::Withdrawal { client, .. }
            | Command::Dispute { client, .. }
            | Command::Resolve { client, .. }
            | Command::Chargeback { client, .. } => client,
        }
    }

    pub fn tx(self) -> TxId {
        match self {
            Command::Deposit { tx, .. }
            | Command::Withdrawal { tx, .. }
            | Command::Dispute { tx, .. }
            | Command::Resolve { tx, .. }
            | Command::Chargeback { tx, .. } => tx,
        }
    }
}
