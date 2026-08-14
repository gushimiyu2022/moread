param(
    [switch]$SkipTests,
    [switch]$NoCopy
)

$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $projectRoot

function Add-ToolDirectory([string]$directory) {
    if ($directory -and (Test-Path (Join-Path $directory 'gcc.exe'))) {
        $env:Path = "$directory;$env:Path"
        return $true
    }
    return $false
}

$wingetPackageRoot = Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Packages'
$wingetToolDirectories = @()
if (Test-Path $wingetPackageRoot) {
    $wingetToolDirectories = Get-ChildItem $wingetPackageRoot -Directory -ErrorAction SilentlyContinue |
        Where-Object Name -Like 'BrechtSanders.WinLibs.*' |
        ForEach-Object { Join-Path $_.FullName 'mingw64\bin' }
}

$toolDirectories = @(
    'C:\msys64\ucrt64\bin',
    'C:\msys64\mingw64\bin',
    'C:\mingw64\bin',
    'C:\WinLibs\mingw64\bin'
) + $wingetToolDirectories

$toolsReady = Get-Command gcc, dlltool, windres -ErrorAction SilentlyContinue
if ($toolsReady.Count -lt 3) {
    foreach ($directory in $toolDirectories) {
        if (Add-ToolDirectory $directory) { break }
    }
}

$cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
if (-not $cargo) {
    $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
}
if (-not (Test-Path $cargo)) {
    throw 'cargo was not found. Install Rust and reopen the terminal.'
}

foreach ($tool in 'gcc', 'dlltool', 'windres') {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
        throw "$tool was not found. Install 64-bit MinGW-w64/WinLibs and add its bin directory to PATH."
    }
}

if (-not $SkipTests) {
    Write-Host '==> Running tests'
    & $cargo test
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' }
}

Write-Host '==> Building release'
& $cargo build --release
if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }

$artifact = Join-Path $projectRoot 'target\x86_64-pc-windows-gnu\release\moread.exe'
if (-not (Test-Path $artifact)) { throw "Build artifact was not found: $artifact" }

if (-not $NoCopy) {
    $releaseDirectory = Join-Path $projectRoot 'release\lightweight'
    New-Item -ItemType Directory -Force -Path $releaseDirectory | Out-Null
    Get-Process moread -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Milliseconds 500
    Copy-Item -LiteralPath $artifact -Destination (Join-Path $releaseDirectory 'moread.exe') -Force
    Write-Host "==> Copied to $releaseDirectory\moread.exe"
}

Write-Host '==> Build succeeded'
