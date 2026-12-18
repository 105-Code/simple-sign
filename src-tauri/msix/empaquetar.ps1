# Empaqueta SimpleSign.exe (ya compilado con `pnpm tauri build`) como .msix para la Store.
# Uso: pwsh src-tauri/msix/empaquetar.ps1 -Salida SimpleSign-Windows.msix
# La versión del manifiesto sale de tauri.conf.json (X.Y.Z -> X.Y.Z.0, formato de Microsoft).
param([string]$Salida = 'SimpleSign-Windows.msix')
$ErrorActionPreference = 'Stop'

$raiz = Resolve-Path (Join-Path $PSScriptRoot '..')
$version = (Get-Content (Join-Path $raiz 'tauri.conf.json') -Raw | ConvertFrom-Json).version
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "Versión no soportada para MSIX: $version" }

$stage = Join-Path ([IO.Path]::GetTempPath()) 'simplesign-msix'
Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Path "$stage/Assets" | Out-Null

Copy-Item (Join-Path $raiz 'target/release/SimpleSign.exe') $stage
foreach ($l in 'StoreLogo', 'Square44x44Logo', 'Square150x150Logo') {
  Copy-Item (Join-Path $raiz "icons/$l.png") "$stage/Assets"
}
$manifiesto = (Get-Content (Join-Path $PSScriptRoot 'AppxManifest.xml') -Raw) `
  -replace '(?s)(?<=<Identity[^>]*\sVersion=")[^"]+', "$version.0"
# UTF-8 sin BOM: makeappx es estricto con la declaración XML.
[IO.File]::WriteAllText("$stage/AppxManifest.xml", $manifiesto, (New-Object Text.UTF8Encoding($false)))

# Diagnóstico: primeros bytes del manifiesto que recibe makeappx (BOM, codificación, saltos de línea).
$bytes = [IO.File]::ReadAllBytes("$stage/AppxManifest.xml")
Write-Host ('Manifiesto, primeros bytes: ' + (($bytes[0..40] | ForEach-Object { $_.ToString('X2') }) -join ' '))

$makeappx = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\makeappx.exe' |
  Sort-Object FullName | Select-Object -Last 1
if (-not $makeappx) { throw 'No se encontró makeappx.exe (Windows SDK)' }

& $makeappx.FullName pack /d $stage /p $Salida /o
if ($LASTEXITCODE -ne 0) { throw 'makeappx falló' }
