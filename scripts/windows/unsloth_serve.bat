@echo off
REM Serve a GGUF with Unsloth's llama.cpp build (b13099, CPU-only but newer
REM than pkg-opencl: has the MTP-aware kernels for the Qwen4/3.6 MoE quants).
REM Binds 0.0.0.0:8082 so WSL (opencode/gateway) can reach it via the NAT
REM gateway IP. Log: logs\cpu_server.log (the llmnpu panel's CPU card reads it).
REM Usage: unsloth_serve.bat [model.gguf] [port] [ctx] [alias|none]
REM   defaults: Qwen4-35B-A3B-UD-Q3_K_XL.gguf, 8082, 131072 (q8_0 KV), local
setlocal
set BASE=%USERPROFILE%\llmnpu
set MODEL=%~1
set PORT=%~2
set CTX=%~3
set ALIAS=%~4
if "%MODEL%"=="" set MODEL=Qwen4-35B-A3B-UD-Q3_K_XL.gguf
if "%PORT%"=="" set PORT=8082
if "%CTX%"=="" set CTX=131072
if "%ALIAS%"=="" set ALIAS=local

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
  "%USERPROFILE%\.unsloth\llama.cpp\build\bin\Release\llama-server.exe" -m "%BASE%\models\%MODEL%" --host 0.0.0.0 --port %PORT% -c %CTX% -t 18 -ctk q8_0 -ctv q8_0 -np 1 > "%BASE%\logs\cpu_server.log" 2>&1
) else (
  "%USERPROFILE%\.unsloth\llama.cpp\build\bin\Release\llama-server.exe" -m "%BASE%\models\%MODEL%" --alias %ALIAS% --host 0.0.0.0 --port %PORT% -c %CTX% -t 18 -ctk q8_0 -ctv q8_0 -np 1 > "%BASE%\logs\cpu_server.log" 2>&1
)
exit /b 0

:hide
set HIDDEN=1
wscript.exe "%BASE%\scripts\hidden.vbs" cmd /c "%BASE%\scripts\unsloth_serve.bat" %MODEL% %PORT% %CTX% %ALIAS%
endlocal & exit /b 0
