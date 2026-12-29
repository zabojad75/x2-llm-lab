@echo off
REM llmnpu Panel Launcher - Windows 11 ARM64
echo.
echo =================================================
echo     llmnpu Panel Launcher
echo =================================================
echo.

REM Check if WSL is installed
where wsl >nul 2>&1
if %errorlevel% neq 0 (
    echo ERROR: WSL not found. Install WSL2 with Ubuntu first.
    echo See: https://learn.microsoft.com/en-us/windows/wsl/install
    pause
    exit /b 1
)

REM Check if project exists
if not exist "%USERPROFILE%\llmnpu" (
    echo ERROR: llmnpu project not found at %USERPROFILE%\llmnpu
    pause
    exit /b 1
)

echo Starting Open WebUI backend (needed for embedded UI)...
start "" /min wsl -e bash -lc "bash ~/llmnpu/scripts/openwebui.sh"

echo Starting llmnpu Panel server (Rust llmnpu-panel)...
start "" /min wsl -e bash -lc "bash ~/llmnpu/scripts/start_panel.sh"

echo Waiting for Rust panel (up to 60s)...
powershell -NoProfile -Command "1..60 | ForEach-Object { try { (Invoke-WebRequest -UseBasicParsing http://127.0.0.1:8188/ -TimeoutSec 2 | Out-Null); exit 0 } catch { Start-Sleep 1 } }; exit 1"
if %errorlevel% equ 0 (
    echo Opening embedded UI...
    start "" http://localhost:8188/panel
    echo.
    echo Rust panel started on :8188. Log: ~/llmnpu/logs/panel.log
    echo Open WebUI log: ~/llmnpu/logs/openwebui.log
    pause
) else (
    echo ERROR: Panel did not respond on 127.0.0.1:8188 within 60s.
    echo Check WSL log: ~/llmnpu/logs/panel.log via: wsl cat ~/llmnpu/logs/panel.log
    pause
    exit /b 1
)
