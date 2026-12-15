# Install rime-cangjie-en schemas & dictionaries into Windows RIME (Weasel)
$ErrorActionPreference = "Stop"

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$rimeSrc = Join-Path (Split-Path -Parent $scriptDir) "rime"
$rimeDir = Join-Path $env:APPDATA "Rime"

if (-not (Test-Path $rimeDir)) {
    New-Item -ItemType Directory -Force -Path $rimeDir | Out-Null
}

# Generate dictionaries if missing
if (-not (Test-Path (Join-Path $rimeSrc "cangjie3_en.dict.yaml")) -or -not (Test-Path (Join-Path $rimeSrc "en_zh_cangjie.dict.yaml"))) {
    Write-Host "Generating RIME dictionaries..."
    python (Join-Path $scriptDir "generate_dicts.py")
}

# Copy schema, dict, predict.db, and Lua files
$filesToCopy = @(
    "cangjie3_en.schema.yaml",
    "cangjie3_en.dict.yaml",
    "cangjie5_en.schema.yaml",
    "en_zh_cangjie.schema.yaml",
    "en_zh_cangjie.dict.yaml",
    "predict.db"
)

foreach ($f in $filesToCopy) {
    Copy-Item -Force (Join-Path $rimeSrc $f) (Join-Path $rimeDir $f)
    Write-Host "Copied $f -> $rimeDir"
}

$luaDest = Join-Path $rimeDir "lua"
New-Item -ItemType Directory -Force -Path $luaDest | Out-Null
foreach ($luaFile in @("cangjie_hint.lua", "typing_stats.lua")) {
    Copy-Item -Force (Join-Path $rimeSrc "lua\$luaFile") (Join-Path $luaDest $luaFile)
}

# Safely install or update rime.lua without clobbering unrelated user Lua scripts
$rimeLuaDest = Join-Path $rimeDir "rime.lua"
$luaMarker = 'require("typing_stats")'
if (Test-Path $rimeLuaDest) {
    $existingLua = Get-Content $rimeLuaDest -Raw -Encoding UTF8
    if ($existingLua -notmatch [regex]::Escape('require("cangjie_hint")')) {
        Copy-Item -Force $rimeLuaDest "$rimeLuaDest.bak"
        Add-Content -Path $rimeLuaDest -Value ("`n" + (Get-Content (Join-Path $rimeSrc "rime.lua") -Raw -Encoding UTF8)) -Encoding UTF8
        Write-Host "Appended Cangjie Lua filters to existing rime.lua (backup: rime.lua.bak)"
    } elseif ($existingLua -notmatch [regex]::Escape($luaMarker)) {
        Copy-Item -Force $rimeLuaDest "$rimeLuaDest.bak"
        Add-Content -Path $rimeLuaDest -Value "`nlocal typing_stats = require(`"typing_stats`")`ntyping_stats_processor = typing_stats.processor`n" -Encoding UTF8
        Write-Host "Added typing_stats_processor to existing rime.lua (backup: rime.lua.bak)"
    } else {
        Write-Host "rime.lua already registers cangjie_hint and typing_stats."
    }
} else {
    Copy-Item -Force (Join-Path $rimeSrc "rime.lua") $rimeLuaDest
    Write-Host "Copied rime.lua -> $rimeDir"
}

$weaselCustomDest = Join-Path $rimeDir "weasel.custom.yaml"
if (-not (Test-Path $weaselCustomDest)) {
    Copy-Item -Force (Join-Path $rimeSrc "weasel.custom.yaml") $weaselCustomDest
    Write-Host "Copied weasel.custom.yaml -> $rimeDir"
}

# Safely update default.custom.yaml to include the new schemas while preserving existing ones
$defaultCustom = Join-Path $rimeDir "default.custom.yaml"
$newSchemas = @("cangjie3_en", "en_zh_cangjie", "cangjie5_en")

if (Test-Path $defaultCustom) {
    Copy-Item -Force $defaultCustom "$defaultCustom.bak"
    $lines = Get-Content $defaultCustom -Encoding UTF8
    $out = New-Object System.Collections.Generic.List[string]
    $existingSchemas = @()
    foreach ($line in $lines) {
        if ($line -match 'schema:\s*([A-Za-z0-9_]+)') {
            $existingSchemas += $Matches[1]
        }
        $out.Add($line)
    }
    $toAdd = $newSchemas | Where-Object { $existingSchemas -notcontains $_ }
    if ($toAdd.Count -gt 0) {
        # Insert after schema_list: line if present
        $idx = -1
        for ($i = 0; $i -lt $out.Count; $i++) {
            if ($out[$i] -match '^\s*schema_list:\s*$') {
                $idx = $i
                break
            }
        }
        if ($idx -ge 0) {
            # Find end of existing schema_list items
            $insertAt = $idx + 1
            while ($insertAt -lt $out.Count -and $out[$insertAt] -match '^\s*-\s*\{?\s*schema:') {
                $insertAt++
            }
            foreach ($s in $toAdd) {
                $out.Insert($insertAt, "    - {schema: $s}")
                $insertAt++
            }
        } else {
            $out.Add("  schema_list:")
            foreach ($s in $toAdd) {
                $out.Add("    - {schema: $s}")
            }
        }
        [System.IO.File]::WriteAllLines($defaultCustom, $out, (New-Object System.Text.UTF8Encoding($false)))
        Write-Host "Updated default.custom.yaml with: $($toAdd -join ', ') (backup: default.custom.yaml.bak)"
    } else {
        Write-Host "default.custom.yaml already includes all schemas."
    }
} else {
    $content = @"
patch:
  schema_list:
    - {schema: cangjie3_en}
    - {schema: en_zh_cangjie}
    - {schema: cangjie5_en}
"@
    [System.IO.File]::WriteAllText($defaultCustom, $content, (New-Object System.Text.UTF8Encoding($false)))
    Write-Host "Created default.custom.yaml"
}

# Trigger clean Weasel stop -> deploy -> restart
$deployer = Get-ChildItem "C:\Program Files\Rime", "C:\Program Files (x86)\Rime" -Recurse -Filter "WeaselDeployer.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($deployer) {
    $weaselDir = $deployer.DirectoryName
    $serverExe = Join-Path $weaselDir "WeaselServer.exe"

    Write-Host "Stopping existing Weasel processes cleanly..."
    Stop-Process -Name WeaselDeployer -Force -ErrorAction SilentlyContinue
    if (Test-Path $serverExe) {
        & $serverExe /q
        Start-Sleep -Seconds 1
    }
    Stop-Process -Name WeaselServer -Force -ErrorAction SilentlyContinue

    Write-Host "Running $($deployer.FullName) /deploy ..."
    Push-Location $weaselDir
    & $deployer.FullName /deploy
    Pop-Location

    if (Test-Path $serverExe) {
        Start-Process -FilePath $serverExe -WorkingDirectory $weaselDir
    }
    Write-Host "Weasel deployed and restarted cleanly."
} else {
    Write-Warning "WeaselDeployer.exe not found. Please right-click Weasel in the system tray and choose '重新部署 (Deploy)'."
}
