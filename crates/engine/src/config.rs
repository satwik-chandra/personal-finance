//! Declarative configuration: `categories.yaml` (classification) and
//! `exceptions.yaml` (one-off flags). Parsed from YAML values by hand so
//! merchant order is preserved (first substring match wins) and validation
//! fails with the same readable messages as the Python pipeline.

use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("yaml: {0}")]
    Yaml(#[from] serde_yaml::Error),
    #[error("{0}")]
    Custom(String),
}

/// One `when` clause; all present conditions are ANDed.
#[derive(Debug, Clone, Default)]
pub struct When {
    pub type_eq: Option<String>,
    pub type_in: Option<Vec<String>>,
    pub desc_contains: Option<String>,
    pub desc_contains_all: Option<Vec<String>>,
    /// Name of a top-level keyword list (e.g. `internal_keywords`).
    pub desc_contains_any_of_list: Option<String>,
}

/// Either assign a category directly or run the merchant lookup.
#[derive(Debug, Clone)]
pub enum Action {
    Category(String),
    MerchantLookup { fallback: String },
}

#[derive(Debug, Clone)]
pub struct Rule {
    pub name: String,
    pub when: When,
    pub action: Action,
}

#[derive(Debug, Clone, Default)]
pub struct Config {
    pub internal_keywords: Vec<String>,
    pub rules: Vec<Rule>,
    /// Ordered merchant substring → category. Order is load-bearing.
    pub merchants: Vec<(String, String)>,
    pub default_category: String,
}

/// One one-off exception matcher. `desc_contains` is required.
#[derive(Debug, Clone)]
pub struct ExceptionRule {
    pub desc_contains: String,
    pub reason: String,
    pub date: Option<String>,
    pub date_range: Option<(String, String)>,
    pub amount: Option<f64>,
    pub min_abs_amount: Option<f64>,
}

fn as_str(v: &serde_yaml::Value) -> Option<&str> {
    v.as_str()
}

fn as_str_vec(v: &serde_yaml::Value) -> Option<Vec<String>> {
    v.as_sequence()
        .map(|seq| seq.iter().filter_map(as_str).map(str::to_string).collect())
}

/// Load and validate `categories.yaml`.
pub fn load_config(path: &Path) -> Result<Config, String> {
    let path = path.display().to_string();
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("[config] Categories file not found at:\n    {path}\n    {e}"))?;
    let root: serde_yaml::Value = serde_yaml::from_str(&text)
        .map_err(|e| format!("[config] {path} is not valid YAML:\n    {e}"))?;

    let mapping = root
        .as_mapping()
        .ok_or_else(|| format!("[config] {path} must have a mapping at the top level."))?;
    let get = |key: &str| mapping.get(serde_yaml::Value::String(key.to_string()));

    for key in ["rules", "merchants", "internal_keywords"] {
        if get(key).is_none() {
            return Err(format!("[config] {path} missing required keys: {key}."));
        }
    }

    let internal_keywords = as_str_vec(get("internal_keywords").unwrap())
        .ok_or_else(|| format!("[config] `internal_keywords` in {path} must be a list."))?;

    let rules_yaml = get("rules").unwrap();
    let rules_seq = rules_yaml
        .as_sequence()
        .ok_or_else(|| format!("[config] `rules` in {path} must be a list."))?;

    let mut rules = Vec::new();
    for (i, rule_v) in rules_seq.iter().enumerate() {
        let rm = rule_v
            .as_mapping()
            .ok_or_else(|| format!("[config] rule #{i} is not a mapping: {rule_v:?}"))?;
        let rget = |k: &str| rm.get(serde_yaml::Value::String(k.to_string()));
        let name = rget("name").and_then(as_str).unwrap_or("?").to_string();

        let when_v = rget("when")
            .ok_or_else(|| format!("[config] rule #{i} ({name}) missing `when` clause."))?;
        let wm = when_v
            .as_mapping()
            .ok_or_else(|| format!("[config] rule #{i} ({name}) `when` must be a mapping."))?;
        let wget = |k: &str| wm.get(serde_yaml::Value::String(k.to_string()));
        let when = When {
            type_eq: wget("type").and_then(as_str).map(str::to_string),
            type_in: wget("type_in").and_then(as_str_vec),
            desc_contains: wget("desc_contains").and_then(as_str).map(str::to_string),
            desc_contains_all: wget("desc_contains_all").and_then(as_str_vec),
            desc_contains_any_of_list: wget("desc_contains_any_of_list")
                .and_then(as_str)
                .map(str::to_string),
        };

        let has_category = rget("category").is_some();
        let has_action = rget("action").is_some();
        if has_category == has_action {
            return Err(format!(
                "[config] rule #{i} ({name}) must set exactly one of `category` or `action`."
            ));
        }
        let action = if let Some(cat) = rget("category").and_then(as_str) {
            Action::Category(cat.to_string())
        } else {
            let act = rget("action").and_then(as_str).unwrap_or_default();
            if act != "merchant_lookup" {
                return Err(format!(
                    "[config] rule #{i} ({name}) has unknown action `{act}` (only `merchant_lookup` is supported)."
                ));
            }
            let fallback = rget("fallback").and_then(as_str).ok_or_else(|| {
                format!(
                    "[config] rule #{i} ({name}) uses `action: merchant_lookup` but is missing a `fallback` category."
                )
            })?;
            Action::MerchantLookup {
                fallback: fallback.to_string(),
            }
        };
        rules.push(Rule { name, when, action });
    }

    let merchants_mapping = get("merchants").unwrap().as_mapping().ok_or_else(|| {
        format!("[config] `merchants` in {path} must be a mapping.")
    })?;
    let mut merchants = Vec::new();
    for (k, v) in merchants_mapping {
        let key = k
            .as_str()
            .ok_or_else(|| format!("[config] merchant keys must be strings: {k:?}"))?
            .to_string();
        let cat = v
            .as_str()
            .ok_or_else(|| format!("[config] merchant `{key}` must map to a category string."))?
            .to_string();
        merchants.push((key, cat));
    }

    Ok(Config {
        internal_keywords,
        rules,
        merchants,
        default_category: get("default_category")
            .and_then(as_str)
            .unwrap_or("Other")
            .to_string(),
    })
}

/// Load `exceptions.yaml`. Missing file → empty list (feature off).
pub fn load_exceptions(path: &Path) -> Result<Vec<ExceptionRule>, ConfigError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(path)?;
    let root: serde_yaml::Value =
        serde_yaml::from_str(&text).map_err(ConfigError::Yaml)?;
    let Some(mapping) = root.as_mapping() else {
        return Err(ConfigError::Custom(
            "must be a YAML mapping at the top level".to_string(),
        ));
    };
    let empty = serde_yaml::Value::Sequence(Vec::new());
    let seq = mapping
        .get(serde_yaml::Value::String("exceptions".to_string()))
        .unwrap_or(&empty)
        .as_sequence()
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::new();
    for (i, v) in seq.iter().enumerate() {
        let m = v
            .as_mapping()
            .ok_or_else(|| ConfigError::Custom(format!("entry #{i} is not a mapping")))?;
        let get = |k: &str| m.get(serde_yaml::Value::String(k.to_string()));
        let desc_contains = get("desc_contains")
            .and_then(as_str)
            .ok_or_else(|| ConfigError::Custom(format!("entry #{i} missing required `desc_contains`")))?
            .to_string();
        let reason = get("reason")
            .and_then(as_str)
            .ok_or_else(|| ConfigError::Custom(format!("entry #{i} missing required `reason`")))?
            .to_string();
        let date = get("date").and_then(as_str).map(str::to_string);
        let date_range = get("date_range").and_then(as_str_vec).and_then(|v| {
            if v.len() == 2 {
                Some((v[0].clone(), v[1].clone()))
            } else {
                None
            }
        });
        let amount = get("amount").and_then(serde_yaml::Value::as_f64);
        let min_abs_amount = get("min_abs_amount").and_then(serde_yaml::Value::as_f64);
        out.push(ExceptionRule {
            desc_contains,
            reason,
            date,
            date_range,
            amount,
            min_abs_amount,
        });
    }
    Ok(out)
}
