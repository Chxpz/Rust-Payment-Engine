use std::fs::File;
use std::str::FromStr;

use csv::{ReaderBuilder, Trim, Writer, WriterBuilder};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::engine::{Engine, Event};
use crate::errors::EngineError;
use crate::model::Account;

#[derive(Deserialize)]
pub struct RawRow {
    #[serde(rename = "type")]
    pub r#type: String,
    pub client: u16,
    pub tx: u32,
    pub amount: Option<String>,
}

#[derive(Serialize)]
struct AccountRow {
    client: u16,
    available: String,
    held: String,
    total: String,
    locked: bool,
}

fn parse_decimal4(s: &str) -> Result<Decimal, EngineError> {
    let mut d = Decimal::from_str(s).map_err(|e| EngineError::ParseDecimal(e.to_string()))?;
    if d.is_sign_negative() {
        return Err(EngineError::InvalidRow(
            "negative amount not allowed".into(),
        ));
    }
    if d.scale() > 4 {
        return Err(EngineError::InvalidRow(
            "amount has more than 4 decimal places".into(),
        ));
    }
    if d.scale() < 4 {
        d.rescale(4);
    }
    Ok(d)
}

fn fmt4(d: Decimal) -> String {
    format!("{:.4}", d)
}

pub fn process_csv(path: &str, engine: &mut Engine, strict: bool) -> Result<(), EngineError> {
    let file = File::open(path)?;
    let mut rdr = ReaderBuilder::new()
        .trim(Trim::All)
        .flexible(true)
        .from_reader(file);

    for (idx, row) in rdr.deserialize::<RawRow>().enumerate() {
        let line_no = idx + 1; // data rows counting from 1
        let raw = match row {
            Ok(r) => r,
            Err(e) => {
                if strict {
                    return Err(EngineError::Csv(e));
                } else {
                    eprintln!("parse error at line {line_no}: {e}");
                    continue;
                }
            }
        };

        let kind = raw.r#type.to_ascii_lowercase();
        let event = match kind.as_str() {
            "deposit" => {
                let Some(s) = raw.amount.as_deref() else {
                    if strict {
                        return Err(EngineError::InvalidRow(format!(
                            "line {line_no}: deposit missing amount"
                        )));
                    } else {
                        eprintln!("line {line_no}: deposit missing amount");
                        continue;
                    }
                };
                let amount = match parse_decimal4(s) {
                    Ok(a) => a,
                    Err(e) => {
                        if strict {
                            return Err(e);
                        } else {
                            eprintln!("line {line_no}: invalid amount: {s}");
                            continue;
                        }
                    }
                };
                Event::Deposit {
                    client: raw.client,
                    tx: raw.tx,
                    amount,
                }
            }
            "withdrawal" => {
                let Some(s) = raw.amount.as_deref() else {
                    if strict {
                        return Err(EngineError::InvalidRow(format!(
                            "line {line_no}: withdrawal missing amount"
                        )));
                    } else {
                        eprintln!("line {line_no}: withdrawal missing amount");
                        continue;
                    }
                };
                let amount = match parse_decimal4(s) {
                    Ok(a) => a,
                    Err(e) => {
                        if strict {
                            return Err(e);
                        } else {
                            eprintln!("line {line_no}: invalid amount: {s}");
                            continue;
                        }
                    }
                };
                Event::Withdrawal {
                    client: raw.client,
                    tx: raw.tx,
                    amount,
                }
            }
            "dispute" => Event::Dispute {
                client: raw.client,
                tx: raw.tx,
            },
            "resolve" => Event::Resolve {
                client: raw.client,
                tx: raw.tx,
            },
            "chargeback" => Event::Chargeback {
                client: raw.client,
                tx: raw.tx,
            },
            _ => {
                if strict {
                    return Err(EngineError::InvalidRow(format!(
                        "line {line_no}: unknown type '{}'",
                        raw.r#type
                    )));
                } else {
                    eprintln!("line {line_no}: unknown type '{}'", raw.r#type);
                    continue;
                }
            }
        };

        // Apply to engine (domain mismatches are treated as no-ops by the engine)
        engine.apply(event);
    }

    Ok(())
}

pub fn write_accounts_to_stdout(engine: &Engine) -> Result<(), EngineError> {
    let stdout = std::io::stdout();
    let handle = stdout.lock();
    let mut wtr: Writer<_> = WriterBuilder::new().has_headers(false).from_writer(handle);
    // Header then rows
    wtr.write_record(["client", "available", "held", "total", "locked"])?;
    for account in engine.accounts() {
        let row = to_row(account);
        wtr.serialize(row)?;
    }
    wtr.flush()?;
    Ok(())
}

fn to_row(a: &Account) -> AccountRow {
    AccountRow {
        client: a.client_id,
        available: fmt4(a.available),
        held: fmt4(a.held),
        total: fmt4(a.total),
        locked: a.locked,
    }
}
