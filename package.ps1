$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$env:CXXFLAGS = "/d1trimfile:$HOME\.cargo\registry\src\"
$env:CARGO_ENCODED_RUSTFLAGS = "-C", "target-feature=+crt-static", "--remap-path-prefix=$HOME=~", "--remap-path-prefix=$PSScriptRoot=." -join [char]0x1f
cargo build --release
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$folder = "dist\Luxury UI"
New-Item -ItemType Directory -Force $folder | Out-Null
$files = 'target\release\luxury.exe', 'assets\Restore Windows.cmd', 'assets\Start here.txt', 'assets\Licences.txt'
$files | ForEach-Object { Copy-Item $_ $folder -Force }
Copy-Item target\release\luxury.exe "dist\Luxury UI Setup.exe" -Force
$zip = "dist\luxury-ui-$version.zip"
Compress-Archive -Path $folder -DestinationPath $zip -Force
(Get-FileHash $zip -Algorithm SHA256).Hash.ToLower() | Out-File "$zip.sha256" -Encoding ascii
Get-Item $zip
