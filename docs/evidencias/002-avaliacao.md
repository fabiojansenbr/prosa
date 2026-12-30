# Comparação de precisão · item 1.6

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios](../../specs/002-avaliacao.md)

Em 28/12/2026, a versão 0.3.1 (`4b1c99e`) e o motor após a entrega 001 produziram o mesmo texto bruto em todos os 210 pares. O teste detectaria regressões nessas frases, mas não demonstrou melhoria de precisão. As duas versões devolveram texto vazio no controle de silêncio com cada modelo.

## O que foi medido

Cada executável recebeu os mesmos 105 WAVs em cada modelo. Usamos 52 originais, suas cópias com ruído e dois segundos de silêncio digital como controle, totalizando 420 transcrições. Os hashes de cada entrada foram conferidos nas duas execuções. Cada áudio é um ditado independente em português. O exemplo processa o arquivo inteiro com a CPU aquecida, sem microfone, colagem, memória por aplicativo ou IA de revisão.

- 20 gravações do [Common Voice em português, revisão congelada do espelho CC0](https://huggingface.co/datasets/MatheusMarquesEiras/mozilla-common-voice-converted-to-parquet-pt/blob/909d996a2a84784f1eae8da8a8329f7539a1f43a/README.md). São 20 identificadores distintos, quatro por grupo de sotaque autodeclarado. Nove falas têm até cinco segundos. Os trechos incluem termos de anatomia, física e desenvolvimento. O [seletor](../../scripts/amostras-precisao.py) exige pelo menos dois votos favoráveis e nenhum contrário e verifica a revisão, as referências, os rótulos e os bytes dos MP3. A segunda coleta reproduziu os WAVs e manifestos byte a byte.
- Quatro [gravações já incluídas no projeto](../../crates/prosa-local/tests/audio/), sem atribuição regional.
- 28 falas sintéticas locais, 14 frases por voz do macOS. Luciana e Joana dizem os mesmos nomes próximos, termos técnicos e expressões curtas. Não contam como pessoas na análise regional.
- Ruído gaussiano com relação sinal/ruído de 15 dB sobre o RMS do arquivo todo. Uma semente por original, PCM mono de 16 kHz e 16 bits. Os dez termos de teste competem no dicionário em todos os áudios, inclusive sem termos.

## Erros por palavra

Cada célula mostra a distância de edição em palavras dividida pelo total de palavras de referência. Usamos minúsculas e NFC, preservando acentos e separando por caracteres não alfanuméricos. A contagem inclui inserções e pode exceder o total de palavras. “4” e “quatro” contam como palavras diferentes. Os valores se aplicam igualmente às duas versões.

| Amostra | Small original | Small com ruído | Base original | Base com ruído |
| --- | ---: | ---: | ---: | ---: |
| BR Norte | 7/31 | 12/31 | 15/31 | 16/31 |
| BR Nordeste | 1/22 | 4/22 | 4/22 | 10/22 |
| BR Sudeste | 3/27 | 4/27 | 3/27 | 5/27 |
| BR Sul | 9/20 | 13/20 | 21/20 | 18/20 |
| Portugal | 17/29 | 19/29 | 19/29 | 23/29 |
| Projeto, sem região | 1/36 | 3/36 | 7/36 | 12/36 |
| **Todas as vozes humanas** | **38/165 (23,0%)** | **55/165 (33,3%)** | **69/165 (41,8%)** | **84/165 (50,9%)** |
| Síntese, nomes | 9/52 | 32/52 | 34/52 | 43/52 |
| Síntese, termos técnicos | 10/26 | 11/26 | 16/26 | 18/26 |
| Síntese, frases curtas | 1/14 | 7/14 | 6/14 | 9/14 |

As frases e dificuldades variam por região. Usar cada linha para comparar versões sobre a mesma fala. Não inferir um ranking de sotaques. As amostras são pequenas e as cópias com ruído não são falantes adicionais.

## Acerto do termo esperado

Correspondência de palavra inteira sem distinção de caixa. O acerto de um nome não compensa erros em outras palavras para o cálculo acima.

| Termos nas falas sintéticas | Small original | Small com ruído | Base original | Base com ruído |
| --- | ---: | ---: | ---: | ---: |
| Sara/Lara, Marina/Mariana e Bruno/Breno | 11/12 | 10/12 | 8/12 | 7/12 |
| GitHub, Kubernetes, PostgreSQL e Docker | 5/8 | 5/8 | 3/8 | 4/8 |

No Base, em quatro áudios dos 105 apareceu pelo menos um termo sugerido ausente da referência. Três eram falas humanas e um era uma cópia sintética com ruído. No Small não houve essa ocorrência. A próxima comparação deve observar especialmente essas inserções. Os resultados não comprovam as metas do piloto nem medem o efeito das correções aprendidas na etapa de revisão.

## Reprodução

Máquina do ensaio com macOS 26.5.2, Apple M2, Rust 1.95.0 e Whisper Q8_0. Usar Python 3.10 ou posterior, curl, ffmpeg e as vozes locais. O seletor baixa apenas as amostras públicas e os metadados de verificação. O ensaio não envia gravações. Manter os WAVs e os resultados em pasta temporária. Usar os mesmos casos para todas as execuções, pois as vozes do sistema podem mudar.

Na raiz do repositório, definir `PROSA_TEST_MODEL` e `PROSA_ASSISTANT_MODEL` com os caminhos locais do Small Q8_0 e Base Q8_0. Compilar cada motor em sua própria pasta. O único código copiado para a base é o [exemplo de avaliação](../../crates/prosa-local/examples/avaliar.rs).

```sh
set -eu
d=$(mktemp -d)
raiz=$PWD
mkdir "$d/base" "$d/reais"
git archive 4b1c99e Cargo.lock Cargo.toml crates | tar -x -C "$d/base"
cp crates/prosa-local/examples/avaliar.rs "$d/base/crates/prosa-local/examples/"
(cd "$d/base" && cargo build --release --locked -p prosa-local --example avaliar)
cargo build --release --locked -p prosa-local --example avaliar
(cd "$d/reais" && python3 "$raiz/scripts/amostras-precisao.py")
python3 scripts/avaliar-precisao.py "$d/casos" --reais "$d/reais/manifest.tsv"
for modelo in "$PROSA_TEST_MODEL" "$PROSA_ASSISTANT_MODEL"; do
  python3 scripts/avaliar-precisao.py "$d/casos" --modelo "$modelo" \
    --antes "$d/base/target/release/examples/avaliar" --depois target/release/examples/avaliar
done
```

O [comparador](../../scripts/avaliar-precisao.py) mantém um JSON por modelo no diretório de casos e emite JSON por grupo. A medição da entrega 001 usou áudio em fluxo contínuo e três sugestões diferentes. Evitar misturar as duas séries. O item 1.6 cobre a realização do ensaio. As metas quantitativas do piloto continuam em aberto.
