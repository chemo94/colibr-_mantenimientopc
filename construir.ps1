# Genera dist\Colibri-Comunidad.exe con el codigo publico: solo Community
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
New-Item dist, target -ItemType Directory -Force | Out-Null
# Evita que las rutas de esta PC, con el nombre del usuario, queden dentro del .exe
$cfg = "$PSScriptRoot\target\rutas.toml"
$toml = "[target.x86_64-pc-windows-msvc]`nrustflags = ['--remap-path-prefix=$env:USERPROFILE=~', '--remap-path-prefix=$PSScriptRoot=colibri']`n"
[IO.File]::WriteAllText($cfg, $toml)
cargo build --locked --release --config $cfg
if ($LASTEXITCODE) { exit 1 }
Copy-Item target\release\Colibri.exe dist\Colibri-Comunidad.exe -Force
Get-FileHash dist\Colibri-Comunidad.exe | Format-Table Hash, Path -AutoSize
