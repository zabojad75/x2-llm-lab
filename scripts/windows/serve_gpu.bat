@echo off
REM Serve a GGUF model on Adreno GPU via llama-server (OpenAI-compatible API on :8081)
REM Usage: serve_gpu.bat [model-key] [ctx-size]
REM   model-key: 30b | 20b (default) | 8b | 12b | 1.5b | gemma | devstral (32K ctx default)
REM   ctx-size:  default 16384 (devstral: 32768)
REM The server runs with NO window (no console, no taskbar entry).
setlocal
set BASE=%USERPROFILE%\llmnpu
set MODELS=%BASE%\models
set PORT=8081
set CTX=%2
if "%CTX%"=="" set CTX=16384
if /I "%1"=="devstral" if "%2"=="" set CTX=32768

set MODEL=
set ALIAS=
if /I "%1"=="20b"  set MODEL=%MODELS%\gpt-oss-20b-Q4_0.gguf& set ALIAS=gpt-oss-20b
if /I "%1"=="8b"   set MODEL=%MODELS%\qwen3-8b-Q5_0.gguf& set ALIAS=qwen3-8b
if /I "%1"=="12b"  set MODEL=%MODELS%\mistral-nemo-12b-Q4_0.gguf& set ALIAS=mistral-nemo-12b
if /I "%1"=="1.5b" set MODEL=%MODELS%\qwen2.5-coder-1.5b-Q4_0.gguf& set ALIAS=qwen2.5-coder-1.5b
if /I "%1"=="30b"  set MODEL=%MODELS%\qwen3-coder-30b-Q4_0.gguf& set ALIAS=qwen3-coder-30b
if /I "%1"=="gemma" set MODEL=%MODELS%\gemma-4-26B-A4B-it-Q4_0.gguf& set ALIAS=gemma-4-26B-A4B-it& set EXTRA=--reasoning off
REM Devstral uses a patched copy of its template (models\devstral-chat-template.jinja):
REM the stock template rejects agent-style conversations that don't strictly
REM alternate user/assistant, which breaks Vibe and OpenCode.
if /I "%1"=="devstral" set MODEL=%MODELS%\Devstral-Small-2-24B-Instruct-2512-Q6_K.gguf& set ALIAS=Devstral-Small-2-24B-Instruct-2512& set EXTRA=--chat-template-file "%MODELS%\devstral-chat-template.jinja"
if "%MODEL%"=="" set MODEL=%MODELS%\gpt-oss-20b-Q4_0.gguf& set ALIAS=gpt-oss-20b

REM One GPU model at a time. Restarting the model on :8081 is fine (it owns
REM the port), but a llama-server on another port means the GPU is taken: the
REM Adreno GPU shares unified RAM and OOMs with two big models loaded.
REM One big GPU model at a time — but only for servers actually USING the GPU.
REM llama-server.exe also runs on the known side lanes (CPU lane :8082, the
REM mail judge :8083, both CPU-only) and must not block a GPU start. Error
REM only when a llama-server listens on a port outside the known set.
powershell -NoProfile -Command "$known=@(8081,8082,8083); $ids=(Get-Process llama-server -ErrorAction SilentlyContinue).Id; if($ids){$ports=(Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue | Where-Object {$ids -contains $_.OwningProcess}).LocalPort; $bad=$ports | Where-Object {$known -notcontains $_}; if($bad){exit 1}}; exit 0"
if errorlevel 1 (
    echo ERROR: another llama-server is listening on an unknown port.
    echo        One GPU model at a time - stop it first ^(llmnpu panel or taskkill^).
    tasklist /FI "IMAGENAME eq llama-server.exe" /NH
    exit /b 1
)

REM HIDDEN=1 marks the second pass, which actually runs the server
if "%HIDDEN%"=="1" goto :run

REM First pass: relaunch ourselves hidden (wscript) and exit
set HIDDEN=1
wscript.exe "%BASE%\scripts\hidden.vbs" cmd /c "%BASE%\scripts\serve_gpu.bat" %1 %CTX%
endlocal & exit /b 0

:run
REM Safety (2026-12-10 crash): one big model at a time. Starting the GPU lane
REM stops the CPU lane (:8082) first — but leaves the mail judge (:8083) alone.
for /f "tokens=5" %%p in ('netstat -ano ^| findstr ":8082 " ^| findstr "LISTENING"') do taskkill /F /PID %%p >nul 2>&1
REM Stop an existing instance on THIS port only. (The old `taskkill /IM
REM llama-server.exe` killed every llama-server, including the mail judge on
REM :8083, which runs on the same GPU.)
for /f "tokens=5" %%p in ('netstat -ano ^| findstr ":8081" ^| findstr "LISTENING"') do taskkill /F /PID %%p >nul 2>&1
ping -n 3 127.0.0.1 >nul
if not exist "%BASE%\logs" mkdir "%BASE%\logs"

set PATH=%BASE%\pkg-opencl\bin;%PATH%
llama-server -m "%MODEL%" --alias %ALIAS% -ngl 99 -c %CTX% --host 0.0.0.0 --port %PORT% --no-webui -fa on -t 4 --spec-type ngram-mod,draft-mtp %EXTRA% > "%BASE%\logs\llama_server.log" 2>&1
endlocal