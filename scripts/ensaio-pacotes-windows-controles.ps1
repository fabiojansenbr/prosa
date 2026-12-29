#requires -Version 7
# Chamado por --controles na pasta descartável. Nunca chama o instalador.
param([Parameter(Mandatory)][string] $Root)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:rejections = 0
function Confirm-Rejection([scriptblock] $Action, [string] $Expected) {
    try {
        & $Action
    } catch {
        if ($_.Exception.Message -notlike "*$Expected*") { throw }
        $script:rejections++
        return
    }
    throw "O controle deixou passar um erro esperado em $Expected"
}

# Fazer todas as trocas em cópias novas, inclusive no teste do manifesto.
$work = Join-Path $Root ([guid]::NewGuid().ToString())
$inputs = Join-Path $work 'validação & controle'
[void](New-Item -ItemType Directory -Path $work)
Copy-Item -LiteralPath (Join-Path $Root 'validação & controle/entradas') -Destination $inputs -Recurse
$scriptPath = Join-Path $inputs 'ensaio.ps1'
. $scriptPath -ConferirEntradas

# Simular o processo apenas neste escopo, sem consultar a sessão pessoal.
& {
    function Get-Process([string] $Name) {
        if ($Name -ne 'prosa') { throw 'Processo errado no controle.' }
        if ($aberto) { [PSCustomObject]@{ ProcessName = $Name } }
    }
    $aberto = $false
    Confirm-ProsaClosed
    $aberto = $true
    Confirm-Rejection { Confirm-ProsaClosed } 'Ensaio inconclusivo'
}

$install = Join-Path $work 'Prosa em teste'
$config = Join-Path $work 'Roaming/prosa'
[void][IO.Directory]::CreateDirectory($install)
$uninstaller = Join-Path $install 'uninstall.exe'
$profileHashes = @{}
foreach ($index in 0, 1, 0) {
    $package = $packages[$index]
    $version = $package.version
    $dir = Join-Path $Root $version
    foreach ($item in $package.files.PSObject.Properties) {
        if ($item.Name -eq 'uninstall.exe') { continue }
        $file = Join-Path $install $item.Name
        [void][IO.Directory]::CreateDirectory((Split-Path -Parent $file))
        [IO.File]::Copy((Join-Path $dir $item.Name), $file, $true)
    }
    if ($profileHashes.Count) {
        # Todos os arquivos já mudaram, exceto o desinstalador.
        Confirm-Rejection { Confirm-ProsaFiles $package $install $profileHashes } 'Arquivo inesperado'
    }
    [IO.File]::Copy((Join-Path $dir 'uninstall.exe'), $uninstaller, $true)
    $entry = [PSCustomObject]@{
        DisplayVersion = $version
        InstallLocation = '"' + $install + '"'
        UninstallString = '"' + $uninstaller + '"'
    }
    Confirm-ProsaFiles $package $install $profileHashes
    Confirm-ProsaRegistration $entry $version $install
    Write-Host "OK simulação $version, $($profileHashes.Count) marcadores."
    if (!$profileHashes.Count) {
        $profileHashes = New-ProsaMarkers $config $install
    }
}

foreach ($property in 'DisplayVersion', 'InstallLocation', 'UninstallString') {
    $old = $entry.$property
    $entry.$property = 'outro'
    Confirm-Rejection { Confirm-ProsaRegistration $entry $version $install } 'Registro ou desinstalador'
    foreach ($code in 0x00AD, 0x200B, 0x2060) {
        $entry.$property = $old.Insert(3, [string][char]$code)
        Confirm-Rejection { Confirm-ProsaRegistration $entry $version $install } 'Registro ou desinstalador'
    }
    $entry.$property = $old
}
foreach ($property in 'InstallLocation', 'UninstallString') {
    $old = $entry.$property
    $entry.$property = $old.ToUpperInvariant()
    Confirm-ProsaRegistration $entry $version $install
    foreach ($invalid in $old.TrimStart('"'), $old.TrimEnd('"'), ('"' + $old + '"')) {
        $entry.$property = $invalid
        Confirm-Rejection { Confirm-ProsaRegistration $entry $version $install } 'Registro ou desinstalador'
    }
    $entry.$property = $old
}
$entry.InstallLocation = $install
Confirm-ProsaRegistration $entry $version $install
$entry.UninstallString = $uninstaller
Confirm-Rejection { Confirm-ProsaRegistration $entry $version $install } 'Registro ou desinstalador'
$entry.UninstallString = '"' + $uninstaller + '"'
$files = foreach ($item in $package.files.PSObject.Properties) { Join-Path $install $item.Name }
if ($files.Count -ne 5 -or $profileHashes.Count -ne 8) { throw 'Faltam arquivos no controle.' }
$shortcuts = Join-Path $install 'atalhos.json'
$original = [IO.File]::ReadAllBytes($shortcuts)
[IO.File]::WriteAllText($shortcuts, '[]')
Confirm-Rejection { Confirm-ProsaFiles $package $install $profileHashes } 'Arquivo inesperado'
[IO.File]::WriteAllBytes($shortcuts, $original)

# O hash não distingue o perfil de um link para outra cópia idêntica.
# No Windows, criar links de arquivo pode exigir privilégio. Verificar a
# pasta com uma junção local e reservar o link de arquivo para Unix.
if (-not $IsWindows) {
    $backup = "$shortcuts.bak"
    [IO.File]::Move($shortcuts, $backup)
    [void](New-Item -ItemType SymbolicLink -Path $shortcuts -Target $backup)
    Confirm-Rejection { Confirm-ProsaFiles $package $install $profileHashes } 'Arquivo inesperado'
    [IO.File]::Delete($shortcuts)
    [IO.File]::Move($backup, $shortcuts)
}
$linkType = if ($IsWindows) { 'Junction' } else { 'SymbolicLink' }
foreach ($folder in 'audio', 'assistant', 'modelos') {
    $path = Join-Path $install $folder
    $backup = "$path.bak"
    [IO.Directory]::Move($path, $backup)
    [void](New-Item -ItemType $linkType -Path $path -Target $backup)
    Confirm-Rejection { Confirm-ProsaFiles $package $install $profileHashes } 'Pasta inesperada'
    [IO.Directory]::Delete($path)
    [IO.Directory]::Move($backup, $path)
}
# Exigir estes caminhos mesmo se o gerador de marcadores passar a usar outro nome.
foreach ($name in 'assistant/library.sqlite3', 'modelos/ggml-base-q8_0.bin',
                  'prosa.db-wal', 'assistant/library.sqlite3-journal') {
    $path = Join-Path $install $name
    [IO.File]::Move($path, "$path.bak")
    Confirm-Rejection { Confirm-ProsaFiles $package $install $profileHashes } 'Arquivo inesperado'
    [IO.File]::Move("$path.bak", $path)
}
Confirm-ProsaFiles $package $install $profileHashes
Write-Host 'OK redefinição dos atalhos e troca de caminhos do perfil recusadas.'

foreach ($file in $files + @($profileHashes.Keys)) {
    $bytes = [IO.File]::ReadAllBytes($file)
    [IO.File]::WriteAllText($file, 'trocado')
    Confirm-Rejection { Confirm-ProsaFiles $package $install $profileHashes } 'Arquivo inesperado'
    [IO.File]::WriteAllBytes($file, $bytes)
}
Confirm-ProsaFiles $package $install $profileHashes
[IO.File]::WriteAllText($uninstaller, '')
Confirm-Rejection { Confirm-ProsaFiles $package $install $profileHashes } 'Arquivo inesperado'
[IO.File]::Delete($uninstaller)
Confirm-Rejection { Confirm-ProsaRegistration $entry $version $install } 'Registro ou desinstalador'
Write-Host 'OK controles de arquivos, perfil, desinstalador e registro simulado.'

$setup = Join-Path $inputs $packages[0].name
$stream = [IO.File]::OpenWrite($setup)
try { $stream.WriteByte(0) } finally { $stream.Dispose() }
Confirm-Rejection { & $scriptPath -ConferirEntradas } 'Arquivo inesperado'
$json = Join-Path $inputs 'pacotes.json'
$altered = (Get-FileHash -Algorithm SHA256 -LiteralPath $setup).Hash.ToLowerInvariant()
[IO.File]::WriteAllText($json, [IO.File]::ReadAllText($json).Replace($packages[0].sha256, $altered))
Confirm-Rejection { & $scriptPath -ConferirEntradas } 'Manifesto alterado'
Write-Host 'OK troca do instalador recusada com e sem troca da soma. Nenhuma instalação executada.'
Write-Host "OK $script:rejections alterações recusadas na simulação."
