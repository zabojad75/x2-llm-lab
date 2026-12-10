@echo off
REM llmnpu Start All - GPU + NPU + Open WebUI + Panel (Windows 11 ARM64)
REM Usage: start_all.bat [model-key]  (default: 30b, see serve_gpu.bat)
REM GPU must start BEFORE the CPU lane: serve_gpu refuses to start when an
REM unknown llama-server holds a port, and the CPU lane is one such server.
echo.
echo =================================================
echo     llmnpu Start All (GPU + CPU + NPU + WebUI + Panel)
echo =================================================
echo.
where wsl >nul 2>&1
if %errorlevel% neq 0 (
    echo ERROR: WSL not found. Install WSL2 with Ubuntu first.
    pause
    exit /b 1
)
if not exist "%USERPROFILE%\llmnpu" (
    echo ERROR: llmnpu project not found at %USERPROFILE%\llmnpu
    pause
    exit /b 1
)

set MODELKEY=%1
if "%MODELKEY%"=="" set MODELKEY=30b

echo [1/7] Refreshing NAT gateway IP...
start "" /min wsl -e bash -lc "bash ~/llmnpu/scripts/fix_hostip.sh >/dev/null 2>&1"

echo [2/7] Starting GPU server (%MODELKEY%, windowless)...
cmd /c "%USERPROFILE%\llmnpu\scripts\serve_gpu.bat" %MODELKEY%
ping -n 3 127.0.0.1 >nul

echo [3/7] Starting CPU server (Unsloth build, windowless)...
cmd /c "%USERPROFILE%\llmnpu\scripts\unsloth_serve.bat"
ping -n 3 127.0.0.1 >nul

echo [4/7] Starting NPU server (windowless)...
cmd /c "%USERPROFILE%\llmnpu\scripts\serve_npu.bat"
ping -n 3 127.0.0.1 >nul

echo [5/7] Starting Open WebUI + Panel in WSL...
start "" /min wsl -e bash -lc "bash ~/llmnpu/scripts/openwebui.sh"
start "" /min wsl -e bash -lc "bash ~/llmnpu/scripts/start_panel.sh"

echo [6/7] Starting dictation server (NPU whisper, else whisper.cpp)...
set STTBASE=%USERPROFILE%\whisper-server
if not exist "%STTBASE%\scripts\serve_stt.bat" (
    echo WARNING: whisper-server missing at %STTBASE% ^(dictation hotkey will not work^)
    goto :after_stt
)
if not exist "%STTBASE%\npu\serve_npu.bat" goto :stt_cpp

REM The NPU graph is the fast path (~1 s per take against ~13 s on the CPU), so it
REM goes first and the client follows it. serve_npu.bat is idempotent: an already
REM running server is left alone.
cmd /c "%STTBASE%\npu\serve_npu.bat"
echo Waiting for the NPU server on :18791 (up to 90s, graphs load on first use)...
powershell -NoProfile -Command "1..90 | %% { try { (Invoke-WebRequest -UseBasicParsing http://127.0.0.1:18791/ -TimeoutSec 2 | Out-Null); exit 0 } catch { Start-Sleep 1 } }; exit 1"
REM `goto` inside a parenthesised block makes cmd report "was unexpected at this
REM time", so the fallback decision is a flag and the jump happens at top level.
set NPU_FAILED=
if errorlevel 1 set NPU_FAILED=1
if defined NPU_FAILED echo WARNING: NPU server did not answer on :18791 - falling back to whisper.cpp
if defined NPU_FAILED goto :stt_cpp
cmd /c "%STTBASE%\scripts\start_dictate_url.bat" http://127.0.0.1:18791/v1/audio/transcriptions
goto :after_stt

:stt_cpp
echo Starting whisper.cpp STT on :18790 instead...
cmd /c "%STTBASE%\scripts\serve_stt.bat"
cmd /c "%STTBASE%\scripts\start_dictate_url.bat" http://127.0.0.1:18790/v1/audio/transcriptions

:after_stt
ping -n 3 127.0.0.1 >nul

echo [7/7] Waiting for panel (up to 60s)...
powershell -NoProfile -Command "1..60 | ForEach-Object { try { (Invoke-WebRequest -UseBasicParsing http://127.0.0.1:8188/ -TimeoutSec 2 | Out-Null); exit 0 } catch { Start-Sleep 1 } }; exit 1"
if %errorlevel% equ 0 (
    echo Checking Open WebUI backend ^(up to 60s, non-fatal^)...
    powershell -NoProfile -Command "1..60 | ForEach-Object { try { (Invoke-WebRequest -UseBasicParsing http://127.0.0.1:3000/health -TimeoutSec 2 | Out-Null); exit 0 } catch { Start-Sleep 1 } }; exit 1"
    if %errorlevel% neq 0 (
        echo WARNING: Open WebUI not up yet on :3000 - panel will show 502 until it boots.
        echo Watch: wsl tail -f ~/llmnpu/logs/openwebui.log
    )
    echo Opening embedded UI...
    start "" http://localhost:8188/panel
    echo.
    echo GPU log: %USERPROFILE%\llmnpu\logs\llama_server.log
    echo CPU log: %USERPROFILE%\llmnpu\logs\cpu_server.log
    echo NPU log: %USERPROFILE%\llmnpu\logs\geniex_server.log
    echo Dictation log: %USERPROFILE%\whisper-server\logs\whisper_server.log
    echo Panel: ~/llmnpu/logs/panel.log, Open WebUI: ~/llmnpu/logs/openwebui.log
    pause
) else (
    echo ERROR: Panel did not respond on 127.0.0.1:8188 within 60s.
    echo Check WSL log via: wsl cat ~/llmnpu/logs/panel.log
    pause
    exit /b 1
)
