# Execute no Windows nativo, sem elevação. Só o medidor lê o modelo e o WAV do pacote.
$ErrorActionPreference = 'Stop'
$utf8 = [Text.UTF8Encoding]::new($false, $true)
$pasta = Join-Path ([IO.Path]::GetTempPath()) ('prosa-medidas-' + [guid]::NewGuid())
$null = [IO.Directory]::CreateDirectory($pasta)
$saida = Join-Path $pasta 'relatorio.json'
$medir = Join-Path $PSScriptRoot 'medir.exe'
$modelo = Join-Path $PSScriptRoot 'ggml-small-q8_0.bin'
$audio = Join-Path $PSScriptRoot 'fala3.wav'
$referencia = 'a sicília é a maior ilha do mar mediterrâneo'
$relatorio = [ordered]@{
    referencia = $referencia
    arquivos = [ordered]@{}
    dispositivos = @()
    medidas = @()
    erros = @()
}

function Normalizar-Texto([string]$texto) {
    ($texto.Normalize().ToLowerInvariant() -replace '[^\p{L}\p{N}]+', ' ').Trim()
}

$anterior = [Console]::OutputEncoding
try {
    $somas = [IO.File]::ReadAllLines((Join-Path $PSScriptRoot 'SHA256SUMS'), $utf8)
    foreach ($arquivo in $medir, $modelo, $audio) {
        $nome = [IO.Path]::GetFileName($arquivo)
        $padrao = '^[0-9a-fA-F]{64}  ' + [regex]::Escape($nome) + '$'
        $linhas = @($somas -cmatch $padrao)
        if ($linhas.Count -ne 1) { throw "Soma ausente ou repetida para $nome." }
        $hash = (Get-FileHash -LiteralPath $arquivo -Algorithm SHA256).Hash
        if ($hash -ne $linhas[0].Substring(0, 64)) { throw "SHA-256 incorreto para $nome." }
        $relatorio.arquivos[$nome] = $hash
    }
    [Console]::OutputEncoding = $utf8
    $lista = & $medir --dispositivos | Out-String
    if ($LASTEXITCODE -ne 0) { throw "Falha ao listar dispositivos (código $LASTEXITCODE)." }
    # O invólucro conserva o array de um único elemento também no PowerShell 5.1.
    $ids = (ConvertFrom-Json -InputObject ('{"ids":' + $lista + '}')).ids
    if ($ids -isnot [array] -or $ids -cnotcontains 'cpu') { throw 'Lista sem CPU ou inválida.' }
    $vistos = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($id in $ids) {
        if ($id -isnot [string] -or $id -cnotmatch '^(cpu|(?:vulkan|cuda|metal):\S.*)$' -or
            $id -match '[\x00-\x1f"]' -or !$vistos.Add($id)) {
            throw 'Identificador de dispositivo inválido ou repetido.'
        }
    }
    $relatorio.dispositivos = @('cpu') + @($ids -cne 'cpu')
    if ($ids.Count -eq 1) { Write-Host 'Só CPU disponível. Comparação com GPU pendente.' }
    $cpu = @()
    $numero = 0
    foreach ($id in $relatorio.dispositivos) {
        $numero++
        $log = Join-Path $pasta "medidas-$numero.jsonl"
        try {
            Write-Host "Medindo $id"
            & $medir $modelo $audio --aparelho $id --idioma pt --vezes 2 --json $log | Out-Host
            if ($LASTEXITCODE -ne 0) { throw "Medidor encerrou com código $LASTEXITCODE." }
            $linhas = [IO.File]::ReadAllLines($log, $utf8)
            if ($linhas.Count -ne 2) { throw 'Esperadas duas medidas.' }
            $medidas = foreach ($i in 0, 1) {
                $r = ConvertFrom-Json -InputObject $linhas[$i]
                if ($r -isnot [pscustomobject] -or ![string]::Equals($r.aparelho, $id, [StringComparison]::Ordinal) -or
                    ![string]::Equals($r.arquivo, $audio, [StringComparison]::Ordinal) -or
                    ![string]::Equals($r.modelo, [IO.Path]::GetFileName($modelo), [StringComparison]::Ordinal)) {
                    throw 'Dispositivo, arquivo ou modelo divergente.'
                }
                if (($r.ms -isnot [double] -and $r.ms -isnot [long] -and $r.ms -isnot [int]) -or
                    [double]::IsNaN($r.ms) -or [double]::IsInfinity($r.ms) -or $r.ms -lt 0 -or
                    $r.texto -isnot [string] -or $r.texto -match '^\s*\[' -or !(Normalizar-Texto $r.texto)) {
                    throw 'Texto ou duração inválidos.'
                }
                $normal = Normalizar-Texto $r.texto
                [pscustomobject]@{
                    aparelho = $id
                    tentativa = $i + 1
                    ms = $r.ms
                    texto = $r.texto
                    igual_referencia = $normal -ceq $referencia
                    igual_cpu = if ($cpu.Count -eq 2) { $normal -ceq $cpu[$i] } else { $null }
                }
            }
            if ($id -ceq 'cpu') { $cpu = @($medidas | ForEach-Object { Normalizar-Texto $_.texto }) }
            $relatorio.medidas += $medidas
        } catch {
            $relatorio.erros += "$id • $($_.Exception.Message)"
        }
    }
} catch {
    $relatorio.erros += $_.Exception.Message
} finally {
    [Console]::OutputEncoding = $anterior
    [IO.File]::WriteAllText($saida, (ConvertTo-Json -InputObject $relatorio -Depth 6), $utf8)
    Write-Output $saida
}
if ($relatorio.erros.Count) { throw ($relatorio.erros -join [Environment]::NewLine) }
