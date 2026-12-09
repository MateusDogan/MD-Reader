# Registra o Leitor MD no "Abrir com" do Windows (somente para o usuário atual, sem admin).
$ErrorActionPreference = 'Stop'
$exe  = "$env:LOCALAPPDATA\Programs\LeitorMD\leitor_md.exe"
$cmd  = "`"$exe`" `"%1`""
$C    = 'HKCU:\Software\Classes'
$exts = '.md', '.markdown'

function Set-Default($path, $value) {
    New-Item $path -Force | Out-Null
    Set-ItemProperty $path '(default)' $value
}

# ProgID
Set-Default "$C\LeitorMD.md" 'Documento Markdown'
Set-ItemProperty "$C\LeitorMD.md" 'FriendlyTypeName' 'Documento Markdown'
Set-Default "$C\LeitorMD.md\DefaultIcon" "`"$exe`",0"
Set-Default "$C\LeitorMD.md\shell\open\command" $cmd

# Applications\leitor_md.exe
$A = "$C\Applications\leitor_md.exe"
Set-Default "$A\shell\open\command" $cmd
Set-ItemProperty $A 'FriendlyAppName' 'Leitor MD'
New-Item "$A\SupportedTypes" -Force | Out-Null

# Capabilities + RegisteredApplications (aparece em Aplicativos padrão)
$cap = 'HKCU:\Software\LeitorMD\Capabilities'
New-Item "$cap\FileAssociations" -Force | Out-Null
Set-ItemProperty $cap 'ApplicationName' 'Leitor MD'
Set-ItemProperty $cap 'ApplicationDescription' 'Leitor leve de Markdown'
New-Item 'HKCU:\Software\RegisteredApplications' -Force | Out-Null
Set-ItemProperty 'HKCU:\Software\RegisteredApplications' 'LeitorMD' 'Software\LeitorMD\Capabilities'

foreach ($ext in $exts) {
    # App padrão para a extensão (vale enquanto não houver outra escolha em "Sempre usar")
    if (-not (Test-Path "$C\$ext")) { New-Item "$C\$ext" | Out-Null }
    Set-ItemProperty "$C\$ext" '(default)' 'LeitorMD.md'

    New-Item "$C\$ext\OpenWithProgids" -Force | Out-Null
    New-ItemProperty "$C\$ext\OpenWithProgids" -Name 'LeitorMD.md' -Value '' -PropertyType String -Force | Out-Null
    New-ItemProperty "$A\SupportedTypes" -Name $ext -Value '' -PropertyType String -Force | Out-Null
    Set-ItemProperty "$cap\FileAssociations" $ext 'LeitorMD.md'

    # Lista que o submenu "Abrir com" do Explorer usa
    $fe = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\$ext\OpenWithProgids"
    New-Item $fe -Force | Out-Null
    New-ItemProperty $fe -Name 'LeitorMD.md' -Value ([byte[]]@()) -PropertyType None -Force | Out-Null

    # Lista de apps recentes (MRU) do "Abrir com": entra como primeira opção
    $ol = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\$ext\OpenWithList"
    New-Item $ol -ErrorAction SilentlyContinue | Out-Null
    $props = Get-ItemProperty $ol
    $letra = ($props.PSObject.Properties | Where-Object { $_.Name -match '^[a-z]$' -and $_.Value -eq 'leitor_md.exe' }).Name
    if (-not $letra) {
        $usadas = $props.PSObject.Properties | Where-Object { $_.Name -match '^[a-z]$' } | ForEach-Object Name
        $letra = [char[]](97..122) | ForEach-Object { [string]$_ } | Where-Object { $usadas -notcontains $_ } | Select-Object -First 1
        Set-ItemProperty $ol $letra 'leitor_md.exe'
    }
    $mru = ([string]$props.MRUList) -replace $letra, ''
    Set-ItemProperty $ol 'MRUList' ($letra + $mru)
}

# Avisa o Explorer que as associações mudaram
Add-Type -Namespace W -Name S -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int e,int f,System.IntPtr a,System.IntPtr b);' -ErrorAction SilentlyContinue
[W.S]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
Write-Host "Leitor MD registrado para $($exts -join ', ')"
