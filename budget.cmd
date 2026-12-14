@echo off
rem One-command dashboard: `budget` (flags pass through, e.g. `budget --watch`).
rem Rebuilds the embedded UI when its sources changed, then runs the
rem full pipeline and serves + auto-opens the dashboard at 127.0.0.1:8787.
setlocal
cd /d "%~dp0"

rem Rebuild ui/dist if it is missing or older than any UI source.
powershell -NoProfile -Command "$stale = -not (Test-Path 'ui/dist/index.html'); if (-not $stale) { $newest = Get-ChildItem -Recurse 'ui/src','ui/index.html','ui/vite.config.ts','ui/package.json' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime | Select-Object -Last 1; if ($newest) { $stale = $newest.LastWriteTime -gt (Get-Item 'ui/dist/index.html').LastWriteTime } }; if ($stale) { exit 1 } else { exit 0 }"
if errorlevel 1 (
  pushd ui
  if not exist node_modules (
    call npm install
    if errorlevel 1 goto :failui
  )
  call npm run build
  if errorlevel 1 goto :failui
  popd
)

cargo run -p server -- %*
exit /b 0

:failui
popd 2>nul
echo budget: UI build failed - Node.js 18+ and npm are required for the first build.
exit /b 1
