# Read only. Run in 64-bit PowerShell. No elevation is needed.
[CmdletBinding()]
param(
    [string[]]$App = @('chrome','ChatGPT','msedge','notepad','explorer','Sable'),
    [switch]$PerProcess
)
$ErrorActionPreference='Stop'
if(-not [Environment]::Is64BitProcess){throw 'Use 64-bit PowerShell.'}
$key='HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CangjieFlow'
$setup=Get-ItemProperty -LiteralPath $key -ErrorAction SilentlyContinue
if(-not $setup.InstallLocation){throw 'Cangjie Flow is not installed.'}
$profile='0404:{7D7E374D-6D9E-40FB-ADAF-CCD3D1606213}{43F31F03-4F25-4BEF-A9BE-AF79EDCD7458}'
$enabled=(Get-WinUserLanguageList).InputMethodTips -contains $profile
Write-Host "Installed $($setup.DisplayVersion). In the Windows keyboard list: $enabled"
if(-not $enabled){Write-Warning 'Run the Cangjie Flow installer to add the keyboard again.'}
$results=foreach($name in $App){
    if([string]::IsNullOrWhiteSpace($name) -or [Management.Automation.WildcardPattern]::ContainsWildcardCharacters($name)){
        throw 'Specify individual process names without wildcards.'
    }
    $processes=Get-Process -Name ($name -replace '\.exe$','') -ErrorAction SilentlyContinue
    $found=$false
    $unavailable=$false
    foreach($proc in $processes){
        try{
            foreach($mod in $proc.Modules){
                if($mod.ModuleName -notin @('Flow32.dll','Flow64.dll')){continue}
                $file=$mod.FileName
                if(-not [string]::Equals((Split-Path -Parent (Split-Path -Parent $file)),(Split-Path -Parent $setup.InstallLocation),[StringComparison]::OrdinalIgnoreCase)){continue}
                $current=[string]::Equals((Split-Path -Parent $file),$setup.InstallLocation,[StringComparison]::OrdinalIgnoreCase)
                $entry=[ordered]@{App=$proc.ProcessName}
                if($PerProcess){
                    $entry['PID']=$proc.Id
                    $entry['Started']=$proc.StartTime.ToString('yyyy-MM-dd HH:mm:ss')
                }
                $entry['Loaded']=$mod.FileVersionInfo.FileVersion
                $entry['Status']=if($current){'Current'}else{'Previous build. Fully exit and reopen this app.'}
                [pscustomobject]$entry
                $found=$true
            }
        }catch{
            # Another app may exit while being checked or deny module access.
            $unavailable=$true
        }
    }
    if(!$found -and $processes){
        $entry=[ordered]@{App=$name}
        if($PerProcess){
            $entry['PID']=$null
            $entry['Started']='-'
        }
        $entry['Loaded']='-'
        $entry['Status']=if($unavailable){'Could not inspect all processes.'}else{'No Flow module visible. Select Flow and type in this app first.'}
        [pscustomobject]$entry
    }
}
if($PerProcess){
    $results | Sort-Object App,Started,PID
}else{
    $results | Sort-Object App,Loaded,Status -Unique
}
