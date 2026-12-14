//! Golden parity: the Rust engine must reproduce the pinned reference in
//! `tests/golden/` — numbers to the cent, membership and text identical.
//! Originally frozen Python output; regenerated 2026-10-23 from the Rust
//! engine when flatmate rent-share attribution changed (see
//! `maybe_update_golden`). Transactions compare as multisets: pandas'
//! quicksort tie order within equal |Amount| is not a contract.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load_golden(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    serde_json::from_str(&text).expect("golden JSON parses")
}

/// Deliberate golden regeneration: `UPDATE_GOLDEN=1 cargo test -p engine`.
/// Goldens were last regenerated when flatmate rent-share attribution
/// changed (orphan shares → Internal Transfer, share bucketed into the
/// payment's month) — the Python reference no longer matches by design;
/// the files pin the current engine instead.
fn maybe_update_golden(name: &str, value: &Value) {
    if std::env::var("UPDATE_GOLDEN").is_ok() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden")
            .join(name);
        let text = serde_json::to_string_pretty(value).expect("golden serialises");
        std::fs::write(&path, text).expect("golden writes");
    }
}

/// Private local inputs: your `categories.yaml` / `exceptions.yaml` and the
/// frozen statement fixture. None of them are committed, so on a fresh
/// clone the parity tests skip instead of failing.
struct LocalInputs {
    config: engine::config::Config,
    exceptions: Vec<engine::config::ExceptionRule>,
    rows: Vec<engine::types::RawRow>,
}

fn local_inputs() -> Option<LocalInputs> {
    let root = repo_root();
    let paths = [
        root.join("categories.yaml"),
        root.join("exceptions.yaml"),
        root.join("crates/engine/tests/fixtures/parity_statement.csv"),
        root.join("crates/engine/tests/golden/golden_dashboard.json"),
        root.join("crates/engine/tests/golden/golden_insights.json"),
    ];
    if let Some(missing) = paths.iter().find(|p| !p.exists()) {
        eprintln!("skipped: private parity inputs not present ({})", missing.display());
        return None;
    }
    let config = engine::config::load_config(&paths[0]).expect("categories.yaml loads");
    let exceptions = engine::config::load_exceptions(&paths[1]).expect("exceptions.yaml loads");
    let rows = engine::load_merged(&[&paths[2]]).expect("statement CSV loads");
    Some(LocalInputs { config, exceptions, rows })
}

fn run_engine(inp: &LocalInputs) -> Value {
    engine::run_pipeline(
        inp.rows.clone(),
        &inp.config,
        &inp.exceptions,
        "1970-01-01 00:00:00",
    )
    .dashboard
}

/// Canonical signature for a transaction (identity independent of array order).
fn tx_signature(v: &Value) -> String {
    let o = v.as_object().expect("tx is object");
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        o["date"], o["description"], o["category"], o["product"], o["type"],
        o["amount"].as_f64().unwrap_or(0.0),
        o["fee"].as_f64().unwrap_or(0.0),
        o["is_exception"], o["exception_reason"], o["is_refund"], o["is_refunded"],
    )
}

#[derive(Default)]
struct DiffReport {
    mismatches: Vec<String>,
    near_misses: usize,
}

impl DiffReport {
    fn fail(&mut self, path: String, a: &Value, b: &Value) {
        self.mismatches.push(format!("{path}: golden={a} rust={b}"));
    }
}

const TOL: f64 = 0.01;

fn is_tx_array(path: &str) -> bool {
    path.ends_with(".transactions")
}

fn diff(a: &Value, b: &Value, path: &str, rep: &mut DiffReport) {
    match (a, b) {
        (Value::Object(oa), Value::Object(ob)) => {
            for (k, va) in oa {
                let vb = ob.get(k);
                match vb {
                    None => rep.mismatches.push(format!("{path}.{k}: missing in rust")),
                    Some(vb) => diff(va, vb, &format!("{path}.{k}"), rep),
                }
            }
            for k in ob.keys() {
                if !oa.contains_key(k) {
                    rep.mismatches.push(format!("{path}.{k}: extra in rust"));
                }
            }
        }
        (Value::Array(aa), Value::Array(ab)) => {
            if is_tx_array(path) {
                // Multiset compare by signature + matched pair: pandas'
                // quicksort tie order within equal |Amount| is not a
                // contract, and identical-signature rows may pair with
                // different (but equivalent) matches.
                let sig = |v: &Value| {
                    format!(
                        "{}|{}",
                        tx_signature(v),
                        v["matched_pair_date"].as_str().unwrap_or("-")
                    )
                };
                let mut sa: BTreeMap<String, usize> = BTreeMap::new();
                let mut sb: BTreeMap<String, usize> = BTreeMap::new();
                for v in aa {
                    *sa.entry(sig(v)).or_insert(0) += 1;
                }
                for v in ab {
                    *sb.entry(sig(v)).or_insert(0) += 1;
                }
                if sa != sb {
                    let only_golden: Vec<String> = sa
                        .iter()
                        .filter(|(k, c)| sb.get(*k) != Some(c))
                        .map(|(k, _)| k.chars().take(90).collect())
                        .collect();
                    let only_rust: Vec<String> = sb
                        .iter()
                        .filter(|(k, c)| sa.get(*k) != Some(c))
                        .map(|(k, _)| k.chars().take(90).collect())
                        .collect();
                    rep.mismatches.push(format!(
                        "{path}: transaction multiset (incl. matched_pair_date) differs\n  golden-only: {only_golden:?}\n  rust-only:   {only_rust:?}"
                    ));
                }
                return;
            }
            if aa.len() != ab.len() {
                rep.fail(path.to_string(), &Value::from(aa.len()), &Value::from(ab.len()));
                return;
            }
            for (i, (va, vb)) in aa.iter().zip(ab.iter()).enumerate() {
                diff(va, vb, &format!("{path}[{i}]"), rep);
            }
        }
        (Value::Number(na), Value::Number(nb)) => {
            let (fa, fb) = (na.as_f64().unwrap_or(0.0), nb.as_f64().unwrap_or(0.0));
            if fa != fb {
                if (fa - fb).abs() <= TOL {
                    rep.near_misses += 1;
                } else {
                    rep.fail(path.to_string(), a, b);
                }
            }
        }
        _ => {
            if a != b {
                rep.fail(path.to_string(), a, b);
            }
        }
    }
}

#[test]
fn dashboard_matches_python_golden() {
    let Some(inp) = local_inputs() else { return };
    let golden = load_golden("golden_dashboard.json");
    let ours = run_engine(&inp);
    maybe_update_golden("golden_dashboard.json", &ours);

    let mut rep = DiffReport::default();
    let mut g = golden.clone();
    let mut o = ours.clone();
    // Timestamps differ by design.
    for v in [&mut g, &mut o] {
        if let Some(m) = v.as_object_mut() {
            m.insert("generated_at".into(), Value::Null);
        }
        if let Some(meta) = v.get_mut("meta").and_then(|m| m.as_object_mut()) {
            meta.insert("generated_at".into(), Value::Null);
        }
        if let Some(ins) = v.get_mut("insights").and_then(|m| m.as_object_mut()) {
            ins.insert("generated_at".into(), Value::Null);
        }
    }
    diff(&g, &o, "", &mut rep);

    assert!(
        rep.mismatches.is_empty(),
        "parity failures ({}):\n{}",
        rep.mismatches.len(),
        rep.mismatches.join("\n")
    );
    println!("near-misses (≤ €{TOL}): {}", rep.near_misses);
}

#[test]
fn insights_match_python_golden() {
    let Some(inp) = local_inputs() else { return };
    let golden = load_golden("golden_insights.json");
    let out = engine::run_pipeline(inp.rows, &inp.config, &inp.exceptions, "1970-01-01 00:00:00");
    maybe_update_golden("golden_insights.json", &out.insights);

    let g = golden["months"].as_object().unwrap();
    let o = out.insights["months"].as_object().unwrap();
    assert_eq!(g.len(), o.len(), "same month count");
    for (mk, gm) in g {
        let om = &o[mk.as_str()];
        assert_eq!(
            gm["headline"].as_str().unwrap(),
            om["headline"].as_str().unwrap(),
            "headline mismatch in {mk}"
        );
        let gb = gm["bullets"].as_array().unwrap();
        let ob = om["bullets"].as_array().unwrap();
        assert_eq!(gb.len(), ob.len(), "bullet count in {mk}");
        for (i, (b1, b2)) in gb.iter().zip(ob.iter()).enumerate() {
            assert_eq!(
                b1.as_str().unwrap(),
                b2.as_str().unwrap(),
                "bullet {i} mismatch in {mk}\n  golden: {}\n  rust:   {}",
                b1.as_str().unwrap(),
                b2.as_str().unwrap()
            );
        }
    }
}
