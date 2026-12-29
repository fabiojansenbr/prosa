#requires -Version 5.1
# -Modelo e a pasta produzida por scripts/ensaio-pacotes-windows.py --sandbox.
# Trabalha em copias descartaveis. Nenhum instalador, ensaio.ps1 ou .wsb e executado.
param([Parameter(Mandatory)][string] $Modelo)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$modeloLocal = (Get-Item -LiteralPath $Modelo).FullName
$raiz = Join-Path ([IO.Path]::GetTempPath()) ('Prosa & ' + [char]0xe7 + ' ' + [guid]::NewGuid())
$kit = Join-Path $raiz 'kit'
$entrada = Join-Path $kit 'entradas'
$gerador = Join-Path $kit 'preparar-instaladores.ps1'
$nomes = 'Prosa_0.3.0_x64-setup.exe', 'Prosa_0.3.1_x64-setup.exe', 'pacotes.json', 'ensaio.ps1'
$tempOriginal = $env:TEMP
$tmpOriginal = $env:TMP
$tmpdirOriginal = $env:TMPDIR
$recusas = 0

function Exigir([bool] $Ok, [string] $Mensagem) {
    if (-not $Ok) { throw $Mensagem }
}

function Recusar([string] $Motivo) {
    $antes = [IO.Directory]::GetFiles($raiz, '*.wsb', [IO.SearchOption]::AllDirectories).Length
    try {
        $null = & $gerador
    } catch {
        if (-not $_.Exception.Message.StartsWith($Motivo, [StringComparison]::Ordinal)) { throw }
        $depois = [IO.Directory]::GetFiles($raiz, '*.wsb', [IO.SearchOption]::AllDirectories).Length
        Exigir ($antes -eq $depois) 'Gerou .wsb para entrada invalida'
        $script:recusas++
        return
    }
    throw "O gerador deveria recusar: $Motivo"
}

function Conferir {
    $wsb = & $gerador
    [xml]$real = [IO.File]::ReadAllText($wsb)
    [xml]$esperado = [IO.File]::ReadAllText((Join-Path $modeloLocal 'prosa.wsb'))
    $mapa = $real.Configuration.MappedFolders.MappedFolder
    $pasta = [IO.Path]::GetDirectoryName($wsb)
    $alvo = Join-Path $pasta 'entradas'
    Exigir ($pasta -ne $kit -and $pasta.Contains('&') -and $alvo -ceq $mapa.HostFolder) 'Destino'
    Exigir ($real.SelectNodes('//MappedFolder').Count -eq 1 -and $mapa.ReadOnly -ceq 'true') 'Mapa'
    $esperado.Configuration.MappedFolders.MappedFolder.HostFolder = $alvo
    Exigir ($real.OuterXml -ceq $esperado.OuterXml) 'XML diferente do gerador Python'
    Exigir ([IO.Directory]::GetFileSystemEntries($alvo).Length -eq 4) 'Entradas extras'
    foreach ($nome in $nomes) {
        $antes = (Get-FileHash -LiteralPath (Join-Path $entrada $nome)).Hash
        $depois = (Get-FileHash -LiteralPath (Join-Path $alvo $nome)).Hash
        Exigir ($antes -eq $depois) "Copia divergente: $nome"
    }
}

try {
    $null = [IO.Directory]::CreateDirectory($entrada)
    $env:TEMP = $env:TMP = $env:TMPDIR = $raiz
    [IO.File]::Copy((Join-Path $PSScriptRoot 'preparar-instaladores.ps1'), $gerador)
    [IO.File]::WriteAllText((Join-Path $kit 'fora.txt'), 'nunca mapear')
    foreach ($nome in $nomes) {
        [IO.File]::Copy((Join-Path $modeloLocal "entradas/$nome"), (Join-Path $entrada $nome))
    }
    Conferir
    $ensaio = Join-Path $entrada 'ensaio.ps1'
    $texto = [IO.File]::ReadAllText($ensaio)
    $alternativo = $texto.Replace("`r`n", "`n")
    if ($texto -ceq $alternativo) { $alternativo = $texto.Replace("`n", "`r`n") }
    [IO.File]::WriteAllText($ensaio, $alternativo, [Text.UTF8Encoding]::new($false))
    Conferir
    foreach ($nome in $nomes) {
        $arquivo = Join-Path $entrada $nome
        $backup = Join-Path $kit $nome
        [IO.File]::Move($arquivo, $backup)
        Recusar 'Esperadas exatamente quatro'
        [IO.File]::WriteAllText($arquivo, 'alterado')
        Recusar "SHA-256 incorreto: $nome"
        [IO.File]::Delete($arquivo)
        [IO.File]::Move($backup, $arquivo)
    }
    $extra = Join-Path $entrada '.extra'
    [IO.File]::WriteAllText($extra, 'extra')
    Recusar 'Esperadas exatamente quatro'
    [IO.File]::Delete($extra)
    [IO.File]::Move($ensaio, $extra)
    Recusar 'Entrada inesperada'
    [IO.File]::Move($extra, $ensaio)
    $real = Join-Path $kit 'originais'
    [IO.Directory]::Move($entrada, $real)
    $tipo = if ($env:OS -eq 'Windows_NT') { 'Junction' } else { 'SymbolicLink' }
    $null = New-Item -ItemType $tipo -Path $entrada -Target $real
    try { Recusar 'Pasta de entradas ausente ou redirecionada' }
    finally { [IO.Directory]::Delete($entrada) }
    [IO.Directory]::Move($real, $entrada)
    if ($tipo -eq 'SymbolicLink') {
        $backup = Join-Path $kit 'roteiro.ps1'
        [IO.File]::Move($ensaio, $backup)
        $null = New-Item -ItemType SymbolicLink -Path $ensaio -Target $backup
        Recusar 'Entrada inesperada'
    }
    "OK - XML e quatro entradas em LF e CRLF, $recusas recusas. Nenhum instalador executado."
} finally {
    $env:TEMP = $tempOriginal
    $env:TMP = $tmpOriginal
    $env:TMPDIR = $tmpdirOriginal
    if (Test-Path -LiteralPath $raiz) { Remove-Item -LiteralPath $raiz -Recurse -Force }
}
