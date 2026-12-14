//! Core row types. `RawRow` is the verbatim CSV record; `TxRow` adds the
//! derived columns the pipeline attaches (category, refund matching,
//! exception flags). Field semantics mirror the Python pipeline exactly.

use chrono::{NaiveDate, NaiveDateTime};

/// One raw row of a Revolut "Excel CSV" statement export.
#[derive(Debug, Clone, PartialEq)]
pub struct RawRow {
    pub kind: String,       // CSV `Type`
    pub product: String,    // CSV `Product`
    pub started_at: NaiveDateTime,
    pub completed_at: NaiveDateTime,
    pub description: String,
    pub amount: f64,        // signed; negative = money out
    pub fee: f64,           // real cost even when Amount is 0 (plan fees, DIRT)
    pub currency: String,
    pub state: String,      // COMPLETED / REVERTED / …
    pub balance: f64,
}

/// A classified transaction with refund-matching and exception annotations.
#[derive(Debug, Clone)]
pub struct TxRow {
    pub raw: RawRow,
    /// Category from the rule engine (`categories.yaml`).
    pub category: String,
    /// One-off flag from `exceptions.yaml`, if matched.
    pub exception_reason: Option<String>,
    /// On Card Refund rows: date of the matched originating charge.
    pub matched_charge_date: Option<NaiveDate>,
    /// On Card Payment rows: date of the matched refund.
    pub matched_refund_date: Option<NaiveDate>,
}

impl TxRow {
    /// Signed spend: positive = cost. `Spend = -Amount + Fee`, so
    /// positive-amount rows in spend categories (refunds, housemate share)
    /// offset the category total.
    pub fn spend(&self) -> f64 {
        -self.raw.amount + self.raw.fee
    }

    /// "YYYY-MM" of the Completed Date.
    pub fn month(&self) -> String {
        self.raw.completed_at.format("%Y-%m").to_string()
    }
}

/// Categories that are neither spend nor income — internal passthrough.
pub const NON_CASH_CATEGORIES: [&str; 2] = ["Internal Transfer", "Interest / Savings"];
/// Real income categories for the top-line income figure.
pub const INCOME_CATEGORIES: [&str; 2] = ["Salary", "Other Income"];

pub fn is_non_cash(category: &str) -> bool {
    NON_CASH_CATEGORIES.contains(&category)
}

pub fn is_income(category: &str) -> bool {
    INCOME_CATEGORIES.contains(&category)
}
