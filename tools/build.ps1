# Builds the trainer and its installer into release\.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$menu = "$root\engine\CptnTrainer-src\Trainer src\CptnTrainer-menu"
Copy-Item "$root\private-data\data\*.txt" "$menu\data\" -Force
if (Test-Path "$root\private-data\src\data") { New-Item -ItemType Directory -Force "$menu\src\data" | Out-Null; Copy-Item "$root\private-data\src\data\*" "$menu\src\data\" -Force }
Copy-Item "$root\private-data\src\npc_display.inc" "$menu\src\" -Force
if (-not (Test-Path "$menu\discord-app.id")) { [IO.File]::WriteAllText("$menu\discord-app.id", '0') }
$pictures = "$root\private-data\pictures"
if (Test-Path $pictures) { python -I "$PSScriptRoot\pictures.py" $pictures } else { python -I "$PSScriptRoot\pictures.py" }
if ($LASTEXITCODE) { throw 'The pictures could not be prepared.' }
$env:CARGO_TARGET_DIR = "$root\target"
# No folder of this PC, and so no user name, in what is given out.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$rustup = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { "$env:USERPROFILE\.rustup" }
# The last one that fits wins, so the narrower folders come after.
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=home", "--remap-path-prefix=$rustup=rustup", "--remap-path-prefix=$cargoHome=cargo",
    "--remap-path-prefix=$root=ViceDeck", '-Clink-arg=/PDBALTPATH:%_PDB%') -join [char]0x1f
function Test-Private($file) {
    $bytes = [IO.File]::ReadAllBytes($file)
    $latin = [Text.Encoding]::GetEncoding(28591)
    foreach ($word in @($env:USERNAME, $env:USERPROFILE) | Where-Object { $_ -and $_.Length -ge 4 }) {
        foreach ($code in [Text.Encoding]::UTF8, [Text.Encoding]::Unicode) {
            if ($latin.GetString($bytes).IndexOf($latin.GetString($code.GetBytes($word)), [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                throw "$file names this PC's user or folders."
            }
        }
    }
}
Push-Location "$root\engine\CptnTrainer-src\Trainer src"
try { cargo build --release; if ($LASTEXITCODE) { throw 'The build failed.' } } finally { Pop-Location }
New-Item -ItemType Directory -Force "$root\release" | Out-Null
Test-Private "$root\target\release\CptnTrainer.dll"
Copy-Item "$root\target\release\CptnTrainer.dll" "$root\release\ViceDeck.dll" -Force
# The installer carries the trainer inside, so it is built last.
Push-Location "$root\installer"
try { cargo build --release; if ($LASTEXITCODE) { throw 'The installer build failed.' } } finally { Pop-Location }
Test-Private "$root\target\release\ViceDeck-Setup.exe"
# An installer window left open locks its file, but Windows lets it be moved.
$setup = "$root\release\ViceDeck-Setup.exe"
if (Test-Path $setup) { Move-Item $setup "$env:TEMP\ViceDeck-Setup-$(Get-Random).old" -Force }
Copy-Item "$root\target\release\ViceDeck-Setup.exe" $setup
Write-Host 'Ready: release\ViceDeck-Setup.exe'
