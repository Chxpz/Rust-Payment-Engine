use rust_decimal::Decimal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TxKind {
    Deposit,
}

#[derive(Debug, Clone)]
pub struct TxRecord {
    pub client_id: u16,
    pub amount: Decimal,
    pub kind: TxKind,
    pub disputed: bool,
}

#[derive(Debug, Clone)]
pub struct Account {
    pub client_id: u16,
    pub available: Decimal,
    pub held: Decimal,
    pub total: Decimal,
    pub locked: bool,
}

impl Default for Account {
    fn default() -> Self {
        Self {
            client_id: 0,
            available: Decimal::ZERO,
            held: Decimal::ZERO,
            total: Decimal::ZERO,
            locked: false,
        }
    }
}
