//! Ledger engine — Revolut statement parsing and analysis pipeline.
//!
//! Stages: load (CSV, schema-validated) → merge/dedup → clean (COMPLETED +
//! EUR) → classify (categories.yaml rules) → refund matching → exception
//! tagging → aggregate → dashboard payload + insights. Every behaviour is
//! pinned by the golden parity test against the frozen Python output.

pub mod aggregate;
pub mod classify;
pub mod config;
pub mod csv;
pub mod dashboard;
pub mod profile;
pub mod quality;
pub mod recurring;
pub mod refunds;
pub mod stats;
pub mod types;

use std::path::Path;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Irish tax relief cards (content data, verified 2026-08-07 — re-verify
/// against revenue.ie before relying on any figure).
pub const TAX_RELIEFS_JSON: &str = include_str!("tax_reliefs.json");

/// Where every euro in the payload comes from: run the full pipeline over
/// merged statement rows.
pub struct PipelineOutput {
    pub dashboard: serde_json::Value,
    pub insights: serde_json::Value,
}

/// Load + merge every statement CSV, deduplicating exact rows.
pub fn load_merged(csvs: &[&Path]) -> Result<Vec<types::RawRow>, csv::LoadError> {
    let mut batches = Vec::with_capacity(csvs.len());
    for path in csvs {
        batches.push(csv::load_rows(path)?);
    }
    Ok(csv::merge_dedup(batches))
}

/// Full pipeline over raw rows: classify + annotate + aggregate + build.
/// `generated_at` is injected for deterministic tests.
pub fn run_pipeline(
    rows: Vec<types::RawRow>,
    config: &config::Config,
    exceptions: &[config::ExceptionRule],
    generated_at: &str,
) -> PipelineOutput {
    let cleaned = classify::clean(rows);
    let mut classified = classify::classify(config, cleaned);
    classify::align_rent(&mut classified);
    refunds::match_refunds(&mut classified);
    refunds::tag_exceptions(&mut classified, exceptions);
    let agg = aggregate::aggregate(&classified);
    run_pipeline_rows(&classified, &agg, generated_at)
}

/// Payload build over already-classified rows (server re-runs quality
/// reporting on the same rows without re-classifying).
pub fn run_pipeline_rows(
    classified: &[types::TxRow],
    agg: &aggregate::Aggregates,
    generated_at: &str,
) -> PipelineOutput {
    let mut dashboard = dashboard::build_dashboard(classified, agg, generated_at);
    let mut insights = dashboard::build_insights(&dashboard);
    if let Some(obj) = insights.as_object_mut() {
        obj.insert(
            "generated_at".to_string(),
            serde_json::Value::from(generated_at),
        );
    }
    if let Some(obj) = dashboard.as_object_mut() {
        obj.insert("insights".to_string(), insights.clone());
        if let Ok(tax) = serde_json::from_str::<serde_json::Value>(TAX_RELIEFS_JSON) {
            obj.insert("tax_reliefs".to_string(), tax);
        }
    }
    PipelineOutput { dashboard, insights }
}

/// Attach profile-derived sections (goals, budgets, profile, personal tax
/// card notes) to a built dashboard payload. No-op when profile is absent
/// (sections stay out).
pub fn attach_profile(dashboard: &mut serde_json::Value, profile: &profile::Profile) {
    profile::apply_tax_notes(dashboard, &profile.tax_notes);
    let goals = profile::build_goals(dashboard, profile);
    let months: Vec<String> = dashboard["meta"]["months"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let budgets: std::collections::BTreeMap<String, Vec<profile::BudgetStatus>> = months
        .iter()
        .map(|m| (m.clone(), profile::build_budgets(dashboard, profile, m)))
        .collect();
    if let Some(obj) = dashboard.as_object_mut() {
        obj.insert(
            "goals".to_string(),
            serde_json::to_value(&goals).unwrap_or(serde_json::Value::Null),
        );
        obj.insert(
            "budgets".to_string(),
            serde_json::to_value(&budgets).unwrap_or(serde_json::Value::Null),
        );
        obj.insert(
            "profile".to_string(),
            serde_json::to_value(profile).unwrap_or(serde_json::Value::Null),
        );
    }
}
