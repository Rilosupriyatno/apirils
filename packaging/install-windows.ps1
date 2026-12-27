# Builds Apirils and installs it for the current user, with a Start Menu entry.
# Usage (PowerShell, from the repo):  powershell -ExecutionPolicy Bypass -File packaging\install-windows.ps1
Set-Location (Split-Path -Parent $PSScriptRoot)

# rustup's cargo.exe can be a symlink that some shells refuse to run; rustup itself always works.
$rustup = Join-Path $env:USERPROFILE ".cargo\bin\rustup.exe"
if (Test-Path $rustup) { & $rustup run 1.95 cargo build --release } else { cargo build --release }
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
# Set only after the build: Windows PowerShell 5.1 turns cargo's progress on stderr into errors.
$ErrorActionPreference = "Stop"

$dir = Join-Path $env:LOCALAPPDATA "Programs\Apirils"
$exe = Join-Path $dir "apirils.exe"
New-Item -ItemType Directory -Force $dir | Out-Null

# A running copy locks the .exe: ask it to close normally (it saves its draft), reopen after.
$running = Get-Process apirils -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }
foreach ($p in $running) { [void]$p.CloseMainWindow(); [void]$p.WaitForExit(10000) }

Copy-Item target\release\apirils.exe $exe -Force

# Start Menu shortcut: makes Apirils show up in Start and in Windows search straight away.
$lnk = Join-Path ([Environment]::GetFolderPath("Programs")) "Apirils.lnk"
$shell = New-Object -ComObject WScript.Shell
$s = $shell.CreateShortcut($lnk)
$s.TargetPath = $exe
$s.WorkingDirectory = $dir
$s.IconLocation = "$exe,0"
$s.Description = "API client ringan"
$s.Save()

if ($running) { Start-Process $exe }
"Installed: $exe"
"Start Menu: $lnk"
