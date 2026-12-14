@echo off
rem Short wrapper: `ledger --watch` instead of `cargo run -p server -- --watch`.
rem Passes every flag through (--check, --month, --port, --dev, ...).
cargo run -p server -- %*
