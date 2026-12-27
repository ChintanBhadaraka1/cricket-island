# Checks the built setup file on a clean PC: install, start, remove. GitHub runs this for every pull request and release.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This installs and removes the real app, so it only runs on GitHub.' }
$setup = Resolve-Path "$PSScriptRoot/../dist/Cricket-Island-Setup.exe"
$app = "$env:LOCALAPPDATA\Programs\cricket-island\Cricket Island.exe"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$links = "$([Environment]::GetFolderPath('Desktop'))\Cricket Island.lnk", "$([Environment]::GetFolderPath('Programs'))\Cricket Island.lnk"
function Check($what, $ok) { if (-not $ok) { throw "FAILED: $what" }; "ok: $what" }
function Wait-Until($test) { for ($i = 0; $i -lt 60; $i++) { if (& $test) { return $true }; Start-Sleep -Milliseconds 500 }; $false }
function Startup { (Get-ItemProperty $run -ErrorAction SilentlyContinue).'local.cricket.island' }

$p = Start-Process $setup -ArgumentList '/S' -PassThru -Wait
Check 'setup finishes without an error' ($p.ExitCode -eq 0)
Check 'the app is installed' (Test-Path $app)
Check 'desktop and Start menu icons are there' (($links | Where-Object { Test-Path $_ }).Count -eq 2)
Check 'no hidden copy of the setup file is left' (-not (Test-Path "$env:LOCALAPPDATA\cricket-island-updater"))

Start-Process $app -ArgumentList '--remote-debugging-port=9333'
Check 'the island opens' (Wait-Until { try { (Invoke-RestMethod http://127.0.0.1:9333/json).title -contains 'Cricket Island' } catch { $false } })
Check 'it starts with Windows' (Wait-Until { Startup })
Get-Process 'Cricket Island' | Stop-Process -Force

Start-Process "$(Split-Path $app)\Uninstall Cricket Island.exe" -ArgumentList '/currentuser', '/S' -Wait
Check 'removing it deletes the app' (Wait-Until { -not (Test-Path $app) })
Check 'removing it deletes both icons' (Wait-Until { -not ($links | Where-Object { Test-Path $_ }) })
Check 'it no longer starts with Windows' (-not (Startup))
