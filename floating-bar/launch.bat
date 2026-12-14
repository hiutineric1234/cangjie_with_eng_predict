@echo off
cd /d "%~dp0"
if not exist "data\cangjie_bar.db" (
    echo Building local Cangjie & English-Chinese dictionary database...
    python build_db.py
    if errorlevel 1 (
        echo Failed to build database. Please ensure Python 3 and internet connection are available.
        pause
        exit /b 1
    )
)
start "" pythonw app.py
