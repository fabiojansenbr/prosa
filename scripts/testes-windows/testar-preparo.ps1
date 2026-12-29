# Teste local de geracao. Nenhum .exe, .wsb ou comando de logon e executado.
param([string]$Pacote)
$ErrorActionPreference = 'Stop'
$gerador = Join-Path $PSScriptRoot 'preparar.ps1'
$raiz = Join-Path ([IO.Path]::GetTempPath()) ('prosa & ensaio ' + [char]0xe7 + ' ' + [guid]::NewGuid())
$fontes = Join-Path $raiz 'arquivos de teste & entrada'
$editor = Join-Path $fontes 'editor.exe'
$app = Join-Path $fontes 'prosa.exe'
$nomes = 'editor.exe', 'prosa.exe', 'WebView2Loader.dll', 'licencas/Prosa.txt', 'licencas/Terceiros.txt', 'licencas/whisper.cpp.txt'
$tempAnterior = $env:TEMP
$tmpAnterior = $env:TMPDIR
$tmpWinAnterior = $env:TMP

function Exigir([bool]$ok, [string]$mensagem) {
    if (-not $ok) { throw $mensagem }
}

function Recusar([hashtable]$opcoes) {
    try { $null = & $gerador @opcoes } catch { return }
    throw "O gerador aceitou uma entrada invalida: $($opcoes.Values)"
}

function Conferir([hashtable]$opcoes, [string[]]$esperados) {
    $wsb = & $gerador @opcoes
    [xml]$xml = [IO.File]::ReadAllText($wsb)
    $config = $xml.Configuration
    foreach ($recurso in 'Networking', 'ClipboardRedirection', 'AudioInput', 'VideoInput') {
        Exigir ($config.$recurso -ceq 'Disable') "$recurso ativo"
    }
    Exigir ($xml.SelectNodes('//MappedFolder').Count -eq 1) 'Quantidade de pastas'
    $mapa = $config.MappedFolders.MappedFolder
    Exigir ($mapa.ReadOnly -ceq 'true' -and $mapa.SandboxFolder -ceq 'C:\EnsaioEditor') 'Mapeamento'
    $entrada = $mapa.HostFolder
    Exigir ($entrada -eq (Join-Path (Split-Path $wsb) 'entrada') -and $entrada.Contains('&')) 'Pasta temporaria'
    Exigir (@(Get-ChildItem -LiteralPath $entrada -File -Recurse -Force).Count -eq $esperados.Count) 'Arquivos extras'
    foreach ($nome in $esperados) {
        $antes = (Get-FileHash -LiteralPath (Join-Path $fontes $nome)).Hash
        $depois = (Get-FileHash -LiteralPath (Join-Path $entrada $nome)).Hash
        Exigir ($antes -eq $depois) "Copia diferente: $nome"
    }
    $comando = $config.LogonCommand.Command
    if ($esperados.Count -eq 1) {
        Exigir ($comando -ceq 'cmd.exe /d /k C:\EnsaioEditor\editor.exe --sandbox') 'Modo editor'
    } else {
        Exigir ($comando -cmatch '^powershell.exe -NoLogo -NoProfile -NoExit -Command "([^"]+)"$') 'Console'
        $codigo = $Matches[1]
        $erros = $null
        $arvore = [Management.Automation.Language.Parser]::ParseInput($codigo, [ref]$null, [ref]$erros)
        Exigir ($erros.Count -eq 0) 'Comando malformado'
        $chamadas = $arvore.FindAll({param($n) $n -is [Management.Automation.Language.CommandAst]}, $true)
        $binarios = @($chamadas | Where-Object { $_.GetCommandName() -like '*.exe' })
        Exigir ($binarios.Count -eq 2) 'Executaveis inesperados'
        Exigir ($binarios[0].Extent.Text -ceq '& C:\EnsaioEditor\editor.exe --sandbox') 'Ensaio ausente'
        Exigir ($binarios[1].Extent.Text -ceq '& C:\EnsaioEditor\prosa.exe --version') 'Versao ausente'
        Exigir ($codigo.Contains('Para abrir manualmente: C:\EnsaioEditor\prosa.exe')) 'Instrucao ausente'
    }
}

try {
    $null = New-Item -Type Directory -Path (Join-Path $fontes 'licencas')
    $env:TEMP = $env:TMP = $env:TMPDIR = $raiz
    foreach ($nome in $nomes) {
        $destino = Join-Path $fontes $nome
        if ($Pacote) {
            Copy-Item -LiteralPath (Join-Path $Pacote $nome) -Destination $destino
        } else {
            [IO.File]::WriteAllText($destino, "amostra $nome")
        }
    }
    [IO.File]::WriteAllText((Join-Path $fontes 'ignorar.txt'), 'privado')
    $completo = @{ Executavel = $editor; Aplicativo = $app }
    Conferir @{ Executavel = $editor } @('editor.exe')
    Conferir $completo $nomes
    Recusar @{ Executavel = $fontes }
    Recusar @{ Executavel = (Join-Path $fontes 'ignorar.txt') }
    Recusar @{ Executavel = (Join-Path $fontes 'ausente.exe') }
    Recusar @{ Executavel = $editor; Aplicativo = $editor }
    Recusar @{ Executavel = $editor; Aplicativo = $fontes }
    foreach ($nome in $nomes[1..5]) {
        $fonte = Join-Path $fontes $nome
        Move-Item -LiteralPath $fonte -Destination "$fonte.bak"
        Recusar $completo
        Move-Item -LiteralPath "$fonte.bak" -Destination $fonte
    }
    'OK - editor e aplicativo, XML, copias e 10 recusas'
} finally {
    $env:TEMP = $tempAnterior
    $env:TMP = $tmpWinAnterior
    $env:TMPDIR = $tmpAnterior
    if (Test-Path -LiteralPath $raiz) { Remove-Item -LiteralPath $raiz -Recurse -Force }
}
