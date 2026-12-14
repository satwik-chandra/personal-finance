//! Refund matching (exact |Amount| LIFO on same merchant key) and one-off
//! exception tagging — both annotate classified rows, order preserved.

use crate::config::ExceptionRule;
use crate::stats::normalise_merchant;
use crate::types::TxRow;

/// Match Card Refund rows to their originating Card Payment.
///
/// Rule: exact |Amount| match on the same normalised merchant, charge dated
/// on or before the refund, charge not already matched. Most recent
/// candidate wins (LIFO). Partial refunds stay unmatched — their signed
/// spend still nets at the category level.
pub fn match_refunds(rows: &mut Vec<TxRow>) {
    // Refunds in Completed-Date order; candidates evaluated oldest-first so
    // later refunds can claim charges freed earlier refunds didn't take.
    let mut refund_idx: Vec<usize> = (0..rows.len())
        .filter(|&i| rows[i].raw.kind == "Card Refund")
        .collect();
    refund_idx.sort_by(|&a, &b| {
        rows[a]
            .raw
            .completed_at
            .cmp(&rows[b].raw.completed_at)
    });

    for r_idx in refund_idx {
        let r_amount = rows[r_idx].raw.amount;
        let r_date = rows[r_idx].raw.completed_at;
        let r_key = normalise_merchant(&rows[r_idx].raw.description);

        let mut best: Option<usize> = None;
        for (i, row) in rows.iter().enumerate() {
            if row.raw.kind != "Card Payment"
                || row.matched_refund_date.is_some()
                || normalise_merchant(&row.raw.description) != r_key
                || row.raw.completed_at > r_date
                || (row.raw.amount + r_amount).abs() >= 0.01
            {
                continue;
            }
            match best {
                Some(b) if rows[b].raw.completed_at >= row.raw.completed_at => {}
                _ => best = Some(i),
            }
        }
        if let Some(c_idx) = best {
            rows[c_idx].matched_refund_date = Some(r_date.date());
            rows[r_idx].matched_charge_date = Some(rows[c_idx].raw.completed_at.date());
        }
    }
}

/// Tag one-off exceptions (`exceptions.yaml`); first matching rule wins.
pub fn tag_exceptions(rows: &mut [TxRow], exceptions: &[ExceptionRule]) {
    for row in rows.iter_mut() {
        let desc = row.raw.description.to_lowercase();
        let date_str = row.raw.completed_at.format("%Y-%m-%d").to_string();
        let amount = row.raw.amount;
        for exc in exceptions {
            if !desc.contains(&exc.desc_contains.to_lowercase()) {
                continue;
            }
            if let Some(d) = &exc.date {
                if d != &date_str {
                    continue;
                }
            }
            if let Some((lo, hi)) = &exc.date_range {
                if !(lo <= &date_str && &date_str <= hi) {
                    continue;
                }
            }
            if let Some(a) = exc.amount {
                if (amount - a).abs() > 0.01 {
                    continue;
                }
            }
            if let Some(m) = exc.min_abs_amount {
                if amount.abs() < m {
                    continue;
                }
            }
            row.exception_reason = Some(exc.reason.clone());
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::RawRow;
    use chrono::{NaiveDate, NaiveDateTime};

    fn tx(kind: &str, desc: &str, amount: f64, date: NaiveDateTime) -> TxRow {
        TxRow {
            raw: RawRow {
                kind: kind.to_string(),
                product: "Current".into(),
                started_at: date,
                completed_at: date,
                description: desc.to_string(),
                amount,
                fee: 0.0,
                currency: "EUR".into(),
                state: "COMPLETED".into(),
                balance: 0.0,
            },
            category: "Shopping".into(),
            exception_reason: None,
            matched_charge_date: None,
            matched_refund_date: None,
        }
    }

    fn dt(day: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 1, day)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
    }

    #[test]
    fn refunds_match_exact_lifo() {
        let mut rows = vec![
            tx("Card Payment", "Zara Dublin", -50.0, dt(1)),
            tx("Card Payment", "Zara Dublin", -50.0, dt(5)),
            tx("Card Refund", "Zara Dublin", 50.0, dt(10)),
        ];
        match_refunds(&mut rows);
        // LIFO: the most recent unmatched charge (Jan 5) is matched.
        assert!(rows[1].matched_refund_date.is_some());
        assert!(rows[0].matched_refund_date.is_none());
        assert_eq!(rows[2].matched_charge_date, Some(dt(5).date()));
        // Partial refund of a different amount stays unmatched.
        let mut rows2 = vec![
            tx("Card Payment", "Zara Dublin", -50.0, dt(1)),
            tx("Card Refund", "Zara Dublin", 25.0, dt(10)),
        ];
        match_refunds(&mut rows2);
        assert!(rows2[0].matched_refund_date.is_none());
        assert!(rows2[1].matched_charge_date.is_none());
    }
}
