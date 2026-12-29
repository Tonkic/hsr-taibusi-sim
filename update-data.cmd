@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if exist "bin\star-cli.exe" (
  "bin\star-cli.exe" data update
) else (
  cargo run --release --locked -p star-cli -- data update
)
if errorlevel 1 (
  echo Update failed. Check the active release with star-cli data status before retrying.
  pause
  exit /b 1
)
echo Data checked. Reload the workbench to use the current catalog.
pause
