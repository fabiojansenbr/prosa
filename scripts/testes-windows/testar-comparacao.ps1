# Teste do roteiro com pwsh e Python 3 em macOS ou Linux. Não requer modelo nem GPU.
$ErrorActionPreference = 'Stop'
$raiz = Join-Path ([IO.Path]::GetTempPath()) ('prosa teste ação & placa ' + [guid]::NewGuid())
$script = Join-Path $raiz 'comparar.ps1'
$programa = Join-Path $raiz 'medir.exe'
$somas = Join-Path $raiz 'SHA256SUMS'
$utf8 = [Text.UTF8Encoding]::new($false)
$anterior = $env:TMPDIR
$original = [Console]::OutputEncoding
$simulador = @'
#!/usr/bin/env python3
import json, sys
from pathlib import Path
pasta = Path(__file__).parent
caso = (pasta / 'caso').read_text(encoding='utf-8')
ids = ['vulkan:Placa de vídeo 1', 'cpu', 'vulkan:Placa de vídeo 1 #2']
if sys.argv[1:] == ['--dispositivos']:
    if caso == 'lista': sys.exit(8)
    if caso == 'cpu': ids = ['cpu']
    if caso == 'repetido': ids.append('cpu')
    if caso == 'semcpu': ids.remove('cpu')
    print(json.dumps(ids, ensure_ascii=False))
    sys.exit()
_, modelo, wav, opcao, device, *resto, destino = sys.argv
assert opcao == '--aparelho' and device in ids
assert resto == ['--idioma', 'pt', '--vezes', '2', '--json']
assert Path(modelo) == pasta / 'ggml-small-q8_0.bin' and Path(wav) == pasta / 'fala3.wav'
assert not Path(destino).exists()
if caso == 'falha' and device == ids[0]: sys.exit(3)
with open(destino, 'x', encoding='utf-8') as out:
    for i in range(2):
        texto = 'A SICÍLIA é a maior ilha do mar Mediterrâneo!'
        if device == ids[-1] and device != 'cpu' and i: texto = 'A ilha'
        m = dict(aparelho=device, modelo=Path(modelo).name, arquivo=wav, texto=texto, ms=10.5+i)
        if device == ids[0] and i:
            if caso == 'incompleto': break
            if caso == 'json': out.write('{\n'); break
            if caso == 'extra': print(json.dumps(m), file=out)
            if caso == 'fallback': m['aparelho'] = 'cpu'
            if caso == 'tempo': m['ms'] = -1
            if caso == 'tipo': m['ms'] = '1.2'
            if caso == 'texto': m['texto'] = ' '
            if caso == 'erro': m['texto'] = '[sem fala]'
            if caso in ('modelo','arquivo'): m[caso] = 'outro'
        print(json.dumps(m, ensure_ascii=False), file=out)
'@

function Exigir($ok, $mensagem) {
    if (!$ok) { throw $mensagem }
}

function Conferir-Caso([string]$caso) {
    [IO.File]::WriteAllText((Join-Path $raiz 'caso'), $caso, $utf8)
    $falha = $false
    $caminho = $null
    try {
        & $script | ForEach-Object { $caminho = $_ }
    } catch {
        $falha = $true
    }
    Exigir ($caminho -and $caminho.StartsWith($raiz)) "Relatório ausente em $caso"
    $dados = ConvertFrom-Json -InputObject ([IO.File]::ReadAllText($caminho))
    Exigir ([Console]::OutputEncoding.CodePage -eq $original.CodePage) 'Codificação alterada'
    if ($caso -in 'duas', 'cpu') {
        Exigir (!$falha -and !$dados.erros.Count) ("Erro em $caso • " + $dados.erros)
        $n = if ($caso -eq 'cpu') { 2 } else { 6 }
        Exigir ($dados.medidas.Count -eq $n -and $dados.dispositivos.Count * 2 -eq $n) 'Contagem'
        Exigir ($dados.medidas[0].aparelho -ceq 'cpu' -and $dados.medidas[0].igual_referencia) 'CPU'
        if ($caso -eq 'duas') {
            Exigir ($dados.medidas[2].aparelho -ceq 'vulkan:Placa de vídeo 1') 'Acentos'
            Exigir ($dados.medidas[4].aparelho -ceq 'vulkan:Placa de vídeo 1 #2') 'Segunda placa'
            Exigir ($dados.medidas[4].igual_cpu -and $dados.medidas[4].igual_referencia) 'Texto igual'
            Exigir (!$dados.medidas[5].igual_cpu -and !$dados.medidas[5].igual_referencia) 'Texto diferente'
        }
    } else {
        Exigir ($falha -and $dados.erros.Count -gt 0) "Deveria recusar $caso"
        Exigir ($dados.medidas.Count -eq 0 -or $dados.medidas.Count -eq 4) "Medição parcial em $caso"
    }
    Write-Host "OK • $caso"
}

try {
    $null = [IO.Directory]::CreateDirectory($raiz)
    $env:TMPDIR = $raiz
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'comparar.ps1') -Destination $script
    [IO.File]::WriteAllText($programa, $simulador, $utf8)
    & chmod +x $programa
    if ($LASTEXITCODE) { throw 'Não foi possível preparar o simulador.' }
    $arquivos = @('medir.exe', 'fala3.wav', 'ggml-small-q8_0.bin')
    foreach ($nome in $arquivos[1..2]) { [IO.File]::WriteAllText((Join-Path $raiz $nome), 'teste') }
    $linhas = foreach ($nome in $arquivos + 'comparar.ps1') {
        (Get-FileHash -LiteralPath (Join-Path $raiz $nome)).Hash + '  ' + $nome
    }
    [IO.File]::WriteAllLines($somas, $linhas, $utf8)
    foreach ($caso in 'duas','cpu','lista','semcpu','repetido','fallback','falha','tempo','tipo','texto','erro','modelo','arquivo','json','extra','incompleto') {
        Conferir-Caso $caso
    }
    foreach ($nome in $arquivos) {
        $linhasRuins = $linhas | ForEach-Object {
            if ($_.EndsWith("  $nome")) { ('0' * 64) + "  $nome" } else { $_ }
        }
        [IO.File]::WriteAllLines($somas, $linhasRuins, $utf8)
        Conferir-Caso "alterado $nome"
    }
    [IO.File]::WriteAllLines($somas, ($linhas + $linhas[0]), $utf8)
    Conferir-Caso 'soma repetida'
} finally {
    $env:TMPDIR = $anterior
    if ([IO.Directory]::Exists($raiz)) { [IO.Directory]::Delete($raiz, $true) }
}
