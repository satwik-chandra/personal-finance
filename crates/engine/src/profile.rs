//! Goals + budgets from `profile.yaml`: emergency-fund tracking (months of
//! income held in Instant Access Savings), savings-rate target, sinking
//! funds, per-category budget over/under, and the employment timeline.
//! Every figure is either user-declared (profile) or derived from the
//! statement data — nothing invented.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub emergency_fund_months: u32,
    pub savings_rate_target_pct: f64,
    pub sinking_funds: Vec<SinkingFund>,
    pub budgets: Vec<(String, f64)>,
    pub tax_year: u32,
    pub employments: Vec<Employment>,
    /// Personal text/figures layered onto Tax view cards by card id —
    /// keeps `tax_reliefs.json` generic and free of personal figures.
    pub tax_notes: std::collections::BTreeMap<String, TaxNote>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SinkingFund {
    pub name: String,
    pub month: String,
    pub estimate_eur: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Employment {
    pub employer: String,
    pub from: String,
    pub to: Option<String>,
}

/// Wrapper so `budgets:` (a YAML mapping) deserialises into an ordered vec.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct ProfileFile {
    emergency_fund_months: u32,
    savings_rate_target_pct: f64,
    sinking_funds: Vec<SinkingFund>,
    budgets: std::collections::BTreeMap<String, f64>,
    tax_year: u32,
    employments: Vec<Employment>,
    tax_notes: std::collections::BTreeMap<String, TaxNote>,
}

/// Override for one Tax view card (keyed by `id` in `tax_reliefs.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TaxNote {
    pub your_situation: Option<String>,
    pub how_to_claim: Option<String>,
    pub estimated_value_eur: Option<f64>,
}

impl ProfileFile {
    fn into_profile(self) -> Profile {
        Profile {
            emergency_fund_months: self.emergency_fund_months,
            savings_rate_target_pct: self.savings_rate_target_pct,
            sinking_funds: self.sinking_funds,
            budgets: self.budgets.into_iter().collect(),
            tax_year: self.tax_year,
            employments: self.employments,
            tax_notes: self.tax_notes,
        }
    }
}

/// Layer profile `tax_notes` over the payload's `tax_reliefs` cards.
pub fn apply_tax_notes(dashboard: &mut serde_json::Value, notes: &std::collections::BTreeMap<String, TaxNote>) {
    if notes.is_empty() {
        return;
    }
    let Some(cards) = dashboard["tax_reliefs"].as_array_mut() else {
        return;
    };
    for card in cards.iter_mut().filter_map(|c| c.as_object_mut()) {
        let Some(note) = card["id"].as_str().and_then(|id| notes.get(id)) else {
            continue;
        };
        if let Some(text) = &note.your_situation {
            card.insert("your_situation".to_string(), serde_json::Value::from(text.clone()));
        }
        if let Some(text) = &note.how_to_claim {
            card.insert("how_to_claim".to_string(), serde_json::Value::from(text.clone()));
        }
        if let Some(value) = note.estimated_value_eur {
            card.insert("estimated_value_eur".to_string(), serde_json::Value::from(value));
        }
    }
}

/// Load `profile.yaml`; missing file → feature off (None).
pub fn load_profile(path: &std::path::Path) -> Result<Option<Profile>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("[profile] cannot read {}: {e}", path.display()))?;
    let file: ProfileFile = serde_yaml::from_str(&text)
        .map_err(|e| format!("[profile] {path:?} is not valid YAML: {e}"))?;
    Ok(Some(file.into_profile()))
}

#[derive(Debug, Clone, Serialize)]
pub struct Goals {
    /// Current Instant Access Savings (Deposit) balance.
    pub emergency_fund_balance: f64,
    /// 12 (or N) × median monthly income across months with income.
    pub emergency_fund_target: f64,
    pub emergency_fund_months: u32,
    /// Balance / target × 100.
    pub emergency_fund_progress_pct: f64,
    /// Median monthly income used for the target (shown in the UI).
    pub median_monthly_income: f64,
    pub savings_rate_target_pct: f64,
    /// Trailing-6-month average savings rate (typical view), null when
    /// no month has income.
    pub trailing_savings_rate: Option<f64>,
    /// Months of runway the current balance buys at typical monthly spend.
    pub runway_months: f64,
    pub sinking_funds: Vec<SinkingFundGoal>,
    /// The month each sinking fund draws from (month containing the target).
    #[serde(rename = "as_of")]
    pub as_of: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SinkingFundGoal {
    pub name: String,
    pub month: String,
    pub estimate_eur: f64,
    /// Is the fund month within the statement range?
    pub in_range: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BudgetStatus {
    pub category: String,
    pub target: f64,
    pub actual: f64,
    /// actual − target; positive = over.
    pub delta: f64,
    /// actual / target × 100 (null when target is 0).
    pub usage_pct: Option<f64>,
}

/// Compute goals from the dashboard payload + profile. All inputs come
/// from the payload (data-derived) or the profile (user-declared).
pub fn build_goals(dashboard: &serde_json::Value, profile: &Profile) -> Goals {
    let months: Vec<String> = dashboard["meta"]["months"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();

    // Emergency fund balance: latest month-end Deposit balance.
    let emergency_balance = months
        .last()
        .and_then(|m| dashboard["months"][m.as_str()]["balances_month_end"]["Deposit"].as_f64())
        .unwrap_or(0.0);

    // Median monthly income across months with income > 0.
    let incomes: Vec<f64> = months
        .iter()
        .filter_map(|m| dashboard["months"][m.as_str()]["income"].as_f64())
        .filter(|i| *i > 0.0)
        .collect();
    let median_income = crate::stats::median(&incomes);

    let target = median_income * profile.emergency_fund_months as f64;
    let progress = if target > 0.0 { emergency_balance / target * 100.0 } else { 0.0 };

    // Trailing savings rate (typical): mean of the last ≤6 months with a
    // rate, excluding nulls.
    let rates: Vec<f64> = months
        .iter()
        .filter_map(|m| {
            dashboard["months"][m.as_str()]["typical"]["savings_rate"]
                .as_f64()
        })
        .collect();
    let trailing = rates
        .len()
        .checked_sub(6)
        .map(|start| Some(crate::stats::mean(&rates[start..])))
        .unwrap_or_else(|| if rates.is_empty() { None } else { Some(crate::stats::mean(&rates)) });

    // Runway: balance ÷ typical monthly expenses (trailing mean of last ≤6).
    let expenses: Vec<f64> = months
        .iter()
        .filter_map(|m| dashboard["months"][m.as_str()]["typical"]["expenses"].as_f64())
        .collect();
    let mean_expenses = if expenses.is_empty() {
        0.0
    } else {
        let start = expenses.len().saturating_sub(6);
        crate::stats::mean(&expenses[start..])
    };
    let runway = if mean_expenses > 0.0 { emergency_balance / mean_expenses } else { 0.0 };

    let as_of = months.last().cloned().unwrap_or_default();

    Goals {
        emergency_fund_balance: crate::stats::py_round(emergency_balance, 2),
        emergency_fund_target: crate::stats::py_round(target, 2),
        emergency_fund_months: profile.emergency_fund_months,
        emergency_fund_progress_pct: crate::stats::py_round(progress, 1),
        median_monthly_income: crate::stats::py_round(median_income, 2),
        savings_rate_target_pct: profile.savings_rate_target_pct,
        trailing_savings_rate: trailing.map(|r| crate::stats::py_round(r, 1)),
        runway_months: crate::stats::py_round(runway, 1),
        sinking_funds: profile
            .sinking_funds
            .iter()
            .map(|f| SinkingFundGoal {
                name: f.name.clone(),
                month: f.month.clone(),
                estimate_eur: f.estimate_eur,
                in_range: months.contains(&f.month),
            })
            .collect(),
        as_of,
    }
}

/// Budget over/under for one month against the profile targets.
pub fn build_budgets(dashboard: &serde_json::Value, profile: &Profile, month: &str) -> Vec<BudgetStatus> {
    let mut actuals = std::collections::BTreeMap::new();
    if let Some(cats) = dashboard["months"][month]["typical"]["categories"].as_array() {
        for c in cats {
            if let (Some(name), Some(amount)) = (c["name"].as_str(), c["amount"].as_f64()) {
                actuals.insert(name.to_string(), amount);
            }
        }
    }
    let mut out = Vec::new();
    for (category, target) in &profile.budgets {
        let actual = actuals.get(category).copied().unwrap_or(0.0);
        out.push(BudgetStatus {
            category: category.clone(),
            target: *target,
            actual: crate::stats::py_round(actual, 2),
            delta: crate::stats::py_round(actual - target, 2),
            usage_pct: if *target > 0.0 {
                Some(crate::stats::py_round(actual / target * 100.0, 1))
            } else {
                None
            },
        });
    }
    // Also surface categories with spend but no target — visibility.
    for (name, amount) in &actuals {
        if !profile.budgets.iter().any(|(c, _)| c == name) {
            out.push(BudgetStatus {
                category: name.clone(),
                target: 0.0,
                actual: *amount,
                delta: *amount,
                usage_pct: None,
            });
        }
    }
    out
}
