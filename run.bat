@echo off
setlocal
cd /d "%~dp0"
set SERVER_PORT=8081
cargo run --locked --release
