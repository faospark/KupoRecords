param(
    [string]$GameRoot = "D:\SteamLibrary\steamapps\common\FINAL FANTASY IX"
)

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

# If KupoRecords.exe is currently running, close it so cargo can overwrite the linked binary
Stop-Process -Name "KupoRecords" -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

Write-Host "Building KupoRecords (release)..." -ForegroundColor Cyan
cargo build --release -p kupo-gui

# Clean up any leftover debug or CLI exes so only ONE executable exists
$ExtraExes = @(
    (Join-Path $PSScriptRoot "target\debug\KupoRecords.exe"),
    (Join-Path $PSScriptRoot "target\debug\kupo-cli.exe"),
    (Join-Path $PSScriptRoot "target\release\kupo-cli.exe"),
    (Join-Path $GameRoot "kupo-cli.exe")
)
foreach ($exe in $ExtraExes) {
    if (Test-Path $exe) {
        Remove-Item $exe -Force -ErrorAction SilentlyContinue
    }
}

$BinarySource = Join-Path $PSScriptRoot "target\release\KupoRecords.exe"
if (-not (Test-Path $BinarySource)) {
    throw "Compiled binary not found at $BinarySource"
}

if (Test-Path $GameRoot) {
    $TargetExe = Join-Path $GameRoot "KupoRecords.exe"
    if (Test-Path $TargetExe) {
        Remove-Item $TargetExe -Force
    }
    try {
        New-Item -ItemType SymbolicLink -Path $TargetExe -Target $BinarySource -ErrorAction Stop | Out-Null
        Write-Host "Created SymbolicLink: $TargetExe -> $BinarySource" -ForegroundColor Green
    } catch {
        New-Item -ItemType HardLink -Path $TargetExe -Target $BinarySource -ErrorAction Stop | Out-Null
        Write-Host "Created HardLink (same-drive link): $TargetExe -> $BinarySource" -ForegroundColor Green
    }
}
