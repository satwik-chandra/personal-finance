//! `ledger` — serves the analysis engine and the embedded React UI.

mod api;
mod static_files;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context, Result};
use clap::Parser;
use parking_lot::RwLock;
use serde_json::Value;

/// Ledger — personal finance dashboard. Rust backend, React UI.
#[derive(Parser, Debug)]
#[command(name = "ledger", version, about, long_about = None)]
struct Args {
    /// Port to serve on.
    #[arg(long, default_value_t = 8787)]
    port: u16,

    /// Use one explicit CSV instead of everything in statements/.
    #[arg(long)]
    csv: Option<PathBuf>,

    /// Classification rules (merchant/rule YAML).
    #[arg(long, default_value = "categories.yaml")]
    config: PathBuf,

    /// One-off exception rules; missing file = feature off.
    #[arg(long, default_value = "exceptions.yaml")]
    exceptions: PathBuf,

    /// Goals/budgets profile (targets, sinking funds, tax timeline).
    #[arg(long, default_value = "profile.yaml")]
    profile: PathBuf,

    /// Preselect this month (YYYY-MM) in the UI.
    #[arg(long)]
    month: Option<String>,

    /// Data-quality report only: no server, no UI.
    #[arg(long)]
    check: bool,

    /// Don't auto-open the browser after starting.
    #[arg(long)]
    no_open: bool,

    /// Re-run the pipeline when statements/ or the YAML configs change.
    #[arg(long)]
    watch: bool,

    /// Development mode: serve /api only. Run `npm run dev` in ui/ —
    /// Vite (5173) proxies /api calls here.
    #[arg(long)]
    dev: bool,
}

/// Shared, swappable pipeline payload.
pub type SharedPayload = Arc<RwLock<Value>>;

fn find_csvs(explicit: &Option<PathBuf>) -> Result<Vec<PathBuf>> {
    if let Some(p) = explicit {
        if !p.exists() {
            bail!("--csv {} not found", p.display());
        }
        return Ok(vec![p.clone()]);
    }
    let dir = Path::new("statements");
    if !dir.is_dir() {
        bail!(
            "no statements/ directory found — drop your Revolut CSV exports there, \
             or pass --csv <file>"
        );
    }
    let mut csvs: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("csv")))
        .collect();
    csvs.sort();
    if csvs.is_empty() {
        bail!("statements/ contains no CSV files");
    }
    Ok(csvs)
}

/// Run the whole pipeline; returns (dashboard payload, classified rows,
/// aggregates) for quality reporting.
fn run_pipeline(args: &Args) -> Result<(Value, Vec<engine::types::TxRow>)> {
    let csvs = find_csvs(&args.csv)?;
    let config = engine::config::load_config(&args.config)
        .map_err(anyhow::Error::msg)?;
    let exceptions = engine::config::load_exceptions(&args.exceptions)?;
    let rows = engine::load_merged(&csvs.iter().map(|p| p.as_path()).collect::<Vec<_>>())
        .context("loading statements")?;

    let cleaned = engine::classify::clean(rows);
    let mut classified = engine::classify::classify(&config, cleaned);
    engine::classify::align_rent(&mut classified);
    engine::refunds::match_refunds(&mut classified);
    engine::refunds::tag_exceptions(&mut classified, &exceptions);
    let agg = engine::aggregate::aggregate(&classified);

    let generated_at = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let mut out = engine::run_pipeline_rows(&classified, &agg, &generated_at);

    // Goals + budgets from profile.yaml (missing file → feature off).
    match engine::profile::load_profile(&args.profile) {
        Ok(Some(profile)) => engine::attach_profile(&mut out.dashboard, &profile),
        Ok(None) => {}
        Err(e) => bail!("{e}"),
    }

    // Sanity: every invariant must hold (same €0.01 tolerance as Python).
    let total_expense = out.dashboard["overall"]["total_expense"].as_f64().unwrap_or(0.0);
    let total_income = out.dashboard["overall"]["total_income"].as_f64().unwrap_or(0.0);
    if let Err(errors) = engine::quality::sanity_checks(&out.dashboard, total_expense, total_income) {
        bail!("[sanity] invariant(s) failed:\n{errors}");
    }

    Ok((out.dashboard, classified))
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let (payload, classified) = run_pipeline(&args)?;
    let payload: SharedPayload = Arc::new(RwLock::new(payload));

    // --month: validate against the data; preselect in the UI.
    if let Some(month) = &args.month {
        let months: Vec<String> = {
            let p = payload.read();
            p["meta"]["months"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        };
        if !months.contains(month) {
            let available = if months.is_empty() {
                "(none)".to_string()
            } else {
                months.join(", ")
            };
            bail!("--month {month} is not in the data. Available months: {available}");
        }
        let mut w = payload.write();
        if let Some(meta) = w["meta"].as_object_mut() {
            meta.insert("initial_month".into(), Value::from(month.clone()));
        }
    }

    // --check: report quality and exit before serving.
    if args.check {
        let (months, total_spend) = {
            let p = payload.read();
            let months: Vec<String> = p["meta"]["months"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            (months, p["overall"]["total_expense"].as_f64().unwrap_or(0.0))
        };
        for line in engine::quality::data_quality_report(&classified, total_spend, &months) {
            println!("{line}");
        }
        return Ok(());
    }

    // --watch: re-run the pipeline on changes to statements/ + YAML configs.
    if args.watch {
        let state = payload.clone();
        let cfg_path = args.config.clone();
        let exc_path = args.exceptions.clone();
        let profile_path = args.profile.clone();
        let csv_arg = args.csv.clone();
        std::thread::spawn(move || {
            use notify::Watcher;
            let (tx, rx) = std::sync::mpsc::channel();
            let Ok(mut watcher) = notify::recommended_watcher(move |res| {
                if let Ok(event) = res {
                    let _ = tx.send(event);
                }
            }) else {
                eprintln!("[watch] filesystem watcher unavailable on this platform");
                return;
            };
            let _ = watcher.watch(Path::new("statements"), notify::RecursiveMode::Recursive);
            let _ = watcher.watch(&cfg_path, notify::RecursiveMode::NonRecursive);
            if exc_path.exists() {
                let _ = watcher.watch(&exc_path, notify::RecursiveMode::NonRecursive);
            }
            if profile_path.exists() {
                let _ = watcher.watch(&profile_path, notify::RecursiveMode::NonRecursive);
            }
            eprintln!(
                "[watch] watching statements/, {}, {} and {}",
                cfg_path.display(),
                exc_path.display(),
                profile_path.display()
            );
            let mut args = Args {
                port: 0,
                csv: csv_arg,
                config: cfg_path,
                exceptions: exc_path,
                profile: profile_path,
                month: None,
                check: false,
                no_open: true,
                watch: false,
                dev: false,
            };
            while rx.recv().is_ok() {
                // Editors fire several events per save; drain the backlog.
                while rx.try_recv().is_ok() {}
                std::thread::sleep(std::time::Duration::from_millis(200));
                match run_pipeline(&args) {
                    Ok((new_payload, _)) => {
                        let mut w = state.write();
                        *w = new_payload;
                        eprintln!("[watch] pipeline re-run — payload refreshed");
                    }
                    Err(e) => eprintln!("[watch] re-run failed: {e:#}"),
                }
                args.month = None;
            }
        });
    }

    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], args.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let app = api::router(args.dev, payload.clone());

    let n_statements = find_csvs(&args.csv)?.len();
    eprintln!("Ledger v{} — http://{addr}  ({n_statements} statements)", engine::VERSION);
    if args.dev {
        eprintln!("dev mode: API only. Run `npm run dev` in ui/ (proxies /api here).");
    } else if !args.no_open {
        open_browser(&format!("http://{addr}"));
    }

    axum::serve(listener, app).await?;
    Ok(())
}

/// Best-effort browser open; never fails the server.
fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("cmd")
        .args(["/c", "start", "", url])
        .spawn();

    #[cfg(not(target_os = "windows"))]
    let result = std::process::Command::new("xdg-open")
        .arg(url)
        .spawn();

    if let Err(e) = result {
        eprintln!("note: could not open browser ({e}); visit {url} manually");
    }
}
