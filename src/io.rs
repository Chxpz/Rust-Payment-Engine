use std::fs::File;
use std::str::FromStr;

use csv::{ReaderBuilder, Trim, Writer, WriterBuilder};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::engine::{Engine, Event};
use crate::errors::EngineError;
use crate::model::Account;

// Raw CSV row before domain parsing. We keep all fields as strings so we can
// validate and normalize the decimal amount ourselves.
#[derive(Deserialize)]
pub struct RawRow {
    #[serde(rename = "type")]
    pub r#type: String,
    pub client: u16,
    pub tx: u32,
    pub amount: Option<String>,
}

// Final output row written to stdout after engine processing.
#[derive(Serialize)]
struct AccountRow {
    client: u16,
    available: String,
    held: String,
    total: String,
    locked: bool,
}

// rust_decimal supports up to 28 total coefficient digits.
// When enforcing a 4‑decimal fixed scale, that leaves 24 integer digits.
const MAX_COEFF_DIGITS: usize = 28;
const SCALE4_DIGITS: usize = 4;
const MAX_INT_DIGITS: usize = MAX_COEFF_DIGITS - SCALE4_DIGITS;

// --------------------------------------------------------------
// normalize_decimal_str_4
// --------------------------------------------------------------
// Normalizes an input decimal string by:
// - rejecting negative values
// - stripping leading '+'
// - validating that all numeric characters are digits
// - truncating the integer side to fit 28-digit coefficient limits
// - truncating the fractional side to at most 4 digits
//--------------------------------------------------------------
fn normalize_decimal_str_4(s: &str) -> Result<String, EngineError> {
    let s = s.trim();
    if s.is_empty() {
        return Err(EngineError::InvalidRow("amount is empty".into()));
    }

    if s.starts_with('-') {
        return Err(EngineError::InvalidRow(
            "negative amount not allowed".into(),
        ));
    }

    let s = s.strip_prefix('+').unwrap_or(s);

    let (int_part, frac_part) = match s.split_once('.') {
        Some((i, f)) => (i, f),
        None => (s, ""),
    };

    if !int_part.chars().all(|c| c.is_ascii_digit())
        || !frac_part.chars().all(|c| c.is_ascii_digit())
    {
        return Err(EngineError::ParseDecimal(
            "invalid decimal: non-digit characters".into(),
        ));
    }

    let mut int_digits = int_part.trim_start_matches('0').to_string();
    if int_digits.is_empty() {
        int_digits.push('0'); // valor zero
    }

    if int_digits.len() > MAX_INT_DIGITS {
        int_digits.truncate(MAX_INT_DIGITS);
    }

    let mut frac_digits = frac_part.to_string();
    if frac_digits.len() > SCALE4_DIGITS {
        frac_digits.truncate(SCALE4_DIGITS);
    }

    let mut out = String::new();
    out.push_str(&int_digits);
    if !frac_digits.is_empty() {
        out.push('.');
        out.push_str(&frac_digits);
    }

    Ok(out)
}

fn parse_decimal4(s: &str) -> Result<Decimal, EngineError> {
    let normalized = normalize_decimal_str_4(s)?;
    let mut d =
        Decimal::from_str(&normalized).map_err(|e| EngineError::ParseDecimal(e.to_string()))?;


    if d.is_sign_negative() {
        return Err(EngineError::InvalidRow(
            "negative amount not allowed".into(),
        ));
    }

    if d.scale() > 4 {
        d = d.trunc_with_scale(4);
    } else if d.scale() < 4 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_parse_decimal4() {
        let d = parse_decimal4("123.4567").unwrap();
        assert_eq!(d, Decimal::from_str("123.4567").unwrap());
    }

    #[test]
    fn test_parse_decimal4_truncate_decimals() {
        let d = parse_decimal4("123.45678").unwrap();
        assert_eq!(d, Decimal::from_str("123.4567").unwrap());
    }

    #[test]
    fn test_parse_decimal4_negative() {
        let result = parse_decimal4("-123.4567");
        assert!(result.is_err());
        assert_eq!(
            result.unwrap_err().to_string(),
            "invalid row: negative amount not allowed"
        );
    }

    #[test]
    fn test_parse_decimal4_less_than_4_decimal_places() {
        let d = parse_decimal4("123.456").unwrap();
        assert_eq!(d, Decimal::from_str("123.4560").unwrap());
    }

    proptest! {
        #[test]
        fn test_parse_decimal4_prop_safe(
            s in "[0-9]{1,24}\\.[0-9]{4}"  // 24 = MAX_INT_DIGITS
        ) {
            let d = parse_decimal4(&s).unwrap();
            let expected = Decimal::from_str(&s).unwrap();

            prop_assert_eq!(d, expected);
            prop_assert!(!d.is_sign_negative());
            prop_assert_eq!(d.scale(), 4);
        }

        #[test]
        fn test_parse_decimal4_prop_large(
            int_len in 1usize..200,
            frac in "[0-9]{4}"
        ) {
            let int_part = "1".repeat(int_len);
            let s = format!("{int_part}.{frac}");

            let d = parse_decimal4(&s).unwrap();

            prop_assert!(!d.is_sign_negative());
            prop_assert_eq!(d.scale(), 4);

            let coeff_str = d.to_string().replace('.', "").trim_start_matches('-').to_string();
            let coeff_digits = coeff_str.chars().filter(|c| c.is_ascii_digit()).count();
            prop_assert!(coeff_digits <= MAX_COEFF_DIGITS);
        }
    }
}

