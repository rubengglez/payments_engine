use crate::domain::{client_id::ClientId, money::Money, tx_id::TxId};

/// Whether a stored transaction credited or debited its account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionKind {
    Deposit,
    Withdrawal,
}

/// A stored deposit or withdrawal. Disputes refer to it by `id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transaction {
    pub id: TxId,
    pub kind: TransactionKind,
    pub amount: Money,
    pub client_id: ClientId,
}
