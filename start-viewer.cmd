@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if not defined STAR_PORT set "STAR_PORT=8765"
if not defined STAR_DIST_DIR set "STAR_DIST_DIR=%CD%\frontend\dist"
if not exist "%STAR_DIST_DIR%\index.html" (
  echo Missing frontend build. Extract the complete Windows artifact or run npm.cmd --prefix frontend run build.
  goto failed
)
if exist "bin\star-server.exe" (
  "bin\star-server.exe" --open
) else (
  cargo run --release --locked -p star-server -- --open
)
if not errorlevel 1 exit /b 0
:failed
echo Could not start star-server. Check the build and STAR_PORT.
pause
exit /b 1
