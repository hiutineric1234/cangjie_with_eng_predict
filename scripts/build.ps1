# Build Cangjie Flow from the checked-in dictionaries. No machine registration.
[CmdletBinding()]
param(
    [switch]$Offline,
    [switch]$SkipNative,
    [switch]$Screenshots,
    [string]$X86Target='',
    [string]$X86Sysroot=''
)
$ErrorActionPreference='Stop'
if(-not [Environment]::Is64BitProcess) {throw 'Use 64-bit PowerShell on Windows.'}
$root=Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
$oldFlags=$env:CARGO_ENCODED_RUSTFLAGS
$oldScreen=$env:FLOW_SCREENSHOTS
$oldTarget=$env:CARGO_TARGET_DIR
function Invoke-FlowCompiler {
    param([string]$File,[string[]]$Flags)
    & $File @Flags
    if($LASTEXITCODE -ne 0){throw "Build failed in $File with exit code $LASTEXITCODE"}
}
function Invoke-FlowTest {
    param([string]$Program,[string]$Arguments)
    $proc=Start-Process -FilePath (Resolve-Path -LiteralPath $Program).Path -ArgumentList $Arguments -WindowStyle Hidden -Wait -PassThru -WorkingDirectory $root -RedirectStandardOutput 'work\test-output.log' -RedirectStandardError 'work\test-error.log'
    if($proc.ExitCode -ne 0){
        Get-Content -LiteralPath 'work\test-error.log'
        throw "Test failed with code $($proc.ExitCode) in $Program $Arguments"
    }
    Get-Content -LiteralPath 'work\test-output.log'
}
try {
    foreach($dir in @('work','work\stage','work\payload','work\screens','dist')){
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
    $env:CARGO_TARGET_DIR=Join-Path $root 'target'
    if($Screenshots){$env:FLOW_SCREENSHOTS='1'}
    $data=Get-Content -LiteralPath 'data\manifest.json' -Raw | ConvertFrom-Json
    $hash=(Get-FileHash -LiteralPath 'data\lexicon.bin' -Algorithm SHA256).Hash
    if($hash -ne $data.sha256){ throw 'Dictionary integrity check failed.' }
    $extra=Get-Content -LiteralPath 'data\suggestions.json' -Raw | ConvertFrom-Json
    $tables=@{
        'suggestions.bin'=$extra.sha256
        'key-ranks.bin'='3f2ac3961ce30fb869ebafc6009a36e3df6841db48c070d27ac90f076a5beea4'
        'emoji.tsv'='2f9407f68456088041e4fc57e13a1b1d809cc3dbc8214f16bd3943be52d9d716'
        'quick-phrases.tsv'='b08642134eb1d659975e73b44b2465c34599cd1b08e159f60ca68d86606ea7df'
    }
    foreach($name in $tables.Keys) {
        $actual=(Get-FileHash -LiteralPath (Join-Path 'data' $name) -Algorithm SHA256).Hash
        if($actual -ne $tables[$name]){throw "Data integrity check failed for $name"}
    }
    if(-not $X86Target){
        if((rustc -vV | Select-String '^host: x86_64-pc-windows-msvc')){
            $X86Target='i686-pc-windows-msvc'
        } else {$X86Target='i686-pc-windows-gnullvm'}
    }
    if($X86Target -notin @('i686-pc-windows-msvc','i686-pc-windows-gnu','i686-pc-windows-gnullvm')){throw 'Unsupported x86 build target'}
    $cargoFlags=@('--release','--locked','--message-format=short')
    if($Offline){$cargoFlags+='--offline'}
    if(-not $SkipNative){
        # Keep user-specific checkout and Cargo paths out of diagnostic strings.
        $cache=if($env:CARGO_HOME){$env:CARGO_HOME}else{Join-Path $env:USERPROFILE '.cargo'}
        $clean=@("--remap-path-prefix=$env:USERPROFILE=/user","--remap-path-prefix=$root=.","--remap-path-prefix=$cache=/cargo") -join [char]31
        if($oldFlags){$clean=$oldFlags+[char]31+$clean}
        $env:CARGO_ENCODED_RUSTFLAGS=$clean
        Invoke-FlowCompiler 'cargo' (@('test')+$cargoFlags+@('--','--nocapture'))
        Invoke-FlowCompiler 'cargo' (@('build')+$cargoFlags)
        if($X86Sysroot){$env:CARGO_ENCODED_RUSTFLAGS=$clean+[char]31+'--sysroot='+(Resolve-Path -LiteralPath $X86Sysroot).Path}
        Invoke-FlowCompiler 'cargo' (@('build')+$cargoFlags+@('--target',$X86Target))
        $env:CARGO_ENCODED_RUSTFLAGS=$oldFlags
    }
    Copy-Item -LiteralPath 'target\release\flow.dll' -Destination 'work\stage\Flow64.dll' -Force
    Copy-Item -LiteralPath "target\$X86Target\release\flow.dll" -Destination 'work\stage\Flow32.dll' -Force

    $fx=Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
    $csc=Join-Path $fx 'csc.exe'
    $wpf=Join-Path $fx 'WPF'
    $common=@('/nologo','/codepage:65001','/optimize+','/platform:x64','/target:winexe',
        '/win32manifest:app\application.manifest','/win32icon:app\Flow.ico','/resource:app\Flow.ico,Flow.ico',
        '/r:System.dll','/r:System.Core.dll','/r:System.Xaml.dll',"/r:$wpf\WindowsBase.dll",
        "/r:$wpf\PresentationFramework.dll","/r:$wpf\PresentationCore.dll")
    $shared=@('app\Shell.cs','app\Glass.cs')
    $settings='work\stage\CangjieFlow.Settings.exe'
    $setup='dist\CangjieFlow-Setup.exe'
    foreach($arch in @('x86','x64')){
        $smoke="work\Check-$arch.exe"
        Invoke-FlowCompiler $csc @('/nologo','/codepage:65001','/target:exe',"/platform:$arch","/out:$smoke",'tests\NativeChecks.cs')
        Invoke-FlowCompiler ".\$smoke" @('work\stage')
    }
    Invoke-FlowCompiler $csc ($common+@("/out:$settings")+$shared+@('app\Settings.cs','app\Practice.cs','app\QuickTools.cs','app\Shortcuts.cs'))
    Invoke-FlowTest $settings '--selftest'
    if($Screenshots) { Invoke-FlowTest $settings '--render work\screens' }

    $utf=[System.Text.UTF8Encoding]::new($false)
    $licenses=[System.Collections.Generic.List[string]]::new()
    $licenses.Add('notices\Sources.txt')
    $licenses.Add('data\attribution.txt')
    Get-ChildItem -LiteralPath 'notices' -Filter '*.txt' | Where-Object { $_.Name -ne 'Sources.txt' } | Sort-Object Name | ForEach-Object { $licenses.Add($_.FullName) }
    $notes=[System.Text.StringBuilder]::new()
    foreach($item in $licenses){
        if($notes.Length){[void]$notes.AppendLine("`r`n----- $([System.IO.Path]::GetFileName($item)) -----`r`n")}
        [void]$notes.AppendLine([IO.File]::ReadAllText((Resolve-Path -LiteralPath $item).Path,$utf))
    }
    $std=Join-Path (rustc --print sysroot) 'share\doc\rust\COPYRIGHT-library.html'
    if(Test-Path -LiteralPath $std){
        $content=[IO.File]::ReadAllText($std,$utf)
        [void]$notes.AppendLine([System.Net.WebUtility]::HtmlDecode([regex]::Replace($content,'<[^>]+>','')))
    }
    [IO.File]::WriteAllText((Join-Path $root 'work\stage\Notices.txt'),$notes.ToString(),$utf)

    $manifest=[System.Collections.Generic.List[string]]::new()
    $resources=@("/resource:work\payload\manifest.txt,manifest")
    foreach($name in @('Flow64.dll','Flow32.dll','CangjieFlow.Settings.exe','Notices.txt')){
        $source=Get-Item -LiteralPath "work\stage\$name"
        $sum=(Get-FileHash -LiteralPath $source.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        $manifest.Add("$name"+[char]9+$source.Length+[char]9+$sum)
        $archive=Join-Path $root "work\payload\$name.gz"
        $output=[IO.File]::Create($archive)
        try {
            $zip=[System.IO.Compression.GZipStream]::new($output,[System.IO.Compression.CompressionLevel]::Optimal)
            try {
                $inputFile=$source.OpenRead()
                try {$inputFile.CopyTo($zip)} finally {$inputFile.Dispose()}
            } finally {$zip.Dispose()}
        } finally {$output.Dispose()}
        $resources+="/resource:work\payload\$name.gz,$name.gz"
    }
    [IO.File]::WriteAllLines((Join-Path $root 'work\payload\manifest.txt'),$manifest,$utf)
    Invoke-FlowCompiler $csc ($common+@("/out:$setup")+$resources+$shared+@('app\Package.cs','app\Setup.cs'))
    if($Screenshots){Invoke-FlowTest $setup '--render work\screens'}
    if(-not ([System.Security.Principal.WindowsPrincipal]::new([System.Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([System.Security.Principal.WindowsBuiltInRole]::Administrator))){
        $check='work\check-'+[Guid]::NewGuid().ToString('N')
        Invoke-FlowTest $setup "--test-extract $check"
        foreach($line in $manifest){
            $entry=$line.Split([char]9)
            $file=Join-Path $check $entry[0]
            if((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $entry[2]){throw "Bad extraction for $file"}
        }
        Invoke-FlowTest (Join-Path $check 'CangjieFlow.Settings.exe') '--selftest'
        foreach($line in $manifest){Remove-Item -LiteralPath (Join-Path $check ($line.Split([char]9)[0]))}
        [IO.Directory]::Delete((Resolve-Path -LiteralPath $check).Path)
    }
    $hash=(Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText((Join-Path $root 'dist\SHA256SUMS.txt'),$hash+"  CangjieFlow-Setup.exe"+[Environment]::NewLine,$utf)
    Write-Output "Built $setup  SHA-256 $hash"
}
finally {
    $env:CARGO_ENCODED_RUSTFLAGS=$oldFlags
    $env:FLOW_SCREENSHOTS=$oldScreen
    $env:CARGO_TARGET_DIR=$oldTarget
    Pop-Location
}
