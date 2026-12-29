# Gera o arquivo .wsb para inspecao. Nao abre a sandbox nem executa os binarios.
param(
    [Parameter(Mandatory)][string]$Executavel,
    [ValidateNotNullOrEmpty()][string]$Aplicativo
)
$ErrorActionPreference = 'Stop'
$arquivo = Get-Item -LiteralPath $Executavel
if ($arquivo.PSIsContainer -or $arquivo.Extension -ne '.exe') {
    throw 'Informe o executavel de ensaio do editor.'
}

$arquivos = @{ 'editor.exe' = $arquivo.FullName }
$comando = 'cmd.exe /d /k C:\EnsaioEditor\editor.exe --sandbox'
if ($PSBoundParameters.ContainsKey('Aplicativo')) {
    $app = Get-Item -LiteralPath $Aplicativo
    if ($app.PSIsContainer -or $app.Name -ne 'prosa.exe') {
        throw 'Informe o caminho de prosa.exe.'
    }
    $arquivos['prosa.exe'] = $app.FullName
    foreach ($nome in 'WebView2Loader.dll', 'licencas/Prosa.txt', 'licencas/Terceiros.txt', 'licencas/whisper.cpp.txt') {
        $origem = Join-Path $app.DirectoryName $nome
        if (-not (Test-Path -LiteralPath $origem -PathType Leaf)) {
            throw "Arquivo necessario ausente: $nome"
        }
        $arquivos[$nome] = $origem
    }

    # O pipeline espera tambem por um executavel GUI e captura sua saida redirecionada.
    $ensaio = @'
$ErrorActionPreference = 'Stop'
& C:\EnsaioEditor\editor.exe --sandbox
if ($LASTEXITCODE -ne 0) { throw 'Falha no ensaio do editor' }
$versao = & C:\EnsaioEditor\prosa.exe --version | Out-String
if ($LASTEXITCODE -ne 0 -or $versao.Trim() -cnotmatch '^prosa [0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.+-]+)?$') { throw 'Falha em prosa --version' }
Write-Host ('OK - ' + $versao.Trim())
Write-Host 'Para abrir manualmente: C:\EnsaioEditor\prosa.exe'
'@
    $comando = 'powershell.exe -NoLogo -NoProfile -NoExit -Command "' + ($ensaio -replace '\r?\n', '; ') + '"'
}

$pasta = Join-Path ([IO.Path]::GetTempPath()) ('prosa-editor-' + [guid]::NewGuid())
$entrada = Join-Path $pasta 'entrada'
$null = New-Item -Type Directory -Path $entrada
if ($arquivos.ContainsKey('prosa.exe')) {
    $null = New-Item -Type Directory -Path (Join-Path $entrada 'licencas')
}
foreach ($item in $arquivos.GetEnumerator()) {
    Copy-Item -LiteralPath $item.Value -Destination (Join-Path $entrada $item.Key)
}
$caminho = [Security.SecurityElement]::Escape($entrada)
$comandoXml = [Security.SecurityElement]::Escape($comando)
$configuracao = @"
<Configuration>
  <Networking>Disable</Networking>
  <ClipboardRedirection>Disable</ClipboardRedirection>
  <AudioInput>Disable</AudioInput>
  <VideoInput>Disable</VideoInput>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>$caminho</HostFolder>
      <SandboxFolder>C:\EnsaioEditor</SandboxFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
  </MappedFolders>
  <LogonCommand>
    <Command>$comandoXml</Command>
  </LogonCommand>
</Configuration>
"@
$destino = Join-Path $pasta 'editor.wsb'
[IO.File]::WriteAllText($destino, $configuracao, [Text.UTF8Encoding]::new($false))
$destino
