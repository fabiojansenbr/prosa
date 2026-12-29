#requires -Version 5.1
# Gerado em pasta exclusiva por ensaio-pacotes-windows.py. Somente Windows Sandbox.
param([switch] $ConferirEntradas)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Confirm-ProsaFile([string] $Path, [string] $Expected) {
    if ($Expected -notmatch '^[a-f0-9]{64}$' -or -not [IO.File]::Exists($Path) -or
        ([IO.File]::GetAttributes($Path) -band [IO.FileAttributes]::ReparsePoint) -or
        (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash -ne $Expected) {
        throw "Arquivo inesperado: $Path"
    }
}

# Uma pasta redirecionada pode preservar todos os hashes e impedir o uso do perfil.
function Confirm-ProsaDirectory([string] $Path) {
    if (-not [IO.Directory]::Exists($Path) -or
        ([IO.File]::GetAttributes($Path) -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Pasta inesperada: $Path"
    }
}

function Confirm-ProsaFiles($Package, [string] $Install, [hashtable] $ProfileHashes) {
    Confirm-ProsaDirectory $Install
    Confirm-ProsaDirectory (Join-Path $Install 'licencas')
    foreach ($item in $Package.files.PSObject.Properties) {
        Confirm-ProsaFile (Join-Path $Install $item.Name) $item.Value
    }
    foreach ($file in $ProfileHashes.Keys) {
        Confirm-ProsaDirectory ([IO.Path]::GetDirectoryName($file))
        Confirm-ProsaFile $file $ProfileHashes[$file]
    }
}

# Comparacoes linguisticas do PowerShell podem ignorar caracteres dentro do caminho.
function Test-ProsaPathValue($Value, [string] $Expected, [bool] $AllowUnquoted) {
    if ($Value -isnot [string]) { return $false }
    $comparison = [StringComparison]::OrdinalIgnoreCase
    return ([string]::Equals($Value, '"' + $Expected + '"', $comparison) -or
            ($AllowUnquoted -and [string]::Equals($Value, $Expected, $comparison)))
}

function Confirm-ProsaRegistration($Entry, [string] $Version, [string] $Install) {
    $uninstaller = Join-Path $Install 'uninstall.exe'
    if ($Entry.DisplayVersion -isnot [string] -or
        -not [string]::Equals($Entry.DisplayVersion, $Version, [StringComparison]::Ordinal) -or
        -not (Test-ProsaPathValue $Entry.InstallLocation $Install $true) -or
        -not (Test-ProsaPathValue $Entry.UninstallString $uninstaller ($uninstaller -notmatch '\s')) -or
        -not (Test-Path -LiteralPath $uninstaller -PathType Leaf)) {
        throw 'Registro ou desinstalador inconsistente.'
    }
}

function New-ProsaMarkers([string] $config, [string] $install) {
    $profileHashes = @{}
    $markers = @{
        (Join-Path $config 'config.json') = '{"interface":"pt"}'
        (Join-Path $install 'prosa.db') = 'marcador de historico de teste'
        # Simula uma interrupcao com dados ainda fora do banco principal.
        # O NSIS silencioso nao abre o Prosa nem executa recuperacao do SQLite.
        (Join-Path $install 'prosa.db-wal') = 'ditado pendente de checkpoint'
        (Join-Path $install 'atalhos.json') = '[{"name":"ensaio","text":"Mensagem de teste"}]'
        (Join-Path $install 'audio/amostra.wav') = 'marcador de audio de teste'
        (Join-Path $install 'assistant/library.sqlite3') = 'biblioteca sintetica do assistente'
        (Join-Path $install 'assistant/library.sqlite3-journal') = 'dados para recuperar a biblioteca'
        (Join-Path $install 'modelos/ggml-base-q8_0.bin') = 'modelo sintetico de teste'
    }
    foreach ($file in $markers.Keys) {
        $parent = [IO.Path]::GetDirectoryName($file)
        [void][IO.Directory]::CreateDirectory($parent)
        Confirm-ProsaDirectory $parent
        if (Test-Path -LiteralPath $file) { throw "Destino ocupado: $file" }
        [IO.File]::WriteAllText($file, $markers[$file])
        $profileHashes[$file] = (Get-FileHash -Algorithm SHA256 -LiteralPath $file).Hash
    }
    return $profileHashes
}

function Confirm-ProsaClosed {
    if (Get-Process -Name prosa -ErrorAction SilentlyContinue) {
        throw 'Ensaio inconclusivo. O Prosa esta aberto e pode alterar o perfil. Feche a sandbox.'
    }
}

function Confirm-ProsaPackage($Package) {
    Confirm-ProsaClosed
    $setup = Join-Path $PSScriptRoot $Package.name
    Confirm-ProsaFile $setup $Package.sha256
    $job = Start-Process -FilePath $setup -ArgumentList '/S' -PassThru
    if (-not $job.WaitForExit(180000)) { throw "Instalador excedeu 180 s. Feche a sandbox." }
    if ($job.ExitCode -ne 0) { throw "Instalador falhou com codigo $($job.ExitCode)." }
    Confirm-ProsaClosed
    Confirm-ProsaFiles $Package $install $profileHashes
    $exe = Join-Path $install 'prosa.exe'
    $fileVersion = (Get-Item -LiteralPath $exe).VersionInfo.FileVersion
    if (-not [string]::Equals($fileVersion, $Package.version, [StringComparison]::Ordinal)) {
        throw "FileVersion incorreta em $exe"
    }
    $entry = Get-ItemProperty -LiteralPath $uninstallKey
    Confirm-ProsaRegistration $entry $Package.version $install
    Write-Host "OK Prosa $($Package.version), executavel, licencas, registro e $($profileHashes.Count) arquivos de perfil."
}

$manifest = [IO.File]::ReadAllBytes((Join-Path $PSScriptRoot 'pacotes.json'))
$sha = [Security.Cryptography.SHA256]::Create()
try {
    $actual = [BitConverter]::ToString($sha.ComputeHash($manifest)).Replace('-', '')
} finally {
    $sha.Dispose()
}
if ($actual -ne '__MANIFEST_SHA256__') {
    throw 'Manifesto alterado. Gere novamente a pasta do ensaio.'
}
$packages = [Text.Encoding]::UTF8.GetString($manifest) | ConvertFrom-Json
if ($packages.Count -ne 2 -or $packages[0].version -ne '0.3.0' -or $packages[1].version -ne '0.3.1') {
    throw 'Esperados os pacotes 0.3.0 e 0.3.1, nessa ordem.'
}
foreach ($pkg in $packages) {
    if ($pkg.name -cne "Prosa_$($pkg.version)_x64-setup.exe" -or
        (($pkg.files.PSObject.Properties.Name | Sort-Object) -join ',') -cne
        'licencas/Prosa.txt,licencas/Terceiros.txt,licencas/whisper.cpp.txt,prosa.exe,uninstall.exe') {
        throw 'Manifesto local incorreto.'
    }
    Confirm-ProsaFile (Join-Path $PSScriptRoot $pkg.name) $pkg.sha256
}
if ($ConferirEntradas) {
    Write-Host 'OK entradas. Nenhum instalador executado.'
    return
}
if ($env:OS -ne 'Windows_NT' -or $env:USERNAME -ne 'WDAGUtilityAccount' -or
    $env:PROCESSOR_ARCHITECTURE -ne 'AMD64' -or $env:PROCESSOR_ARCHITEW6432 -or
    $PSScriptRoot -ne 'C:\EnsaioProsa' -or -not [Environment]::Is64BitOperatingSystem) {
    throw 'Use apenas o Windows Sandbox x64 descartavel gerado pelo ensaio.'
}

$install = Join-Path $env:LOCALAPPDATA 'Prosa'
$config = Join-Path $env:APPDATA 'prosa'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Prosa'
if ((Test-Path $install) -or (Test-Path $config) -or (Test-Path $uninstallKey)) {
    throw 'Perfil ou instalacao existente. Reabra uma sandbox limpa.'
}
$profileHashes = @{}
Confirm-ProsaPackage $packages[0]
$profileHashes = New-ProsaMarkers $config $install
Confirm-ProsaPackage $packages[1]
Confirm-ProsaPackage $packages[0]
Write-Host 'OK instalacao, atualizacao e reversao. Feche a sandbox para descartar o perfil.'
