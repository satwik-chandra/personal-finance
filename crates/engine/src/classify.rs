//! Classification rule engine + clean stage (categories.yaml, first-match-wins).

use crate::config::{Action, Config, When};
use crate::types::{RawRow, TxRow};

/// Clean: keep only settled EUR rows.
pub fn clean(rows: Vec<RawRow>) -> Vec<RawRow> {
    rows.into_iter()
        .filter(|r| r.state == "COMPLETED" && r.currency == "EUR")
        .collect()
}

/// Incoming flatmate transfers smaller than this are not rent shares (bill
/// splits, repayments) and are filed as Personal Transfer instead.
pub const RENT_SHARE_MIN: f64 = 200.0;

/// Pair flatmate rent shares with rent payments, one share per payment.
///
/// A share may arrive up to 10 days BEFORE the rent it covers (sent just
/// ahead of the 1st) or up to 35 days AFTER (rent on the 1st, share around
/// the 25th, sometimes into the next month). Shares are taken in date order
/// and each goes to the earliest rent payment in that window that has no
/// share yet, so an early or late transfer never leaves one month with two
/// shares and the next with none.
///
/// `gross` and `shares` are dates; returns, for each share in input order,
/// the index into `gross` it pairs with (None = orphan).
pub fn pair_rent_shares(gross: &[chrono::NaiveDate], shares: &[chrono::NaiveDate]) -> Vec<Option<usize>> {
    let mut gross_order: Vec<usize> = (0..gross.len()).collect();
    gross_order.sort_by_key(|&i| gross[i]);
    let mut share_order: Vec<usize> = (0..shares.len()).collect();
    share_order.sort_by_key(|&i| shares[i]);
    let mut used = vec![false; gross.len()];
    let mut out = vec![None; shares.len()];
    for si in share_order {
        let day = shares[si];
        let pick = gross_order.iter().copied().find(|&gi| {
            let lag = day.signed_duration_since(gross[gi]).num_days();
            !used[gi] && (-10..=35).contains(&lag)
        });
        if let Some(gi) = pick {
            used[gi] = true;
            out[si] = Some(gi);
        }
    }
    out
}

/// Tidy flatmate transfers that the rules filed as Rent:
/// - small incoming amounts (below `RENT_SHARE_MIN`) → Personal Transfer;
/// - shares with no rent payment to pair with (see `pair_rent_shares`) were
///   passthrough for rent paid elsewhere → Internal Transfer (excluded from
///   cash flow).
pub fn align_rent(rows: &mut [TxRow]) {
    for t in rows.iter_mut() {
        if t.category == "Rent" && t.raw.amount > 0.0 && t.raw.amount < RENT_SHARE_MIN {
            t.category = "Personal Transfer".to_string();
        }
    }
    let gross: Vec<chrono::NaiveDate> = rows
        .iter()
        .filter(|t| t.category == "Rent" && t.raw.amount < 0.0)
        .map(|t| t.raw.completed_at.date())
        .collect();
    let share_idx: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, t)| t.category == "Rent" && t.raw.amount > 0.0)
        .map(|(i, _)| i)
        .collect();
    let share_dates: Vec<chrono::NaiveDate> =
        share_idx.iter().map(|&i| rows[i].raw.completed_at.date()).collect();
    let pairs = pair_rent_shares(&gross, &share_dates);
    for (k, &i) in share_idx.iter().enumerate() {
        if pairs[k].is_none() {
            rows[i].category = "Internal Transfer".to_string();
        }
    }
}

fn when_matches(when: &When, desc: &str, row_type: &str, keywords: &[String]) -> bool {
    if let Some(t) = &when.type_eq {
        if row_type != t {
            return false;
        }
    }
    if let Some(list) = &when.type_in {
        if !list.iter().any(|t| t == row_type) {
            return false;
        }
    }
    if let Some(s) = &when.desc_contains {
        if !desc.contains(&s.to_lowercase()) {
            return false;
        }
    }
    if let Some(list) = &when.desc_contains_all {
        if !list.iter().all(|s| desc.contains(&s.to_lowercase())) {
            return false;
        }
    }
    if let Some(list_name) = &when.desc_contains_any_of_list {
        let kws: Vec<&String> = if list_name == "internal_keywords" {
            keywords.iter().collect()
        } else {
            Vec::new()
        };
        if !kws.iter().any(|k| desc.contains(k.as_str())) {
            return false;
        }
    }
    true
}

/// Classify one row: rules top-to-bottom, first match wins; merchant lookup
/// iterates `merchants` in YAML order; default category otherwise.
pub fn classify_row(config: &Config, row: &RawRow) -> String {
    let desc = row.description.to_lowercase();
    for rule in &config.rules {
        if !when_matches(&rule.when, &desc, &row.kind, &config.internal_keywords) {
            continue;
        }
        return match &rule.action {
            Action::Category(cat) => cat.clone(),
            Action::MerchantLookup { fallback } => {
                for (key, cat) in &config.merchants {
                    // `=name` matches the whole description exactly;
                    // any other key is a substring match.
                    let hit = match key.strip_prefix('=') {
                        Some(exact) => desc.trim() == exact,
                        None => desc.contains(key.as_str()),
                    };
                    if hit {
                        return cat.clone();
                    }
                }
                fallback.clone()
            }
        };
    }
    config.default_category.clone()
}

/// Attach categories to every cleaned row.
pub fn classify(config: &Config, rows: Vec<RawRow>) -> Vec<TxRow> {
    rows.into_iter()
        .map(|raw| {
            let category = classify_row(config, &raw);
            TxRow {
                raw,
                category,
                exception_reason: None,
                matched_charge_date: None,
                matched_refund_date: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::load_config;
    use std::path::PathBuf;

    fn cfg() -> Config {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../categories.example.yaml");
        load_config(&path).expect("categories.example.yaml must load")
    }

    fn row(kind: &str, desc: &str) -> RawRow {
        RawRow {
            kind: kind.to_string(),
            product: "Current".to_string(),
            started_at: chrono::NaiveDate::from_ymd_opt(2026, 1, 1)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
            completed_at: chrono::NaiveDate::from_ymd_opt(2026, 1, 2)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
            description: desc.to_string(),
            amount: -10.0,
            fee: 0.0,
            currency: "EUR".to_string(),
            state: "COMPLETED".to_string(),
            balance: 0.0,
        }
    }

    #[test]
    fn rent_shares_pair_one_to_one() {
        let d = |m: u32, day: u32| chrono::NaiveDate::from_ymd_opt(2026, m, day).unwrap();
        // Rent on 1 Sep, 1 Oct, 2 Nov, 1 Dec; shares on 25 Aug (orphan:
        // before any rent here), 29 Sep (early, for Sep), 2 Nov (late, for
        // Oct), 26 Nov (for Nov).
        let gross = [d(9, 1), d(10, 1), d(11, 2), d(12, 1)];
        let shares = [d(9, 29), d(11, 2), d(11, 26)];
        assert_eq!(pair_rent_shares(&gross, &shares), vec![Some(0), Some(1), Some(2)]);
        // A share with no rent within the window is an orphan.
        assert_eq!(pair_rent_shares(&gross[..1], &[d(11, 26)]), vec![None]);
    }

    #[test]
    fn rules_first_match_wins() {
        let c = cfg();
        // Charge → Bank Fees before any merchant lookup.
        assert_eq!(classify_row(&c, &row("Charge", "Metal plan fee")), "Bank Fees");
        // Card Payment runs merchant lookup.
        assert_eq!(classify_row(&c, &row("Card Payment", "Tesco Extra")), "Groceries");
        assert_eq!(classify_row(&c, &row("Card Payment", "Unknown Shop X")), "Other Card Spend");
        // `=` keys match the whole description only.
        assert_eq!(classify_row(&c, &row("Card Payment", "Nearby")), "India Spend");
        assert_eq!(classify_row(&c, &row("Card Payment", "Nearby Cafe")), "Dining & Takeaway");
        // Internal keywords shadow the salary rule.
        assert_eq!(
            classify_row(&c, &row("Transfer", "To Pocket - salary")),
            "Internal Transfer"
        );
        // Housemate rent share nets into Rent.
        // example config).
        assert_eq!(
            classify_row(&c, &row("Transfer", "Transfer from Housemate Full Name")),
            "Rent"
        );
        // No rule → default.
        assert_eq!(classify_row(&c, &row("Topup", "Payment from EMPLOYER PLC")), "Other Income");
    }
}
