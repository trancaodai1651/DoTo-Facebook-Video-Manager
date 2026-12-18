@echo off
cd /d "%~dp0"
start "DoTo Web" "%~dp0doto-local.exe" --web
timeout /t 2 /nobreak >nul
start "" "http://127.0.0.1:14731/"
