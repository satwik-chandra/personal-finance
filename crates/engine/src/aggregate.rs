//! Aggregate: cash-flow split, signed spend, income, balances, category
//! totals — the base layer every dashboard figure derives from.

use std::collections::BTreeMap;

use crate::types::{is_income, is_non_cash, TxRow};

#[derive(Debug, Default)]
pub struct Aggregates {
    pub total_income: f64,
    pub total_expense: f64,
    /// Latest balance per product, ordered by each product's last
    /// transaction date (pandas groupby.tail(1) order; verified against
    /// the golden data: Savings → Current → Deposit).
    pub latest_balance: Vec<(String, f64)>,
    pub total_balance: f64,
    /// Category → signed spend total, sorted descending by amount.
    pub category_totals: Vec<(String, f64)>,
}

pub fn aggregate(rows: &[TxRow]) -> Aggregates {
    let mut total_income = 0.0;
    let mut total_expense = 0.0;
    let mut category_sum: BTreeMap<String, f64> = BTreeMap::new();

    // (product → last datetime + balance), then order products by that
    // datetime — pandas groupby.tail(1) order (verified against golden:
    // Savings Jul 2 → Current Jul 27 → Deposit Jul 28).
    let mut last_seen: Vec<(String, chrono::NaiveDateTime, f64)> = Vec::new();
    for row in rows {
        if let Some(slot) = last_seen.iter_mut().find(|(p, _, _)| *p == row.raw.product) {
            if row.raw.completed_at >= slot.1 {
                slot.1 = row.raw.completed_at;
                slot.2 = row.raw.balance;
            }
        } else {
            last_seen.push((
                row.raw.product.clone(),
                row.raw.completed_at,
                row.raw.balance,
            ));
        }
    }
    last_seen.sort_by(|a, b| a.1.cmp(&b.1));
    let latest_balance: Vec<(String, f64)> =
        last_seen.into_iter().map(|(p, _, bal)| (p, bal)).collect();

    for row in rows {
        if is_non_cash(&row.category) {
            continue;
        }
        if is_income(&row.category) {
            if row.raw.amount > 0.0 {
                total_income += row.raw.amount;
            }
            continue;
        }
        let spend = row.spend();
        total_expense += spend;
        *category_sum.entry(row.category.clone()).or_insert(0.0) += spend;
    }
    let total_balance = crate::stats::sum_f64(latest_balance.iter().map(|(_, v)| *v));
    let mut category_totals: Vec<(String, f64)> = category_sum.into_iter().collect();
    category_totals.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    Aggregates {
        total_income,
        total_expense,
        latest_balance,
        total_balance,
        category_totals,
    }
}
