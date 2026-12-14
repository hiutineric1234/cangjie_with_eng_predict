@echo off
setlocal
set "WEASEL_DIR="
for %%D in ("C:\Program Files\Rime" "C:\Program Files (x86)\Rime") do (
    if exist "%%~D" (
        for /d %%P in ("%%~D\weasel-*") do (
            if exist "%%~P\WeaselServer.exe" set "WEASEL_DIR=%%~P"
        )
    )
)
if not defined WEASEL_DIR (
    echo Could not locate Weasel installation directory.
    pause
    exit /b 1
)

echo Stopping any hung Weasel processes...
taskkill /F /IM WeaselDeployer.exe >nul 2>&1
if exist "%WEASEL_DIR%\WeaselServer.exe" (
    "%WEASEL_DIR%\WeaselServer.exe" /q >nul 2>&1
)
timeout /t 1 /nobreak >nul
taskkill /F /IM WeaselServer.exe >nul 2>&1

echo Deploying RIME schemas...
pushd "%WEASEL_DIR%"
"%WEASEL_DIR%\WeaselDeployer.exe" /deploy
popd

echo Starting WeaselServer.exe...
start "" /d "%WEASEL_DIR%" "%WEASEL_DIR%\WeaselServer.exe"
echo Weasel restarted cleanly!
