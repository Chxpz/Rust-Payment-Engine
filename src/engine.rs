use std::collections::HashMap;

use rust_decimal::Decimal;

use crate::model::{Account, TxKind, TxRecord};

pub struct Engine {
    accounts: HashMap<u16, Account>,
    tx_index: HashMap<u32, TxRecord>,
}

impl Engine {
    pub fn new(estimated_clients: usize, estimated_deposits: usize) -> Self {
        Self {
            accounts: HashMap::with_capacity(estimated_clients),
            tx_index: HashMap::with_capacity(estimated_deposits),
        }
    }

    fn get_or_create_account(&mut self, client_id: u16) -> &mut Account {
        self.accounts.entry(client_id).or_insert_with(|| Account {
            client_id,
            ..Account::default()
        })
    }

    pub fn accounts(&self) -> impl Iterator<Item = &Account> {
        self.accounts.values()
    }

    pub fn apply(&mut self, evt: Event) {
        match evt {
            Event::Deposit { client, tx, amount } => {
                if amount <= Decimal::ZERO {
                    return;
                }
                // If a duplicate tx id appears, ignore per spec assumptions (tx ids are unique)
                if self.tx_index.contains_key(&tx) {
                    return;
                }
                let account = self.get_or_create_account(client);
                if account.locked {
                    return;
                }
                account.available += amount;
                account.total += amount;
                self.tx_index.insert(
                    tx,
                    TxRecord {
                        client_id: client,
                        amount,
                        kind: TxKind::Deposit,
                        disputed: false,
                    },
                );
            }
            Event::Withdrawal { client, tx, amount } => {
                let _ = tx; // tx is part of external schema; kept for traceability
                if amount <= Decimal::ZERO {
                    return;
                }
                let account = self.get_or_create_account(client);
                if account.locked {
                    return;
                }
                if account.available >= amount {
                    account.available -= amount;
                    account.total -= amount;
                } else {
                    // Insufficient funds: withdrawal fails with no state change
                }
            }
            Event::Dispute { client, tx } => {
                let Some(record_ro) = self.tx_index.get(&tx) else {
                    return;
                };
                if record_ro.client_id != client {
                    return;
                }
                if !matches!(record_ro.kind, TxKind::Deposit) {
                    return;
                }
                if record_ro.disputed {
                    return;
                }
                let amount = record_ro.amount;
                let account = self.get_or_create_account(client);
                if account.locked {
                    return;
                }
                // Per spec, move amount from available to held; allow available to go negative
                account.available -= amount;
                account.held += amount;
                if let Some(record) = self.tx_index.get_mut(&tx) {
                    record.disputed = true;
                }
            }
            Event::Resolve { client, tx } => {
                let Some(record_ro) = self.tx_index.get(&tx) else {
                    return;
                };
                if record_ro.client_id != client {
                    return;
                }
                if !record_ro.disputed {
                    return;
                }
                let amount = record_ro.amount;
                let account = self.get_or_create_account(client);
                if account.locked {
                    return;
                }
                account.held -= amount;
                account.available += amount;
                if let Some(record) = self.tx_index.get_mut(&tx) {
                    record.disputed = false;
                }
            }
            Event::Chargeback { client, tx } => {
                let Some(record_ro) = self.tx_index.get(&tx) else {
                    return;
                };
                if record_ro.client_id != client {
                    return;
                }
                if !record_ro.disputed {
                    return;
                }
                let amount = record_ro.amount;
                let account = self.get_or_create_account(client);
                if account.locked {
                    return;
                }
                account.held -= amount;
                account.total -= amount;
                account.locked = true;
                if let Some(record) = self.tx_index.get_mut(&tx) {
                    record.disputed = false;
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum Event {
    Deposit {
        client: u16,
        tx: u32,
        amount: Decimal,
    },
    Withdrawal {
        client: u16,
        tx: u32,
        amount: Decimal,
    },
    Dispute {
        client: u16,
        tx: u32,
    },
    Resolve {
        client: u16,
        tx: u32,
    },
    Chargeback {
        client: u16,
        tx: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::str::FromStr;

    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn get_account<'a>(e: &'a Engine, id: u16) -> &'a Account {
        e.accounts().find(|a| a.client_id == id).unwrap()
    }

    #[test]
    fn deposit_and_withdrawal_ok() {
        let mut eng = Engine::new(8, 8);
        eng.apply(Event::Deposit {
            client: 1,
            tx: 1,
            amount: dec("1.0000"),
        });
        eng.apply(Event::Withdrawal {
            client: 1,
            tx: 2,
            amount: dec("0.5000"),
        });
        let a = get_account(&eng, 1);
        assert_eq!(a.available, dec("0.5000"));
        assert_eq!(a.held, dec("0"));
        assert_eq!(a.total, dec("0.5000"));
        assert!(!a.locked);
    }

    #[test]
    fn withdrawal_insufficient_funds_rejected() {
        let mut eng = Engine::new(8, 8);
        eng.apply(Event::Deposit {
            client: 1,
            tx: 1,
            amount: dec("0.4000"),
        });
        // Fails silently per spec; no state change
        eng.apply(Event::Withdrawal {
            client: 1,
            tx: 2,
            amount: dec("0.5000"),
        });
        let a = get_account(&eng, 1);
        assert_eq!(a.available, dec("0.4000"));
        assert_eq!(a.total, dec("0.4000"));
    }

    #[test]
    fn dispute_and_resolve_round_trip() {
        let mut eng = Engine::new(8, 8);
        eng.apply(Event::Deposit {
            client: 1,
            tx: 10,
            amount: dec("2.0000"),
        });
        eng.apply(Event::Dispute { client: 1, tx: 10 });
        {
            let a = get_account(&eng, 1);
            assert_eq!(a.available, dec("0.0000"));
            assert_eq!(a.held, dec("2.0000"));
            assert_eq!(a.total, dec("2.0000"));
        }
        eng.apply(Event::Resolve { client: 1, tx: 10 });
        let a = get_account(&eng, 1);
        assert_eq!(a.available, dec("2.0000"));
        assert_eq!(a.held, dec("0.0000"));
        assert_eq!(a.total, dec("2.0000"));
    }

    #[test]
    fn chargeback_locks_and_removes_funds() {
        let mut eng = Engine::new(8, 8);
        eng.apply(Event::Deposit {
            client: 1,
            tx: 100,
            amount: dec("1.5000"),
        });
        eng.apply(Event::Dispute { client: 1, tx: 100 });
        eng.apply(Event::Chargeback { client: 1, tx: 100 });
        let a = get_account(&eng, 1);
        assert_eq!(a.available, dec("0.0000"));
        assert_eq!(a.held, dec("0.0000"));
        assert_eq!(a.total, dec("0.0000"));
        assert!(a.locked);
    }

    proptest! {
        #[test]
        fn deposit_preserves_totals_for_positive_amounts(v in 1i64..=1_000_000i64) {
            let mut eng = Engine::new(8, 8);
            let amount = rust_decimal::Decimal::from_i128_with_scale(v as i128, 4);
            eng.apply(Event::Deposit { client: 7, tx: 42, amount });
            let a = get_account(&eng, 7);
            prop_assert_eq!(a.available, amount);
            prop_assert_eq!(a.held, rust_decimal::Decimal::ZERO);
            prop_assert_eq!(a.total, amount);
            prop_assert!(!a.locked);
        }
    }
}
