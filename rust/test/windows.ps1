# Runs the real program on a clean Windows PC and checks what can be checked without a person. GitHub runs this for
# every push. Usage: test/windows.ps1 <program.exe> <folder for pictures>
param([Parameter(Mandatory)][string]$App, [Parameter(Mandatory)][string]$Pictures)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This moves the pointer and presses keys, so it only runs on GitHub.' }
$App = Resolve-Path $App
New-Item -ItemType Directory -Force $Pictures | Out-Null
$env:ISLAND_PROFILE = Join-Path ([IO.Path]::GetTempPath()) "island-$PID"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, IntPtr t);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern bool GetWindowDisplayAffinity(IntPtr h, out uint a);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(System.Drawing.Point p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
}
'@ -ReferencedAssemblies System.Drawing.Primitives, System.Drawing.Common
[W]::SetProcessDPIAware() | Out-Null

$failed = 0
# The notices also show on the page of the run, so nobody has to look through the log.
function Check($what, $ok) { if ($ok) { "ok: $what" } else { $script:failed++; "::error::FAILED: $what" } }
function Tell($what) { "::notice::$what" }
function Wait-Until($test, $tries = 40) { for ($i = 0; $i -lt $tries; $i++) { if (& $test) { return $true }; Start-Sleep -Milliseconds 250 }; $false }
function Island { [W]::FindWindow('CricketIslandWindow', [IntPtr]::Zero) }
function Place { $r = New-Object W+RECT; [W]::GetWindowRect((Island), [ref]$r) | Out-Null; $r }
function Menu-Open { [W]::IsWindowVisible([W]::FindWindow('#32768', [IntPtr]::Zero)) }
function Shortcut($key) { foreach ($k in 0x11, 0x12, $key) { [W]::keybd_event($k, 0, 0, 0) }; foreach ($k in $key, 0x12, 0x11) { [W]::keybd_event($k, 0, 2, 0) } }
function Key($key) { [W]::keybd_event($key, 0, 0, 0); [W]::keybd_event($key, 0, 2, 0) }
function Picture($name) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen(0, 0, 0, 0, $i.Size)
  $i.Save((Join-Path $Pictures "$name.png")); $g.Dispose(); $i
}

# The island is left out of screenshots while it shows the blurred screen, so it saves its own picture.
function Own-Picture($name) {
  $file = Join-Path $env:ISLAND_PROFILE 'window.png'
  Remove-Item $file -ErrorAction SilentlyContinue
  [W]::PostMessage((Island), 0x8006, 0, 0) | Out-Null
  if (-not (Wait-Until { Test-Path $file })) { return $null }
  Start-Sleep -Milliseconds 200
  $to = Join-Path $Pictures "$name.png"; Copy-Item $file $to -Force
  $i = [System.Drawing.Image]::FromFile($to); $b = New-Object System.Drawing.Bitmap $i; $i.Dispose(); $b
}
# The colour of the glass near the left end of the island, where there is no text
function Glass-Colour($name) {
  $b = Own-Picture $name
  if (-not $b) { return [System.Drawing.Color]::Empty }
  $c = $b.GetPixel([int]($b.Width / 2), [int]($b.Height - 22 - 4)); $b.Dispose(); $c
}
function Behind($colour) {
  $f = New-Object System.Windows.Forms.Form
  $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.BackColor = $colour; $f.ShowInTaskbar = $false
  $f.Bounds = New-Object System.Drawing.Rectangle 0, 0, $screen.Width, 700
  $f.Show(); [System.Windows.Forms.Application]::DoEvents(); $f.Refresh(); $f
}

$screen = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
"screen: $($screen.Width) x $($screen.Height)"
$middle = [int]($screen.Width / 2)
[W]::SetCursorPos(20, $screen.Height - 20) | Out-Null
$before = [W]::GetForegroundWindow()
$clock = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process $App -ArgumentList '--demo' -PassThru
Check 'the island opens' (Wait-Until { (Island) -ne 0 -and [W]::IsWindowVisible((Island)) })
"opened after $($clock.ElapsedMilliseconds) ms"
Start-Sleep -Milliseconds 800
$style = [W]::GetWindowLong((Island), -20)
Check 'it stays on top' (($style -band 0x8) -ne 0)
Check 'it is not in the taskbar and never active' (($style -band 0x80) -ne 0 -and ($style -band 0x8000000) -ne 0)
Check 'it did not take the keyboard' ([W]::GetForegroundWindow() -ne (Island))
$pill = Place
"pill: $($pill.R - $pill.L) x $($pill.B - $pill.T) at $($pill.L),$($pill.T)"
Check 'it is in the middle at the top' ([Math]::Abs(($pill.L + $pill.R) / 2 - $middle) -le 2 -and $pill.T -lt 0)
$img = Picture 'pill'
$corner = [W]::WindowFromPoint((New-Object System.Drawing.Point ($pill.L + 1), ([Math]::Max(0, $pill.T) + 1)))
Check 'clicks beside it reach the window behind' ($corner -ne (Island))
$inside = [W]::WindowFromPoint((New-Object System.Drawing.Point $middle, 25))
Check 'clicks on it reach the island' ($inside -eq (Island))

$affinity = 0; [W]::GetWindowDisplayAffinity((Island), [ref]$affinity) | Out-Null
Check 'the island is left out of screenshots, so it never sees itself' ($affinity -eq 0x11)
$red = Behind 'Red'; Start-Sleep -Milliseconds 1800
$c = Glass-Colour 'glass-red'; Tell "glass over red: $c"
Check 'the glass turns red over a red window' ($c.R -gt $c.G + 30 -and $c.R -gt $c.B + 30)
$red.BackColor = 'Blue'; $red.Refresh(); [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 1800
$c = Glass-Colour 'glass-blue'; Tell "glass over blue: $c"
Check 'and blue when that window turns blue' ($c.B -gt $c.R + 30 -and $c.B -gt $c.G + 30)
$red.Close(); $red.Dispose(); [System.Windows.Forms.Application]::DoEvents()

[W]::SetCursorPos($middle, 25) | Out-Null; Start-Sleep -Milliseconds 50; [W]::mouse_event(1, 2, 0, 0, 0)
Check 'pointing at it opens the card' (Wait-Until { $r = Place; ($r.B - $r.T) -gt 300 })
Start-Sleep -Milliseconds 900; $b = Own-Picture 'card'; if ($b) { $b.Dispose() }
[W]::mouse_event(8, 0, 0, 0, 0); Start-Sleep -Milliseconds 60; [W]::mouse_event(0x10, 0, 0, 0, 0)
Check 'a right click opens the menu' (Wait-Until { Menu-Open })
Start-Sleep -Milliseconds 400; (Picture 'menu').Dispose()
Key 0x1B
Check 'Escape closes the menu' (Wait-Until { -not (Menu-Open) })
[W]::SetCursorPos(20, $screen.Height - 20) | Out-Null
Check 'it shrinks when the pointer leaves' (Wait-Until { $r = Place; ($r.B - $r.T) -lt 200 })
foreach ($n in 1..6) { Start-Sleep -Milliseconds 1500; $b = Own-Picture "moment$n"; if ($b) { $b.Dispose() } }

Shortcut 0x49
Check 'Ctrl+Alt+I hides it' (Wait-Until { -not [W]::IsWindowVisible((Island)) })
$again = Start-Process $App -PassThru
Check 'a second copy quits' ($again.WaitForExit(8000))
Check 'and brings the first one back' (Wait-Until { [W]::IsWindowVisible((Island)) })

Shortcut 0x50; Start-Sleep -Milliseconds 1500
$p.Refresh()
$cpu = $p.TotalProcessorTime.TotalMilliseconds
Start-Sleep -Seconds 10
$p.Refresh()
$used = $p.TotalProcessorTime.TotalMilliseconds - $cpu
Tell ("RAM while showing the pill: {0:N1} MB in use, {1:N1} MB private" -f ($p.WorkingSet64 / 1MB), ($p.PrivateMemorySize64 / 1MB))
Tell ("CPU while paused, with live glass: {0:N2}% of one core" -f ($used / 100))
Check 'it uses less than 60 MB' ($p.WorkingSet64 -lt 60MB)
Check 'it does next to nothing while nothing changes' ($used -lt 300)

# Quit from the menu, so the settings are saved
[W]::SetCursorPos($middle, 25) | Out-Null; [W]::mouse_event(1, 1, 0, 0, 0); Start-Sleep -Milliseconds 900
[W]::mouse_event(8, 0, 0, 0, 0); Start-Sleep -Milliseconds 60; [W]::mouse_event(0x10, 0, 0, 0, 0)
Wait-Until { Menu-Open } | Out-Null; Start-Sleep -Milliseconds 200
Key 0x26; Key 0x0D
Check 'Quit in the menu ends it' ($p.WaitForExit(8000))
Check 'it ended without an error' ($p.HasExited -and $p.ExitCode -eq 0)
$saved = Join-Path $env:ISLAND_PROFILE 'island.json'
Check 'the settings are saved' (Test-Path $saved)
if (-not $p.HasExited) { $p.Kill() }
Remove-Item -Recurse -Force $env:ISLAND_PROFILE -ErrorAction SilentlyContinue
if ($failed) { throw "$failed checks failed" }
