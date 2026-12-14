//! Recurring-merchant detection: normalised merchant keys, ≥3 distinct
//! months, cadence bins with CV ≤ 0.40, price-change flag at +15%.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::stats::{mean, median, normalise_merchant, pstdev, py_round};
use crate::types::TxRow;

#[derive(Debug, Clone, Serialize)]
pub struct Recurring {
    pub merchant: String,
    pub merchant_key: String,
    pub category: String,
    pub cadence: String,
    pub cadence_median_days: f64,
    pub typical_amount: f64,
    pub mean_amount: f64,
    pub latest_amount: f64,
    pub occurrence_count: usize,
    pub distinct_months: usize,
    pub first_seen: String,
    pub last_seen: String,
    pub months_active: Vec<String>,
    pub flagged: bool,
    pub reasons: Vec<String>,
}

/// (cadence_label, median_interval_days); None, None when unstable/short.
fn detect_cadence(dates: &[chrono::NaiveDateTime]) -> (Option<String>, Option<f64>) {
    if dates.len() < 2 {
        return (None, None);
    }
    let intervals: Vec<i64> = dates
        .windows(2)
        .map(|w| (w[1] - w[0]).num_days())
        .filter(|&d| d > 0)
        .collect();
    if intervals.is_empty() {
        return (None, None);
    }
    // NOTE: Python filters d>0 AFTER computing all intervals from the
    // date-sorted list; identical here.
    let med = median(&intervals.iter().map(|&d| d as f64).collect::<Vec<_>>());
    let m = mean(&intervals.iter().map(|&d| d as f64).collect::<Vec<_>>());
    let sd = pstdev(&intervals.iter().map(|&d| d as f64).collect::<Vec<_>>());
    let cv = if m > 0.0 { sd / m } else { 1.0 };
    if cv > 0.40 {
        return (None, Some(med));
    }
    let label = if (5.0..=9.0).contains(&med) {
        Some("weekly".to_string())
    } else if (12.0..=17.0).contains(&med) {
        Some("fortnightly".to_string())
    } else if (24.0..=34.0).contains(&med) {
        Some("monthly".to_string())
    } else if (340.0..=400.0).contains(&med) {
        Some("annual".to_string())
    } else {
        None
    };
    (label, Some(med))
}

/// Identify recurring merchants from spend rows (spend categories only).
pub fn detect_recurring(spend_rows: &[&TxRow]) -> Vec<Recurring> {
    // Group by normalised merchant key, preserving first-seen key order
    let mut groups: BTreeMap<String, Vec<&TxRow>> = BTreeMap::new();
    for tx in spend_rows {
        let key = normalise_merchant(&tx.raw.description);
        groups.entry(key).or_default().push(tx);
    }

    let mut out = Vec::new();
    for (key, mut group) in groups {
        if key.is_empty() {
            continue;
        }
        group.sort_by_key(|t| t.raw.completed_at);

        let mut months: Vec<String> = group.iter().map(|t| t.month()).collect();
        months.sort();
        months.dedup();
        let distinct_months = months.len();
        if distinct_months < 3 {
            continue;
        }

        let dates: Vec<chrono::NaiveDateTime> =
            group.iter().map(|t| t.raw.completed_at).collect();
        let (Some(cadence), Some(med_interval)) = detect_cadence(&dates) else {
            continue;
        };

        let amounts: Vec<f64> = group.iter().map(|t| t.spend()).collect();
        let typical = median(&amounts);
        let mean_amt = mean(&amounts);
        let latest_amt = amounts[amounts.len() - 1];
        let prior = &amounts[..amounts.len() - 1];
        let trailing_med = if prior.is_empty() { typical } else { median(prior) };

        let mut reasons: Vec<String> = Vec::new();
        if trailing_med > 0.0 && latest_amt > 1.15 * trailing_med {
            let pct = (latest_amt / trailing_med - 1.0) * 100.0;
            reasons.push(format!(
                "Latest amount €{:.2} is +{:.1}% above trailing median €{:.2}",
                latest_amt, pct, trailing_med
            ));
        }

        // Mode of Description / Category: most frequent, ties → smallest
        // (pandas Series.mode() sorts, then iloc[0] — equivalent to the
        // lexicographically smallest among the most frequent).
        let mode_of = |get: fn(&TxRow) -> &str| -> String {
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            for t in &group {
                *counts.entry(get(t).to_string()).or_insert(0) += 1;
            }
            counts
                .into_iter()
                .max_by_key(|(s, c)| (*c, std::cmp::Reverse(s.clone())))
                .map(|(s, _)| s)
                .unwrap_or_default()
        };

        out.push(Recurring {
            merchant: mode_of(|t| &t.raw.description),
            merchant_key: key,
            category: mode_of(|t| &t.category),
            cadence,
            cadence_median_days: py_round(med_interval, 1),
            typical_amount: py_round(typical, 2),
            mean_amount: py_round(mean_amt, 2),
            latest_amount: py_round(latest_amt, 2),
            occurrence_count: group.len(),
            distinct_months,
            first_seen: group
                .first()
                .map(|t| t.raw.completed_at.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            last_seen: group
                .last()
                .map(|t| t.raw.completed_at.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            months_active: months,
            flagged: !reasons.is_empty(),
            reasons,
        });
    }
    out.sort_by(|a, b| b.mean_amount.partial_cmp(&a.mean_amount).unwrap_or(std::cmp::Ordering::Equal));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cadence_bins_match_python() {
        use chrono::NaiveDate;
        let d = |day: u32| {
            NaiveDate::from_ymd_opt(2026, 1, day)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap()
        };
        // Weekly-ish: days 1, 8, 15, 22 → intervals 7,7,7 → weekly, med 7
        let (label, med) = detect_cadence(&[d(1), d(8), d(15), d(22)]);
        assert_eq!(label.as_deref(), Some("weekly"));
        assert_eq!(med, Some(7.0));
        // Monthly: Jan 1, Jan 31, Mar 1 → intervals 30, 29 → monthly
        let mar1 = NaiveDate::from_ymd_opt(2026, 3, 1)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let (label, _) = detect_cadence(&[d(1), d(31), mar1]);
        assert_eq!(label.as_deref(), Some("monthly"));
        // Irregular: Jan 1, Jan 2, Feb 10 → intervals 1, 39 → CV > 0.4 → None
        let feb10 = NaiveDate::from_ymd_opt(2026, 2, 10)
            .unwrap()
            .and_hms_opt(0, 0, 0)
            .unwrap();
        let (label, med) = detect_cadence(&[d(1), d(2), feb10]);
        assert_eq!(label, None);
        assert_eq!(med, Some(20.0));
    }
}
