@echo off
REM Serve a GGUF with Unsloth's llama.cpp build (b13729, CPU-only, has the
REM MTP-aware kernels). Binds 0.0.0.0:8082 so WSL (opencode/gateway) can reach
REM it via the NAT gateway IP. Log: logs\cpu_server.log (read by the panel).
REM Usage: unsloth_serve.bat [model.gguf] [port] [ctx] [alias|none]
REM   defaults: Qwen4-35B-A3B-Q4_K_M-00001-of-00003.gguf, 8082, 131072, Qwen4-35B-A3B
setlocal
set BASE=%USERPROFILE%\llmnpu
set MODEL=%~1
set PORT=%~2
set CTX=%~3
set ALIAS=%~4
if "%MODEL%"=="" set MODEL=Qwen4-35B-A3B-Q4_K_M-00001-of-00003.gguf
if "%PORT%"=="" set PORT=8082
if "%CTX%"=="" set CTX=131072
if "%ALIAS%"=="" set ALIAS=Qwen4-35B-A3B

set CPUARGS=-t 18 -ctk q8_0 -ctv q8_0 -np 1
if /I "%MODEL%"=="Qwen4-35B-A3B-Q4_K_M-00001-of-00003.gguf" set CPUARGS=-t 16 -ctk f16 -ctv f16 -np 1 -md "%BASE%\models\mtp-Qwen4-35B-A3B-Q4_0.gguf" --spec-type draft-mtp --spec-draft-n-max 3 --spec-draft-p-min 0.6

REM HIDDEN=1 marks the second pass, which actually runs the server
if "%HIDDEN%"=="" goto :hide

:run
REM Safety (2026-12-10 crash): one big model at a time. Starting the CPU lane
REM stops the GPU lane (:8081) first — but leaves the mail judge (:8083) alone.
for /f "tokens=5" %%p in ('netstat -ano ^| findstr ":8081 " ^| findstr "LISTENING"') do taskkill /F /PID %%p >nul 2>&1
REM Stop an existing instance on THIS port only.
for /f "tokens=5" %%p in ('netstat -ano ^| findstr ":%PORT% " ^| findstr "LISTENING"') do taskkill /F /PID %%p >nul 2>&1
ping -n 3 127.0.0.1 >nul
if not exist "%BASE%\logs" mkdir "%BASE%\logs"
if /I "%ALIAS%"=="none" (
  "%USERPROFILE%\.unsloth\llama.cpp\build\bin\Release\llama-server.exe" -m "%BASE%\models\%MODEL%" --host 0.0.0.0 --port %PORT% -c %CTX% %CPUARGS% > "%BASE%\logs\cpu_server.log" 2>&1
) else (
  "%USERPROFILE%\.unsloth\llama.cpp\build\bin\Release\llama-server.exe" -m "%BASE%\models\%MODEL%" --alias %ALIAS% --host 0.0.0.0 --port %PORT% -c %CTX% %CPUARGS% > "%BASE%\logs\cpu_server.log" 2>&1
)
exit /b 0

:hide
set HIDDEN=1
wscript.exe "%BASE%\scripts\hidden.vbs" cmd /c "%BASE%\scripts\unsloth_serve.bat" %MODEL% %PORT% %CTX% %ALIAS%
endlocal & exit /b 0
