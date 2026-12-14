//! CSV loading and multi-statement merge with exact-row dedup.

use std::collections::HashSet;
use std::path::Path;

use chrono::NaiveDateTime;

use crate::types::RawRow;

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("csv: {0}")]
    Csv(#[from] csv::Error),
    #[error("statement is missing column {column:?}")]
    MissingColumn { column: String },
    #[error("row {row}: expected {expected} fields, got {got}")]
    ShortRow { row: usize, expected: usize, got: usize },
    #[error("row {row}: column {column:?} is not a number: {value:?}")]
    BadNumber { row: usize, column: String, value: String },
    #[error("row {row}: column {column:?} is not a timestamp: {value:?}")]
    BadDateTime { row: usize, column: String, value: String },
}

fn parse_dt(raw: &str) -> Option<NaiveDateTime> {
    if raw.is_empty() {
        return None;
    }
    if let Ok(dt) = NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S") {
        return Some(dt);
    }
    chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
}

fn parse_num(raw: &str) -> Option<f64> {
    if raw.is_empty() {
        // pandas reads "" as NaN; Revolut only emits empty Balance on rows
        // that clean drops (REVERTED), so 0.0 is equivalent end-to-end.
        return Some(0.0);
    }
    raw.parse::<f64>().ok()
}

/// malformed numbers/dates; per-row semantics (state, currency) are NOT
/// filtered here — that is the clean stage.
pub fn load_rows(path: &Path) -> Result<Vec<RawRow>, LoadError> {
    let mut reader = csv::ReaderBuilder::new().flexible(false).from_path(path)?;

    let raw_headers = reader.headers()?.clone();
    // Strip a UTF-8 BOM from the first header if the export carries one.
    let headers: Vec<String> = raw_headers
        .iter()
        .enumerate()
        .map(|(i, h)| {
            if i == 0 {
                h.strip_prefix('\u{feff}').unwrap_or(h).to_string()
            } else {
                h.to_string()
            }
        })
        .collect();

    let index_of = |name: &str| -> Result<usize, LoadError> {
        headers
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| LoadError::MissingColumn { column: name.to_string() })
    };

    let (i_type, i_product) = (index_of("Type")?, index_of("Product")?);
    let (i_started, i_completed) = (index_of("Started Date")?, index_of("Completed Date")?);
    let (i_desc, i_amount) = (index_of("Description")?, index_of("Amount")?);
    let (i_fee, i_currency) = (index_of("Fee")?, index_of("Currency")?);
    let (i_state, i_balance) = (index_of("State")?, index_of("Balance")?);
    let mut rows = Vec::new();
    let mut skipped_no_date = 0usize;
    for (idx, result) in reader.records().enumerate() {
        let record = result?;
        let row_no = idx + 2; // 1-based + header row, for human-facing errors

        let text = |idx: usize| -> Result<String, LoadError> {
            record
                .get(idx)
                .map(str::to_string)
                .ok_or_else(|| LoadError::ShortRow {
                    row: row_no,
                    expected: headers.len(),
                    got: record.len(),
                })
        };
        let num = |idx: usize, column: &str| -> Result<f64, LoadError> {
            let raw = record.get(idx).ok_or_else(|| LoadError::ShortRow {
                row: row_no,
                expected: headers.len(),
                got: record.len(),
            })?;
            parse_num(raw).ok_or_else(|| LoadError::BadNumber {
                row: row_no,
                column: column.to_string(),
                value: raw.to_string(),
            })
        };
        let dt = |idx: usize, column: &str| -> Result<NaiveDateTime, LoadError> {
            let raw = record.get(idx).ok_or_else(|| LoadError::ShortRow {
                row: row_no,
                expected: headers.len(),
                got: record.len(),
            })?;
            parse_dt(raw).ok_or_else(|| LoadError::BadDateTime {
                row: row_no,
                column: column.to_string(),
                value: raw.to_string(),
            })
        };

        // Rows with no Completed Date: pandas yields NaT and `clean` drops
        // them when non-COMPLETED (the only case Revolut emits). Skip those
        // here; a COMPLETED row without a date is a data problem we refuse
        // to silently mangle (Python would produce a "NaT" month key).
        let state = text(i_state)?;
        let currency = text(i_currency)?;
        let completed_raw = text(i_completed)?;
        if completed_raw.is_empty() {
            if state != "COMPLETED" {
                skipped_no_date += 1;
                continue;
            }
            return Err(LoadError::BadDateTime {
                row: row_no,
                column: "Completed Date".to_string(),
                value: String::new(),
            });
        }

        rows.push(RawRow {
            kind: text(i_type)?,
            product: text(i_product)?,
            started_at: dt(i_started, "Started Date")?,
            completed_at: dt(i_completed, "Completed Date")?,
            description: text(i_desc)?,
            amount: num(i_amount, "Amount")?,
            fee: num(i_fee, "Fee")?,
            currency,
            state,
            balance: num(i_balance, "Balance")?,
        });
    }
    if skipped_no_date > 0 {
        eprintln!(
            "[load] skipped {skipped_no_date} row(s) with no Completed Date (non-COMPLETED)."
        );
    }
    Ok(rows)
}

/// Merge statements: concatenate and drop exact duplicate rows (all fields),
/// because Revolut re-exports repeat earlier rows.
pub fn merge_dedup(batches: Vec<Vec<RawRow>>) -> Vec<RawRow> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for row in batches.into_iter().flatten() {
        let key = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            row.kind,
            row.product,
            row.started_at,
            row.completed_at,
            row.description,
            row.amount,
            row.fee,
            row.currency,
            row.state,
            row.balance
        );
        if seen.insert(key) {
            out.push(row);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    #[test]
    fn loads_rows_verbatim_including_quoted_descriptions() {
        let rows = load_rows(&fixture("mini.csv")).expect("mini.csv must load");
        assert_eq!(rows.len(), 4);

        assert_eq!(rows[0].kind, "Card Payment");
        assert_eq!(rows[0].description, "Domino's pizza");
        assert_eq!(rows[0].amount, -28.49);
        assert_eq!(rows[0].fee, 0.0);
        assert_eq!(
            rows[0].completed_at,
            NaiveDateTime::parse_from_str("2026-01-06 12:22:02", "%Y-%m-%d %H:%M:%S").unwrap()
        );

        // Fee is a real cost even when Amount is 0 (Metal plan fee).
        assert_eq!(rows[1].kind, "Charge");
        assert_eq!(rows[1].amount, 0.0);
        assert_eq!(rows[1].fee, 15.99);

        // Quoted description with apostrophes and a comma survives intact.
        assert!(rows[2]
            .description
            .starts_with("Net Interest Paid to 'Instant Access Savings'"));
        assert_eq!(rows[2].product, "Deposit");

        // Non-COMPLETED rows load too — filtering belongs to the clean stage.
        assert_eq!(rows[3].state, "REVERTED");
    }

    #[test]
    fn missing_column_fails_fast() {
        let err = load_rows(&fixture("bad_schema.csv")).unwrap_err();
        assert!(
            matches!(err, LoadError::MissingColumn { ref column } if column == "Completed Date"),
            "unexpected error: {err:?}"
        );
    }

    #[test]
    fn merge_dedups_exact_rows() {
        let a = load_rows(&fixture("mini.csv")).unwrap();
        let mut b = load_rows(&fixture("mini.csv")).unwrap();
        b.pop(); // one row fewer in the second batch
        let merged = merge_dedup(vec![a, b]);
        assert_eq!(merged.len(), 4, "exact duplicates collapse");
    }
}
