# Compila o Leitor MD em release e atualiza a cópia instalada.
# Uso:  .\atualizar.ps1            (compila e instala)
#       .\atualizar.ps1 -SemBuild  (só copia o exe já compilado)
param([switch]$SemBuild)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

if (-not $SemBuild) {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "Falha na compilação (código $LASTEXITCODE)." }
}

$origem  = Join-Path $PSScriptRoot 'target\release\leitor_md.exe'
$destDir = "$env:LOCALAPPDATA\Programs\LeitorMD"
if (-not (Test-Path $origem)) { throw "Não encontrei $origem. Rode sem -SemBuild." }

# Fecha o leitor se estiver aberto (o Windows trava o exe em uso)
$abertos = Get-Process leitor_md -ErrorAction SilentlyContinue
if ($abertos) {
    Write-Host "Fechando $($abertos.Count) janela(s) do Leitor MD..."
    $abertos | Stop-Process -Force
    $abertos | Wait-Process -Timeout 10 -ErrorAction SilentlyContinue
}

New-Item -ItemType Directory -Force $destDir | Out-Null
# O Windows pode levar um instante para liberar o arquivo após fechar o processo
for ($i = 1; $i -le 10; $i++) {
    try { Copy-Item $origem $destDir -Force; break }
    catch {
        if ($i -eq 10) { throw "Não consegui substituir o exe (ainda em uso?): $_" }
        Start-Sleep -Milliseconds 500
    }
}

# Garante que o registro do "Abrir com" está em dia
& (Join-Path $PSScriptRoot 'registrar.ps1')

$info = Get-Item (Join-Path $destDir 'leitor_md.exe')
Write-Host ("Instalado: {0} ({1:N1} MB, {2})" -f $info.FullName, ($info.Length / 1MB), $info.LastWriteTime)
