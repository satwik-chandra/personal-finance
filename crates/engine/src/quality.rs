//! Data-quality report and sanity checks — the guardrails the Python
//! pipeline printed on every run, now returned as data.

use crate::types::{TxRow, INCOME_CATEGORIES};

pub const UNCATEGORISED_CATEGORIES: [&str; 2] = ["Other Card Spend", "Other"];
pub const UNCATEGORISED_WARN_THRESHOLD: f64 = 0.05;

/// Compact quality summary lines (mirrors Python's `data_quality_report`).
pub fn data_quality_report(rows: &[TxRow], total_spend: f64, months: &[String]) -> Vec<String> {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "=== DATA QUALITY REPORT ===");
    if !months.is_empty() {
        let _ = writeln!(
            out,
            "  Months covered: {} ({} → {})",
            months.len(),
            months.first().unwrap(),
            months.last().unwrap()
        );
    }
    let _ = writeln!(out, "  Total spend (with Fee): €{total_spend:.2}");

    let unc: Vec<&TxRow> = rows
        .iter()
        .filter(|t| {
            !INCOME_CATEGORIES.contains(&t.category.as_str())
                && !crate::types::is_non_cash(&t.category)
                && UNCATEGORISED_CATEGORIES.contains(&t.category.as_str())
        })
        .collect();
    let unc_total: f64 = crate::stats::sum_f64(unc.iter().map(|t| t.spend()));
    let unc_pct = if total_spend > 0.0 {
        unc_total / total_spend
    } else {
        0.0
    };
    let _ = writeln!(
        out,
        "  Uncategorised spend (Other Card Spend + Other): €{unc_total:.2}  ({:.1}%)",
        unc_pct * 100.0
    );

    if unc_pct > UNCATEGORISED_WARN_THRESHOLD && !unc.is_empty() {
        let _ = writeln!(
            out,
            "  WARNING: uncategorised spend exceeds {:.0}% of total. Add these merchants to categories.yaml — top 15 by €:",
            UNCATEGORISED_WARN_THRESHOLD * 100.0
        );
        let mut by_merchant: std::collections::BTreeMap<&str, (usize, f64)> =
            std::collections::BTreeMap::new();
        for t in &unc {
            let e = by_merchant.entry(t.raw.description.as_str()).or_insert((0, 0.0));
            e.0 += 1;
            e.1 += t.spend();
        }
        let mut lines: Vec<(usize, f64, &str)> = by_merchant
            .into_iter()
            .map(|(d, (n, tot))| (n, tot, d))
            .collect();
        lines.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        for (n, tot, desc) in lines.into_iter().take(15) {
            let _ = writeln!(out, "    €{tot:>8.2}  n={n:>2}  {desc}");
        }
    }
    out.lines().map(str::to_string).collect()
}

/// Every invariant must hold within €0.01 (mirrors Python's run_sanity_checks).
pub fn sanity_checks(dashboard: &serde_json::Value, total_expense: f64, total_income: f64) -> Result<(), String> {
    use std::fmt::Write as _;
    let mut errors = String::new();
    let tol = 0.01;

    let mut per_month_expense = 0.0;
    let mut per_month_income = 0.0;
    if let Some(months) = dashboard["months"].as_object() {
        for m in months.values() {
            per_month_expense += m["expenses"].as_f64().unwrap_or(0.0);
            per_month_income += m["income"].as_f64().unwrap_or(0.0);
        }
    }
    if (per_month_expense - total_expense).abs() > tol {
        let _ = writeln!(errors, "sum(monthly.expenses) == total_expense: {per_month_expense:.2} vs {total_expense:.2}");
    }
    if (per_month_income - total_income).abs() > tol {
        let _ = writeln!(errors, "sum(monthly.income) == total_income: {per_month_income:.2} vs {total_income:.2}");
    }
    if let Some(months) = dashboard["months"].as_object() {
        for (mk, m) in months {
            let cat_sum: f64 = m["categories"]
                .as_array()
                .map(|a| crate::stats::sum_f64(a.iter().map(|c| c["amount"].as_f64().unwrap_or(0.0))))
                .unwrap_or(0.0);
            let expenses = m["expenses"].as_f64().unwrap_or(0.0);
            if (cat_sum - expenses).abs() > tol {
                let _ = writeln!(errors, "{mk}: sum(categories) == expenses: {cat_sum:.2} vs {expenses:.2}");
            }
            let r_o = m["recurring_total"].as_f64().unwrap_or(0.0)
                + m["one_off_total"].as_f64().unwrap_or(0.0);
            if (r_o - expenses).abs() > tol {
                let _ = writeln!(errors, "{mk}: recurring+one_off == expenses: {r_o:.2} vs {expenses:.2}");
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}
