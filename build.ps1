$ErrorActionPreference = 'Stop'
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location $PSScriptRoot
try {
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        '-Ctarget-feature=+crt-static'
        "--remap-path-prefix=$PSScriptRoot=nfa-tool"
        "--remap-path-prefix=$env:USERPROFILE=user"
    ) -join [char]31
    cargo build --release --locked --target x86_64-pc-windows-msvc --target-dir target
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed.' }
    Copy-Item -LiteralPath 'target\x86_64-pc-windows-msvc\release\nfa.exe' -Destination 'nfa.exe' -Force
    Write-Host "Built $PSScriptRoot\nfa.exe"
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
    Pop-Location
}
