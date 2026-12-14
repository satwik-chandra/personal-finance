//! Build the dashboard payload (`dashboard_data.json` shape). Field order,
//! rounding, and ordering semantics mirror the Python pipeline exactly;
//! the golden parity test pins them.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::aggregate::Aggregates;
use crate::recurring::{detect_recurring, Recurring};
use crate::stats::{fmt_eur, month_label, py_round};
use crate::types::{is_income, is_non_cash, TxRow};

const PRODUCT_DISPLAY_NAMES: [(&str, &str); 3] = [
    ("Current", "Current"),
    ("Deposit", "Savings"),
    ("Savings", "Rent & Salary Pocket"),
];

fn f2(x: f64) -> f64 {
    py_round(x, 2)
}
fn f1(x: f64) -> f64 {
    py_round(x, 1)
}

fn num(x: f64) -> Value {
    Value::from(x)
}

/// Category rows with MoM deltas. `cur`/`prev` are month spend slices.
/// Categories are first collected in alphabetical order (pandas groupby),
/// then stably sorted by amount desc — ties keep alphabetical order.
fn build_categories(cur: &[&TxRow], prev: Option<&[&TxRow]>) -> Vec<Map<String, Value>> {
    let mut cur_totals: BTreeMap<String, f64> = BTreeMap::new();
    let mut gross_totals: BTreeMap<String, f64> = BTreeMap::new();
    let mut refund_totals: BTreeMap<String, f64> = BTreeMap::new();
    for t in cur {
        let spend = t.spend();
        *cur_totals.entry(t.category.clone()).or_insert(0.0) += spend;
        if t.raw.kind != "Card Refund" {
            *gross_totals.entry(t.category.clone()).or_insert(0.0) += spend;
        } else {
            *refund_totals.entry(t.category.clone()).or_insert(0.0) += spend;
        }
    }
    let mut prev_totals: BTreeMap<String, f64> = BTreeMap::new();
    if let Some(prev_rows) = prev {
        for t in prev_rows {
            *prev_totals.entry(t.category.clone()).or_insert(0.0) += t.spend();
        }
    }

    let mut cats: Vec<Map<String, Value>> = Vec::new();
    for (cat, cur_v) in &cur_totals {
        let prv = prev_totals.get(cat).copied().unwrap_or(0.0);
        let delta_pct = if prv > 0.0 {
            Some(((cur_v - prv) / prv) * 100.0)
        } else {
            None
        };
        let gross = gross_totals.get(cat).copied().unwrap_or(0.0);
        let refunds = refund_totals.get(cat).copied().unwrap_or(0.0);
        let mut m = Map::new();
        m.insert("name".into(), Value::from(cat.clone()));
        m.insert("amount".into(), num(f2(*cur_v)));
        m.insert("prev_amount".into(), num(f2(prv)));
        m.insert("delta_abs".into(), num(f2(cur_v - prv)));
        m.insert(
            "delta_pct".into(),
            delta_pct.map(|d| num(f1(d))).unwrap_or(Value::Null),
        );
        m.insert("amount_gross".into(), num(f2(gross)));
        m.insert("refund_offset".into(), num(f2(-refunds)));
        cats.push(m);
    }
    // Python: cats.sort(key=lambda c: -c["amount"]) — stable.
    cats.sort_by(|a, b| {
        let av = a["amount"].as_f64().unwrap_or(0.0);
        let bv = b["amount"].as_f64().unwrap_or(0.0);
        bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
    });
    cats
}

/// Month-end balances per product, carried forward; products alphabetical.
fn month_end_balances(rows: &[TxRow], months: &[String]) -> BTreeMap<String, Map<String, Value>> {
    let mut products: Vec<String> = rows.iter().map(|r| r.raw.product.clone()).collect();
    products.sort();
    products.dedup();

    let mut by_month: BTreeMap<String, Vec<&TxRow>> = BTreeMap::new();
    for r in rows {
        by_month.entry(r.month()).or_default().push(r);
    }

    let mut carry: BTreeMap<&str, f64> = products.iter().map(|p| (p.as_str(), 0.0)).collect();
    let mut out = BTreeMap::new();
    for month in months {
        if let Some(m_rows) = by_month.get(month) {
            // Rows in Completed-Date order within the month.
            let mut sorted: Vec<&&TxRow> = m_rows.iter().collect();
            sorted.sort_by_key(|t| t.raw.completed_at);
            for product in &products {
                if let Some(last) = sorted
                    .iter()
                    .rev()
                    .find(|t| t.raw.product == *product)
                {
                    carry.insert(product, last.raw.balance);
                }
            }
        }
        let mut m = Map::new();
        for product in &products {
            m.insert(
                product.clone(),
                num(f2(carry.get(product.as_str()).copied().unwrap_or(0.0))),
            );
        }
        out.insert(month.clone(), m);
    }
    out
}

/// Full pipeline output (without insights/tax_reliefs — attached later).
pub fn build_dashboard(rows: &[TxRow], agg: &Aggregates, generated_at: &str) -> Value {
    // ---- month buckets over ALL rows ----
    let mut months: Vec<String> = rows.iter().map(|r| r.month()).collect();
    months.sort();
    months.dedup();

    // ---- spend / cash-flow splits ----
    let cash_flow: Vec<&TxRow> = rows.iter().filter(|t| !is_non_cash(&t.category)).collect();
    let spend: Vec<&TxRow> = cash_flow.iter().copied().filter(|t| !is_income(&t.category)).collect();
    let spend_typical: Vec<&TxRow> = spend
        .iter()
        .copied()
        .filter(|t| t.exception_reason.is_none())
        .collect();

    let recurring = detect_recurring(&spend);
    let recurring_keys: BTreeMap<&str, &Recurring> = recurring
        .iter()
        .map(|r| (r.merchant_key.as_str(), r))
        .collect();
    let merchant_key_of = |t: &TxRow| crate::stats::normalise_merchant(&t.raw.description);

    let balances = month_end_balances(rows, &months);

    // Flatmate rent share lands a few days before/after the rent payment
    // it offsets; bucket it into the paired payment's month so Rent nets
    // cleanly, one share per payment (classify::pair_rent_shares). Orphan
    // shares never reach here — classify::align_rent reclassified them.
    let gross_rent: Vec<&TxRow> = spend
        .iter()
        .copied()
        .filter(|t| t.category == "Rent" && t.raw.amount < 0.0)
        .collect();
    let share_rows: Vec<&TxRow> = spend
        .iter()
        .copied()
        .filter(|t| t.category == "Rent" && t.raw.amount > 0.0)
        .collect();
    let share_month: std::collections::HashMap<usize, String> = {
        let g: Vec<chrono::NaiveDate> = gross_rent.iter().map(|t| t.raw.completed_at.date()).collect();
        let s: Vec<chrono::NaiveDate> = share_rows.iter().map(|t| t.raw.completed_at.date()).collect();
        crate::classify::pair_rent_shares(&g, &s)
            .into_iter()
            .enumerate()
            .filter_map(|(k, p)| p.map(|gi| (share_rows[k] as *const TxRow as usize, gross_rent[gi].month())))
            .collect()
    };
    let bucket_month = |t: &TxRow| -> String {
        share_month
            .get(&(t as *const TxRow as usize))
            .cloned()
            .unwrap_or_else(|| t.month())
    };
    let month_spend: BTreeMap<String, Vec<&TxRow>> = {
        let mut m: BTreeMap<String, Vec<&TxRow>> = BTreeMap::new();
        for t in &spend {
            m.entry(bucket_month(t)).or_default().push(t);
        }
        m
    };
    let month_spend_typical: BTreeMap<String, Vec<&TxRow>> = {
        let mut m: BTreeMap<String, Vec<&TxRow>> = BTreeMap::new();
        for t in &spend_typical {
            m.entry(bucket_month(t)).or_default().push(t);
        }
        m
    };
    let month_cash: BTreeMap<String, Vec<&TxRow>> = {
        let mut m: BTreeMap<String, Vec<&TxRow>> = BTreeMap::new();
        for t in &cash_flow {
            m.entry(t.month()).or_default().push(t);
        }
        m
    };

    let mut monthly: Map<String, Value> = Map::new();
    for (mi, month) in months.iter().enumerate() {
        let m_cf = month_cash.get(month).map(|v| v.as_slice()).unwrap_or(&[]);
        let m_sp = month_spend.get(month).map(|v| v.as_slice()).unwrap_or(&[]);
        let m_sp_typ = month_spend_typical
            .get(month)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);

        let income: f64 = crate::stats::sum_f64(
            m_cf.iter()
                .filter(|t| is_income(&t.category) && t.raw.amount > 0.0)
                .map(|t| t.raw.amount),
        );
        let expenses: f64 = crate::stats::sum_f64(m_sp.iter().map(|t| t.spend()));

        let rent_gross: f64 = -crate::stats::sum_f64(
            m_sp.iter()
                .filter(|t| t.category == "Rent" && t.raw.amount < 0.0)
                .map(|t| t.raw.amount),
        );
        let rent_offset: f64 = crate::stats::sum_f64(
            m_sp.iter()
                .filter(|t| t.category == "Rent" && t.raw.amount > 0.0)
                .map(|t| t.raw.amount),
        );
        let net = income - expenses;
        let savings_rate = if income > 0.0 { Some(net / income * 100.0) } else { None };
        let tx_count = m_cf.len();

        let prev_month = if mi > 0 { Some(&months[mi - 1]) } else { None };
        let prev_sp = prev_month.and_then(|m| month_spend.get(m).map(|v| v.as_slice()));
        let prev_sp_tp = prev_month
            .and_then(|m| month_spend_typical.get(m).map(|v| v.as_slice()));
        let categories = build_categories(m_sp, prev_sp);
        let categories_typical = build_categories(m_sp_typ, prev_sp_tp);

        // Transactions: cash-flow rows, |Amount| desc (stable).
        let mut tx_src: Vec<&&TxRow> = m_cf.iter().collect();
        tx_src.sort_by(|a, b| {
            b.raw
                .amount
                .abs()
                .partial_cmp(&a.raw.amount.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut transactions: Vec<Value> = Vec::new();
        let mut exceptions_month: Vec<Value> = Vec::new();
        for t in tx_src {
            let is_refund = t.raw.kind == "Card Refund";
            let is_refunded = t.matched_refund_date.is_some();
            let paired_date = if is_refund {
                t.matched_charge_date.map(|d| d.format("%Y-%m-%d").to_string())
            } else if is_refunded {
                t.matched_refund_date.map(|d| d.format("%Y-%m-%d").to_string())
            } else {
                None
            };
            let mut tx = Map::new();
            tx.insert("date".into(), Value::from(t.raw.completed_at.format("%Y-%m-%d").to_string()));
            tx.insert("description".into(), Value::from(t.raw.description.clone()));
            tx.insert("category".into(), Value::from(t.category.clone()));
            tx.insert("product".into(), Value::from(t.raw.product.clone()));
            tx.insert("type".into(), Value::from(t.raw.kind.clone()));
            tx.insert("amount".into(), num(f2(t.raw.amount)));
            tx.insert("fee".into(), num(f2(t.raw.fee)));
            tx.insert("is_exception".into(), Value::from(t.exception_reason.is_some()));
            tx.insert(
                "exception_reason".into(),
                t.exception_reason.clone().map(Value::from).unwrap_or(Value::Null),
            );
            tx.insert("is_refund".into(), Value::from(is_refund));
            tx.insert("is_refunded".into(), Value::from(is_refunded));
            tx.insert(
                "matched_pair_date".into(),
                paired_date.map(Value::from).unwrap_or(Value::Null),
            );
            if let Some(reason) = &t.exception_reason {
                let mut ex = Map::new();
                ex.insert("date".into(), tx["date"].clone());
                ex.insert("description".into(), tx["description"].clone());
                ex.insert("amount".into(), tx["amount"].clone());
                ex.insert("category".into(), tx["category"].clone());
                ex.insert("reason".into(), Value::from(reason.clone()));
                exceptions_month.push(Value::Object(ex));
            }
            transactions.push(Value::Object(tx));
        }

        // Recurring vs one-off.
        let recurring_total: f64 = crate::stats::sum_f64(
            m_sp.iter()
                .filter(|t| recurring_keys.contains_key(merchant_key_of(t).as_str()))
                .map(|t| t.spend()),
        );
        let one_off_total = expenses - recurring_total;
        let recurring_share = if expenses > 0.0 {
            recurring_total / expenses * 100.0
        } else {
            0.0
        };

        // Subscriptions active this month.
        let mut subs: Vec<Map<String, Value>> = Vec::new();
        for (key, r) in &recurring_keys {
            let r_rows: Vec<&&TxRow> = m_sp
                .iter()
                .filter(|t| merchant_key_of(t) == *key)
                .collect();
            if r_rows.is_empty() {
                continue;
            }
            let month_amount: f64 = crate::stats::sum_f64(r_rows.iter().map(|t| t.spend()));
            let flagged_new = &r.first_seen[..7] == month;
            let merchant_flag = r.flagged && &r.last_seen[..7] == month;
            let mut reasons: Vec<String> = Vec::new();
            if flagged_new {
                reasons.push("New this month".to_string());
            }
            if merchant_flag {
                reasons.extend(r.reasons.iter().cloned());
            }
            let mut s = Map::new();
            s.insert("merchant".into(), Value::from(r.merchant.clone()));
            s.insert("merchant_key".into(), Value::from(r.merchant_key.clone()));
            s.insert("category".into(), Value::from(r.category.clone()));
            s.insert("cadence".into(), Value::from(r.cadence.clone()));
            s.insert("amount".into(), num(f2(month_amount)));
            s.insert("typical_amount".into(), num(r.typical_amount));
            s.insert("flagged_new".into(), Value::from(flagged_new));
            s.insert("flagged_price_change".into(), Value::from(merchant_flag));
            s.insert(
                "reasons".into(),
                Value::Array(reasons.into_iter().map(Value::from).collect()),
            );
            subs.push(s);
        }
        subs.sort_by(|a, b| {
            let av = a["amount"].as_f64().unwrap_or(0.0);
            let bv = b["amount"].as_f64().unwrap_or(0.0);
            bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut m = Map::new();
        m.insert("income".into(), num(f2(income)));
        m.insert("expenses".into(), num(f2(expenses)));
        m.insert("net".into(), num(f2(net)));
        m.insert(
            "savings_rate".into(),
            savings_rate.map(|r| num(f1(r))).unwrap_or(Value::Null),
        );
        m.insert("transaction_count".into(), Value::from(tx_count));
        m.insert(
            "categories".into(),
            Value::Array(categories.into_iter().map(Value::Object).collect()),
        );
        m.insert("transactions".into(), Value::Array(transactions));
        m.insert(
            "balances_month_end".into(),
            serde_json::Value::Object(balances.get(month).cloned().unwrap_or_default()),
        );
        m.insert("recurring_total".into(), num(f2(recurring_total)));
        m.insert("one_off_total".into(), num(f2(one_off_total)));
        m.insert("recurring_share_pct".into(), num(f1(recurring_share)));
        m.insert(
            "one_off_share_pct".into(),
            if expenses > 0.0 {
                num(f1(100.0 - recurring_share))
            } else {
                num(0.0)
            },
        );
        m.insert(
            "subscriptions".into(),
            Value::Array(subs.into_iter().map(Value::Object).collect()),
        );
        m.insert("rent_gross".into(), num(f2(rent_gross)));
        m.insert("rent_offset".into(), num(f2(rent_offset)));
        m.insert("rent_net".into(), num(f2(rent_gross - rent_offset)));
        m.insert("exceptions".into(), Value::Array(exceptions_month));
        let expenses_gross: f64 = crate::stats::sum_f64(
            m_sp.iter()
                .filter(|t| t.raw.kind != "Card Refund")
                .map(|t| t.spend()),
        );
        let refund_offset: f64 = -crate::stats::sum_f64(
            m_sp.iter()
                .filter(|t| t.raw.kind == "Card Refund")
                .map(|t| t.spend()),
        );
        m.insert("expenses_gross".into(), num(f2(expenses_gross)));
        m.insert("refund_offset".into(), num(f2(refund_offset)));

        // Typical-month variant.
        let expenses_typical: f64 = crate::stats::sum_f64(m_sp_typ.iter().map(|t| t.spend()));
        let net_typical = income - expenses_typical;
        let rate_typical = if income > 0.0 {
            Some(net_typical / income * 100.0)
        } else {
            None
        };
        let one_off_typical = expenses_typical - recurring_total;
        let rec_share_typical = if expenses_typical > 0.0 {
            recurring_total / expenses_typical * 100.0
        } else {
            0.0
        };
        let mut typical = Map::new();
        typical.insert("expenses".into(), num(f2(expenses_typical)));
        typical.insert("net".into(), num(f2(net_typical)));
        typical.insert(
            "savings_rate".into(),
            rate_typical.map(|r| num(f1(r))).unwrap_or(Value::Null),
        );
        typical.insert(
            "categories".into(),
            Value::Array(categories_typical.into_iter().map(Value::Object).collect()),
        );
        typical.insert("one_off_total".into(), num(f2(one_off_typical)));
        typical.insert("recurring_share_pct".into(), num(f1(rec_share_typical)));
        typical.insert(
            "one_off_share_pct".into(),
            if expenses_typical > 0.0 {
                num(f1(100.0 - rec_share_typical))
            } else {
                num(0.0)
            },
        );
        m.insert("typical".into(), Value::Object(typical));

        monthly.insert(month.clone(), Value::Object(m));
    }

    // Trajectory.
    let mut trajectory: Vec<Value> = Vec::new();
    for month in &months {
        let m = &monthly[month.as_str()];
        let mut t = Map::new();
        t.insert("month".into(), Value::from(month.clone()));
        t.insert("income".into(), m["income"].clone());
        t.insert("expenses".into(), m["expenses"].clone());
        t.insert("net".into(), m["net"].clone());
        t.insert("savings_rate".into(), m["savings_rate"].clone());
        t.insert("expenses_typical".into(), m["typical"]["expenses"].clone());
        t.insert("net_typical".into(), m["typical"]["net"].clone());
        t.insert(
            "savings_rate_typical".into(),
            m["typical"]["savings_rate"].clone(),
        );
        trajectory.push(Value::Object(t));
    }

    // Overall.
    let mut current_balance = Map::new();
    for (p, v) in &agg.latest_balance {
        current_balance.insert(p.clone(), num(f2(*v)));
    }
    let mut overall = Map::new();
    overall.insert("total_income".into(), num(f2(agg.total_income)));
    overall.insert("total_expense".into(), num(f2(agg.total_expense)));
    overall.insert("net".into(), num(f2(agg.total_income - agg.total_expense)));
    overall.insert("current_balance".into(), Value::Object(current_balance));
    overall.insert("total_balance".into(), num(f2(agg.total_balance)));
    overall.insert("trajectory".into(), Value::Array(trajectory));

    // Meta.
    let data_start = rows
        .iter()
        .map(|r| r.raw.completed_at)
        .min()
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default();
    let data_end = rows
        .iter()
        .map(|r| r.raw.completed_at)
        .max()
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default();
    let mut display_names = Map::new();
    for (k, v) in PRODUCT_DISPLAY_NAMES {
        display_names.insert(k.to_string(), Value::from(v));
    }
    let mut meta = Map::new();
    meta.insert("generated_at".into(), Value::from(generated_at));
    meta.insert("data_start".into(), Value::from(data_start));
    meta.insert("data_end".into(), Value::from(data_end));
    meta.insert(
        "months".into(),
        Value::Array(months.iter().map(|m| Value::from(m.clone())).collect()),
    );
    meta.insert("currency".into(), Value::from("EUR"));
    meta.insert("product_display_names".into(), Value::Object(display_names));

    let mut root = Map::new();
    root.insert("meta".into(), Value::Object(meta));
    root.insert("overall".into(), Value::Object(overall));
    root.insert("months".into(), Value::Object(monthly));
    root.insert(
        "recurring".into(),
        serde_json::to_value(&recurring).unwrap_or(Value::Null),
    );
    Value::Object(root)
}

// ---------------------------------------------------------------------------
// Insights — headline + up to 4 bullets per month. Text parity is pinned by
// the golden test (NBSP euros, Python rounding).
// ---------------------------------------------------------------------------

const INSIGHT_MIN_DELTA_ABS_EUR: f64 = 50.0;
const INSIGHT_MIN_CATEGORY_SIZE_EUR: f64 = 100.0;

pub fn build_insights(dashboard: &Value) -> Value {
    let months: Vec<String> = dashboard["meta"]["months"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    let mut out = Map::new();
    for mk in &months {
        out.insert(
            mk.clone(),
            build_month_insight(mk, &months, &dashboard["months"]),
        );
    }
    let mut root = Map::new();
    // generated_at is filled by the caller (pipeline) with the same stamp.
    root.insert("months".into(), Value::Object(out));
    Value::Object(root)
}

fn build_month_insight(mk: &str, months: &[String], data_months: &Value) -> Value {
    let m = &data_months[mk];
    let idx = months.iter().position(|x| x == mk).unwrap_or(0);
    let prev_mk = if idx > 0 { Some(&months[idx - 1]) } else { None };
    let prev = prev_mk.map(|p| &data_months[p.as_str()]);
    let label = month_label(mk);

    let mut bullets: Vec<String> = Vec::new();

    let income = m["income"].as_f64().unwrap_or(0.0);
    let expenses = m["expenses"].as_f64().unwrap_or(0.0);
    let tx_count = m["transaction_count"].as_u64().unwrap_or(0) as usize;

    // No financial activity at all.
    if income == 0.0 && expenses == 0.0 && tx_count == 0 {
        let mut o = Map::new();
        o.insert(
            "headline".into(),
            Value::from(format!("No cash-flow activity recorded in {label}.")),
        );
        o.insert(
            "bullets".into(),
            Value::Array(
                [
                    "Only internal transfers / interest rows were present after cleaning.",
                    "Check the CSV covers the expected date range.",
                ]
                .iter()
                .map(|s| Value::from(*s))
                .collect(),
            ),
        );
        return Value::Object(o);
    }

    // First month in range.
    let Some(prev) = prev else {
        let headline = format!(
            "First month in the imported range: you saved {} on {} of income in {label}.",
            fmt_eur(m["net"].as_f64().unwrap_or(0.0)),
            fmt_eur(income)
        );
        let cats = m["categories"].as_array().cloned().unwrap_or_default();
        if let Some(top) = cats.first() {
            let share = if expenses > 0.0 {
                crate::stats::py_round_i(
                    top["amount"].as_f64().unwrap_or(0.0) / expenses * 100.0,
                )
            } else {
                0.0
            };
            bullets.push(format!(
                "Biggest spend category: {} at {} ({}% of spend).",
                top["name"].as_str().unwrap_or(""),
                fmt_eur(top["amount"].as_f64().unwrap_or(0.0)),
                share as i64
            ));
        }
        if m["recurring_total"].as_f64().unwrap_or(0.0) > 0.0 {
            bullets.push(format!(
                "Recurring charges totalled {} ({:.1}% of spend).",
                fmt_eur(m["recurring_total"].as_f64().unwrap_or(0.0)),
                m["recurring_share_pct"].as_f64().unwrap_or(0.0)
            ));
        }
        if !m["savings_rate"].is_null() {
            bullets.push(format!(
                "Savings rate: {}%.",
                crate::stats::py_round_i(m["savings_rate"].as_f64().unwrap_or(0.0)) as i64
            ));
        }
        if bullets.len() < 2 {
            bullets.push(format!("{tx_count} transactions parsed in {label}."));
        }
        let mut o = Map::new();
        o.insert("headline".into(), Value::from(headline));
        o.insert(
            "bullets".into(),
            Value::Array(bullets.into_iter().take(4).map(Value::from).collect()),
        );
        return Value::Object(o);
    };

    let prev_label = month_label(prev_mk.unwrap());
    let cats = m["categories"].as_array().cloned().unwrap_or_default();
    let mut real_movers: Vec<&Value> = cats
        .iter()
        .filter(|c| {
            let delta = c["delta_abs"].as_f64().unwrap_or(0.0);
            let amount = c["amount"].as_f64().unwrap_or(0.0);
            let prev_amount = c["prev_amount"].as_f64().unwrap_or(0.0);
            delta.abs() >= INSIGHT_MIN_DELTA_ABS_EUR
                && amount.max(prev_amount) >= INSIGHT_MIN_CATEGORY_SIZE_EUR
        })
        .collect();
    real_movers.sort_by(|a, b| {
        let da = a["delta_abs"].as_f64().unwrap_or(0.0).abs();
        let db = b["delta_abs"].as_f64().unwrap_or(0.0).abs();
        db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
    });

    let expense_delta_abs = expenses - prev["expenses"].as_f64().unwrap_or(0.0);
    let headline = if real_movers.is_empty()
        && expense_delta_abs.abs() < INSIGHT_MIN_DELTA_ABS_EUR
    {
        format!(
            "Spending in {label} was flat vs {prev_label} at {} — no category moved by more than {}.",
            fmt_eur(expenses),
            fmt_eur(INSIGHT_MIN_DELTA_ABS_EUR)
        )
    } else if !real_movers.is_empty() {
        let top = real_movers[0];
        let direction = if top["delta_abs"].as_f64().unwrap_or(0.0) > 0.0 {
            "up"
        } else {
            "down"
        };
        format!(
            "You spent {} in {label} — {} moved most, {} {} vs {prev_label} (now {}).",
            fmt_eur(expenses),
            top["name"].as_str().unwrap_or(""),
            direction,
            fmt_eur(top["delta_abs"].as_f64().unwrap_or(0.0).abs()),
            fmt_eur(top["amount"].as_f64().unwrap_or(0.0))
        )
    } else {
        let direction = if expense_delta_abs > 0.0 { "up" } else { "down" };
        format!(
            "You spent {} in {label} — {} {} vs {prev_label}, with the change spread across many small categories.",
            fmt_eur(expenses),
            direction,
            fmt_eur(expense_delta_abs.abs())
        )
    };

    if !m["savings_rate"].is_null() && !prev["savings_rate"].is_null() {
        let rate = m["savings_rate"].as_f64().unwrap_or(0.0);
        let prev_rate = prev["savings_rate"].as_f64().unwrap_or(0.0);
        let rate_delta = rate - prev_rate;
        if rate_delta.abs() >= 0.5 {
            let dir_ = if rate_delta > 0.0 { "gain" } else { "drop" };
            bullets.push(format!(
                "Savings rate {}% — a {:.1} pt {dir_} vs {prev_label}.",
                crate::stats::py_round_i(rate) as i64,
                rate_delta.abs()
            ));
        }
    }

    if let Some(top_amt) = cats.first() {
        let share = if expenses > 0.0 {
            crate::stats::py_round_i(
                top_amt["amount"].as_f64().unwrap_or(0.0) / expenses * 100.0,
            )
        } else {
            0.0
        };
        bullets.push(format!(
            "Biggest spend category: {} at {} ({}%).",
            top_amt["name"].as_str().unwrap_or(""),
            fmt_eur(top_amt["amount"].as_f64().unwrap_or(0.0)),
            share as i64
        ));
    }

    if real_movers.len() >= 2 {
        let m2 = real_movers[1];
        let dir2 = if m2["delta_abs"].as_f64().unwrap_or(0.0) > 0.0 {
            "up"
        } else {
            "down"
        };
        bullets.push(format!(
            "{} {} {} to {}.",
            m2["name"].as_str().unwrap_or(""),
            dir2,
            fmt_eur(m2["delta_abs"].as_f64().unwrap_or(0.0).abs()),
            fmt_eur(m2["amount"].as_f64().unwrap_or(0.0))
        ));
    }

    let flagged: Vec<&Value> = m["subscriptions"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|s| {
                    s["flagged_new"].as_bool().unwrap_or(false)
                        || s["flagged_price_change"].as_bool().unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(f0) = flagged.first() {
        let reason = f0["reasons"]
            .as_array()
            .and_then(|r| r.first())
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| {
                if f0["flagged_new"].as_bool().unwrap_or(false) {
                    "new this month".to_string()
                } else {
                    "price change".to_string()
                }
            });
        bullets.push(format!(
            "Recurring flag: {} — {reason}.",
            f0["merchant"].as_str().unwrap_or("")
        ));
    }

    if bullets.len() < 3 {
        bullets.push(format!(
            "Recurring {} ({:.1}%) vs one-off {} ({:.1}%).",
            fmt_eur(m["recurring_total"].as_f64().unwrap_or(0.0)),
            m["recurring_share_pct"].as_f64().unwrap_or(0.0),
            fmt_eur(m["one_off_total"].as_f64().unwrap_or(0.0)),
            m["one_off_share_pct"].as_f64().unwrap_or(0.0)
        ));
    }

    let mut o = Map::new();
    o.insert("headline".into(), Value::from(headline));
    o.insert(
        "bullets".into(),
        Value::Array(bullets.into_iter().take(4).map(Value::from).collect()),
    );
    Value::Object(o)
}
