# Ledger

A local, offline personal-finance dashboard for Revolut statements: a Rust
engine that ingests CSV exports, classifies every row with a YAML rule file,
nets refunds and housemate rent shares, detects recurring payments, and
serves the result to a React UI through a tiny axum server. Nothing leaves
your machine — no accounts, no cloud, no API keys.

```
statements/*.csv ──▶ engine (load → clean → classify → refunds → exceptions
categories.yaml ──▶         → aggregate → recurring → insights → payload)
exceptions.yaml ──▶              │
profile.yaml ─────▶               ▼
                        ledger server (axum, UI embedded in the binary)
                                   │  /api/dashboard   /api/health
                                   ▼
                        ui/ (Vite + React 19 + TypeScript, hand-built SVG charts)
```

Rust does every computation; the UI only renders.

## Quick start

Requirements: Rust stable, Node.js 18+ (first UI build only).

1. **Copy the config templates** and edit them for your own statement:

   | Template | Copy to | What it holds |
   |---|---|---|
   | `categories.example.yaml` | `categories.yaml` | Classification rules + merchant substrings |
   | `exceptions.example.yaml` | `exceptions.yaml` | One-off flags (trips, big orders) |
   | `profile.example.yaml` | `profile.yaml` | Goals, budgets, employment timeline, personal tax notes |

2. **Export your statement** from Revolut (**More → Statement → Excel CSV**)
   into `statements/`. Older exports can stay — overlapping rows are deduplicated.

3. **Run it**

   ```
   cargo run -p server            # or `ledger` / `budget` on Windows (see below)
   ```

   The server rebuilds nothing itself: run `cd ui && npm install && npm run build`
   once so the UI bundle exists (`ui/dist/`, embedded into the binary at compile
   time), then `cargo run -p server`. It serves `http://127.0.0.1:8787` and
   auto-opens your browser.

On Windows, two wrappers live in the repo root: `ledger` passes flags straight
to `cargo run -p server`, and `budget` additionally rebuilds `ui/dist` when a
UI source file changed since the last build.

## CLI

```
ledger [--port 8787] [--watch] [--check] [--csv path] [--config categories.yaml]
       [--exceptions exceptions.yaml] [--profile profile.yaml]
       [--month YYYY-MM] [--no-open] [--dev]
```

| Flag | What it does |
|---|---|
| `--watch` | Re-run the pipeline when `statements/`, the YAML configs or the profile change; the UI follows automatically. |
| `--check` | Data-quality report only (uncategorised spend %, top unmatched merchants). No server. |
| `--csv path` | Use one explicit CSV instead of everything in `statements/`. |
| `--month 2026-06` | Preselect this month in the UI. Fails loudly if missing. |
| `--dev` | Serve `/api` only — pair with `npm run dev` in `ui/` (Vite proxies `/api`). |
| `--no-open` | Don't auto-open the browser. |

## The dashboard

Eight views, one page: sticky topbar (view nav, live balances, month picker), a
KPI row with month-over-month deltas, and the active view below.

- **Overview** — where-it-went donut, income-vs-expenses tiles, savings trend
  (balance / rate / expenses), precomputed insight band.
- **Categories** — month-over-month deltas with rent netting and refund
  annotations; click any category to drill into its transactions.
- **Recurring** — detected subscriptions (cadence, new/price-change flags) and
  the recurring-vs-one-off split.
- **Transactions** — search, min-€ filter, account filter, sortable columns,
  badges for one-offs/refunds, CSV export.
- **Merchants** — presets + autocomplete over the whole statement, stats and a
  per-month trend for any selection.
- **Tax** — Irish relief cards with revenue.ie sources and a `verified_on`
  date, plus your employment timeline. Personal figures are layered in from
  `profile.yaml` → `tax_notes`.
- **Goals** — emergency fund (months of income), savings-rate target, sinking
  funds. Driven by `profile.yaml`.
- **Budgets** — per-category monthly targets vs actual (one-offs excluded).

Month selection is a year-grouped dropdown (calendar grid). Toggles:
**Compare** (previous-month deltas) and **Exclude one-offs** (typical-month
view). Keyboard: `←`/`→` months, `/` search. Every control is a URL hash deep
link (`#month=2026-06&view=overview`).

Design tokens (`ui/src/tokens.ts`) are the single source of visual truth: a
dark Onyx base, a warm hero accent, sans for words, mono for figures, 4/8pt
grid, one radius scale. Fonts are bundled — no network requests at runtime.

## Configuration files

| File | Purpose |
|---|---|
| `categories.yaml` | Classification: ordered rules + merchant substrings, first match wins. Edit to reclassify anything — no code changes. |
| `exceptions.yaml` | One-off flags (trips, big orders) for the **Exclude one-offs** toggle. Each entry needs a `reason` and a `desc_contains`; `date` / `amount` / `date_range` narrow the match. |
| `profile.yaml` | Your targets: emergency-fund months, savings-rate target, sinking funds, budget targets, employment timeline, and `tax_notes` that personalise the Tax cards. |
| `statements/` | Revolut CSV exports. |

Rule schema and the housemate-share convention are documented at the top of
`categories.example.yaml`.

### Rent netting (housemate share)

If you pay the whole rent and a housemate transfers their share back, add a
rule that files incoming transfers from them under `Rent`. The engine then
pairs each share with the rent payment that precedes it by ≤35 days and nets
the two, so **Rent reads as your share, not the gross**. A share with no rent
payment in that window is an orphan and becomes an internal transfer, excluded
from cash flow. Until the share lands in the current month, Rent shows the
full gross.

### Definitions used by the engine

- `Product = Deposit` rows are the interest-earning Instant Access Savings.
- `Product = Savings` rows are a pass-through pocket staging salary and rent.
- Movements matching `pocket` / `instant access savings` are internal transfers
  — excluded from every cash-flow figure.
- `Fee` is a real cost even when `Amount` is 0.00. Counted everywhere.

## Privacy

This repo is built to hold real financial data without leaking it:

- `statements/`, `categories.yaml`, `exceptions.yaml`, `profile.yaml`, the
  frozen statement fixture and the golden files are **gitignored**. The
  committed `*.example.yaml` files are templates with no personal data.
- Tax relief cards in `crates/engine/src/tax_reliefs.json` carry only generic
  figures; anything personal goes in `profile.yaml` → `tax_notes`.
- No network access at runtime: the server binds `127.0.0.1`, fonts are
  bundled, and there are no API keys or environment variables.

## Tests

```
cargo test --workspace
```

- **Unit tests** (engine): CSV loading, dedup, rule ordering, refund matching,
  recurring cadence, stats helpers. They use the committed `mini.csv` fixture
  and `categories.example.yaml`, so they pass on a fresh clone.
- **Golden parity tests** (`crates/engine/tests/parity.rs`): freeze the full
  dashboard payload and insights for a real statement. They need your private
  fixture (`crates/engine/tests/fixtures/parity_statement.csv`), goldens and
  YAML configs; when those are absent the tests skip with a message rather
  than fail. After an intended semantics change, regenerate deliberately:

  ```
  UPDATE_GOLDEN=1 cargo test -p engine   # rewrites tests/golden/*.json
  cargo test -p engine                   # must now pass
  ```

### Development

```
cargo test --workspace
cd ui && npm run build            # tsc + Vite bundle (embedded by the server)
cargo run -p server -- --dev      # terminal 1: API on 8787
cd ui && npm run dev              # terminal 2: Vite on 5173, proxies /api
```

### Notes for Windows (GNU toolchain)

If you build on `x86_64-pc-windows-gnu`, rustup's self-contained `dlltool`
can't build raw-dylib import libraries (no assembler). Install MSYS2
mingw-w64 binutils and point rustc at its dlltool via a machine-local
`.cargo/config.toml` (gitignored):

```
[target.x86_64-pc-windows-gnu]
rustflags = ["-C", "dlltool=<path to mingw-w64 binutils>/dlltool.exe"]
```

Not needed on the MSVC toolchain.
