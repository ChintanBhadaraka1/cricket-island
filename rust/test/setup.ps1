# Checks the setup file on a clean Windows PC: install, start, update while it runs, remove.
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This installs and removes the real app, so it only runs on GitHub.' }
$Setup = Resolve-Path $Setup
$app = "$env:LOCALAPPDATA\Programs\cricket-island\Cricket Island.exe"
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CricketIsland'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$links = "$([Environment]::GetFolderPath('Desktop'))\Cricket Island.lnk", "$([Environment]::GetFolderPath('Programs'))\Cricket Island.lnk"
Add-Type 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, IntPtr t); }'
function Check($what, $ok) {
  if ($ok) { return "ok: $what" }
  # The notice shows on the page of the run, with what helps to find the reason
  $files = (Get-ChildItem (Split-Path $app) -ErrorAction SilentlyContinue | ForEach-Object Name) -join ', '
  $keys = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -like 'Cricket*' } | ForEach-Object { "$($_.PSChildName)=$($_.DisplayName)" }) -join ', '
  $start = (Get-ItemProperty $run -ErrorAction SilentlyContinue).'local.cricket.island'
  Write-Host "::error::FAILED: $what | files: $files | listed: $keys | start: $start | icons: $(($links | Where-Object { Test-Path $_ }).Count)"
  throw "FAILED: $what"
}
function Wait-Until($test) { for ($i = 0; $i -lt 60; $i++) { if (& $test) { return $true }; Start-Sleep -Milliseconds 250 }; $false }
function Install { (Start-Process $Setup -ArgumentList '/S' -PassThru -Wait).ExitCode }
function Opens { Start-Process $app -ArgumentList '--demo'; Wait-Until { [W]::FindWindow('CricketIslandWindow', [IntPtr]::Zero) -ne 0 } }

"setup file: {0:N1} MB" -f ((Get-Item $Setup).Length / 1MB)
Check 'setup finishes without an error' ((Install) -eq 0)
Check 'the app is installed' (Test-Path $app)
"installed: {0:N1} MB" -f ((Get-ChildItem (Split-Path $app) | Measure-Object Length -Sum).Sum / 1MB)
Check 'desktop and Start menu icons are there' (($links | Where-Object { Test-Path $_ }).Count -eq 2)
Check 'Windows lists it among the apps' (Test-Path $entry)
Check 'it does not start with Windows by itself' (-not (Get-ItemProperty $run -ErrorAction SilentlyContinue).'local.cricket.island')
Check 'the island opens' (Opens)
Check 'installing again closes it and works' ((Install) -eq 0 -and -not (Get-Process 'Cricket Island' -ErrorAction SilentlyContinue))
Check 'the island opens again' (Opens)
Start-Process "$(Split-Path $app)\Uninstall.exe" -ArgumentList '/S' -Wait
Check 'removing it deletes the app, also while it runs' (Wait-Until { -not (Test-Path $app) })
Check 'removing it deletes both icons' (Wait-Until { -not ($links | Where-Object { Test-Path $_ }) })
Check 'Windows no longer lists it' (Wait-Until { -not (Test-Path $entry) })

# An update from the last version made with Electron
$old = Join-Path ([IO.Path]::GetTempPath()) 'version1.exe'
Invoke-WebRequest 'https://github.com/ChintanBhadaraka1/cricket-island/releases/download/v1.2.0/Cricket-Island-Setup.exe' -OutFile $old
$folder = Split-Path $app
$all = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
function Listed { @(Get-ItemProperty $all -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -like 'Cricket Island*' }) }
Check 'version 1 installs' ((Start-Process $old -ArgumentList '/S' -PassThru -Wait).ExitCode -eq 0 -and (Test-Path "$folder\resources\app.asar"))
Start-Process $app; Start-Sleep -Seconds 8
Check 'version 1 turned on Start with Windows' ([bool](Get-ItemProperty $run).'local.cricket.island')
$settings = "$env:APPDATA\cricket-island\island.json"
New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
Get-Process 'Cricket Island' -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Seconds 1
'{"position":"bottom-left","theme":"light"}' | Set-Content $settings
Start-Process $app; Start-Sleep -Seconds 5
Check 'version 2 installs over version 1 while that runs' ((Install) -eq 0)
Check 'nothing of version 1 is left' (-not (Test-Path "$folder\resources") -and (Get-Item $app).Length -lt 30MB)
Check 'Windows lists it once' ((Listed).Count -eq 1)
Check 'both icons are there' (($links | Where-Object { Test-Path $_ }).Count -eq 2)
Check 'Start with Windows is still on' ((Get-ItemProperty $run).'local.cricket.island' -like '*Cricket Island.exe*')
Check 'the island opens after the update' (Opens)
Check 'the settings are kept' ((Get-Content $settings -Raw) -like '*bottom-left*')
"::notice::The update from version 1.2.0 works"
Start-Process "$folder\Uninstall.exe" -ArgumentList '/S' -Wait
Check 'it can be removed again' (Wait-Until { -not (Test-Path $app) })
