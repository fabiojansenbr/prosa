#requires -Version 5.1
# Kit de ensaio NSIS. Apenas valida e prepara o XML. Nunca inicia .exe ou .wsb.
param()
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# Entradas de scripts/ensaio-pacotes-windows.py --sandbox para 0.3.0 e 0.3.1.
# O Python grava o roteiro com LF no Mac/Linux e CRLF no Windows.
$somas = [Collections.Generic.Dictionary[string,object]]::new([StringComparer]::Ordinal)
$somas.Add('Prosa_0.3.0_x64-setup.exe', 'b5a688bd1a39f45aee1ff12f7516b0695959f7c6f2bdcae5cf120109f5de17a7')
$somas.Add('Prosa_0.3.1_x64-setup.exe', '7f32f13403070850d588a3c8fba28b47a601365402f9e71d6ed3d7788be9a03e')
$somas.Add('pacotes.json', '775ec80bb3f0f0241f2ba9a9e2c48d8d5cd3eabc321da797565ac614cdf6fd67')
$somas.Add('ensaio.ps1', @(
    '854fe120f7a392e058585714ebd4b52481c374f4d6be91a4a784eec5c51ddcff',
    'f1d366f05243e9c7f07821da68ebcbceada3a5287e3f8202f7239083acc80762'
))

function Confirm-ProsaInputs([string] $Folder) {
    if (-not [IO.Directory]::Exists($Folder) -or
        ([IO.File]::GetAttributes($Folder) -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Pasta de entradas ausente ou redirecionada.'
    }
    $items = [IO.Directory]::GetFileSystemEntries($Folder)
    if ($items.Length -ne $somas.Count) { throw 'Esperadas exatamente quatro entradas.' }
    foreach ($path in $items) {
        $name = [IO.Path]::GetFileName($path)
        if (-not $somas.ContainsKey($name) -or -not [IO.File]::Exists($path) -or
            ([IO.File]::GetAttributes($path) -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Entrada inesperada: $name"
        }
        $digest = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
        if ($somas[$name] -notcontains $digest) { throw "SHA-256 incorreto: $name" }
    }
}

$origem = Join-Path $PSScriptRoot 'entradas'
Confirm-ProsaInputs $origem
# O mapeamento nunca aponta para a pasta de downloads ou para o kit original.
$pasta = Join-Path ([IO.Path]::GetTempPath()) ('prosa-instaladores-' + [guid]::NewGuid())
$entrada = Join-Path $pasta 'entradas'
$null = [IO.Directory]::CreateDirectory($entrada)
foreach ($name in $somas.Keys) {
    [IO.File]::Copy((Join-Path $origem $name), (Join-Path $entrada $name))
}
Confirm-ProsaInputs $entrada
$caminho = [Security.SecurityElement]::Escape($entrada)
$xml = @"
<Configuration>
  <Networking>Disable</Networking>
  <ClipboardRedirection>Disable</ClipboardRedirection>
  <AudioInput>Disable</AudioInput>
  <VideoInput>Disable</VideoInput>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>$caminho</HostFolder>
      <SandboxFolder>C:\EnsaioProsa</SandboxFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
  </MappedFolders>
  <LogonCommand>
    <Command>powershell.exe -NoLogo -NoProfile -NoExit -File C:\EnsaioProsa\ensaio.ps1</Command>
  </LogonCommand>
</Configuration>
"@
$destino = Join-Path $pasta 'prosa.wsb'
[IO.File]::WriteAllText($destino, $xml, [Text.UTF8Encoding]::new($false))
$destino
