# Checks the setup file on a clean Windows PC: install, start, update while it runs, remove.
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This installs and removes the real app, so it only runs on GitHub.' }
$Setup = Resolve-Path $Setup
$app = "$env:LOCALAPPDATA\Programs\cricket-island-rust\Cricket Island.exe"
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\CricketIslandRust'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$links = "$([Environment]::GetFolderPath('Desktop'))\Cricket Island (Rust).lnk", "$([Environment]::GetFolderPath('Programs'))\Cricket Island (Rust).lnk"
Add-Type 'using System; using System.Runtime.InteropServices; public static class W { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, IntPtr t); }'
function Check($what, $ok) { if (-not $ok) { throw "FAILED: $what" }; "ok: $what" }
function Wait-Until($test) { for ($i = 0; $i -lt 60; $i++) { if (& $test) { return $true }; Start-Sleep -Milliseconds 250 }; $false }
function Install { (Start-Process $Setup -ArgumentList '/S' -PassThru -Wait).ExitCode }
function Opens { Start-Process $app -ArgumentList '--demo'; Wait-Until { [W]::FindWindow('CricketIslandWindow', [IntPtr]::Zero) -ne 0 } }

"setup file: {0:N1} MB" -f ((Get-Item $Setup).Length / 1MB)
Check 'setup finishes without an error' ((Install) -eq 0)
Check 'the app is installed' (Test-Path $app)
"installed: {0:N1} MB" -f ((Get-ChildItem (Split-Path $app) | Measure-Object Length -Sum).Sum / 1MB)
Check 'desktop and Start menu icons are there' (($links | Where-Object { Test-Path $_ }).Count -eq 2)
Check 'Windows lists it among the apps' (Test-Path $entry)
Check 'it does not start with Windows by itself' (-not (Get-ItemProperty $run -ErrorAction SilentlyContinue).CricketIslandRust)
Check 'the island opens' (Opens)
Check 'installing again closes it and works' ((Install) -eq 0 -and -not (Get-Process 'Cricket Island' -ErrorAction SilentlyContinue))
Check 'the island opens again' (Opens)
Start-Process "$(Split-Path $app)\Uninstall.exe" -ArgumentList '/S' -Wait
Check 'removing it deletes the app, also while it runs' (Wait-Until { -not (Test-Path $app) })
Check 'removing it deletes both icons' (Wait-Until { -not ($links | Where-Object { Test-Path $_ }) })
Check 'Windows no longer lists it' (Wait-Until { -not (Test-Path $entry) })
