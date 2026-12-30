# Whisper Preciso · verificação adicional de transcrição

[Etapa 1.6](002-avaliacao.md) · [Motor da fase 2](006-motor.md) · [Catálogo](../../crates/prosa-local/src/model.rs)

Em 28/12/2026, repetimos a avaliação com o Whisper Large v3 Turbo Q8_0, chamado **Preciso** no Prosa. Comparamos a versão 0.3.1 (`4b1c99e`) com o motor de desenvolvimento após a fase 2, em perfil Equilibrado. O perfil regula os tempos de leitura e pode ser escolhido independentemente do modelo.

Ambos os executáveis usaram o mesmo arquivo de 874.188.075 bytes, a mesma lista de dez termos e os mesmos 105 WAVs, com conferência dos hashes. O teste usou os motores de produção compilados com Rust 1.95.0 e uma cópia temporária do [leitor de WAVs](../../crates/prosa-local/examples/avaliar.rs) que confirmou Metal após o aquecimento e a cada transcrição. A máquina era um Apple M2 com 24 GB, macOS 26.5.2. Uma tentativa preliminar em CPU, interrompida por lentidão sob carga, ficou fora dos resultados.

A comparação é entre versões do motor no mesmo aparelho. Os resultados anteriores de Base e Small foram obtidos em CPU. A GPU Vulkan do Omarchy, o microfone físico, o histórico, a revisão por IA e a colagem em outros aplicativos estão fora deste ensaio.

## Resultados

As 210 transcrições produziram **105 pares com texto bruto idêntico**. O controle de silêncio retornou texto vazio nas duas versões. Nesse conjunto, a fase 2 preservou a precisão observada na versão anterior. Uma medição com maior diversidade de falantes e ambientes ainda é necessária para estimar o desempenho no dia a dia.

As razões abaixo expressam erros por palavra de referência nas duas versões. A coluna com ruído usa as mesmas gravações com ruído gaussiano a 15 dB de relação sinal/ruído. O número de arquivos por coluna exclui o controle de silêncio.

| Grupo | Arquivos por coluna | Original | Com ruído |
| --- | ---: | ---: | ---: |
| Voz humana | 24 | 30/165 (18,2%) | 41/165 (24,8%) |
| Síntese com nomes próximos | 12 | 6/52 (11,5%) | 20/52 (38,5%) |
| Síntese com termos técnicos | 8 | 9/26 (34,6%) | 14/26 (53,8%) |
| Síntese de frases curtas | 8 | 2/14 (14,3%) | 6/14 (42,9%) |

A correspondência do termo solicitado é uma medida separada dos erros na frase inteira. O modelo acertou **11 de 12 nomes** nas falas originais e **8 de 12** com ruído. Acertou **5 de 8 termos técnicos** nos originais e **4 de 8** com ruído. Por exemplo, o nome “Lara” foi transcrito como “lera” em uma fala sintética original. Nenhuma das dez sugestões do dicionário apareceu em um áudio cuja referência não a incluísse.

Uma segunda implementação da distância de edição confirmou os totais. Em ambas as versões, o SHA-256 da sequência das 105 transcrições em UTF-8, cada uma seguida de LF na ordem do manifesto, foi `4eced75a50bfe995cd71a17f696c37bff1bc9ef2e5ffe54a2b2574fa312b3798`.

## Reprodução

Siga a [preparação do corpus](002-avaliacao.md#reprodução) na mesma máquina. Para repetir com os mesmos áudios, preserve a pasta do ensaio e seu manifesto `casos.json`. O SHA-256 da sequência dos 105 campos `sha256` no manifesto original, cada um seguido de LF, é `45a94718b14b6d15aba9159ee7461be9d06170bc12f47792955c885a2ab240b0`. Use uma cópia temporária de cada árvore de código. O catálogo fixa a revisão `5359861c739e955e79d9a303bcbc70fb988958b1` e o arquivo [ggml-large-v3-turbo-q8_0.bin](https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q8_0.bin). Verifique o SHA-256 antes do carregamento.

```sh
set -eu
cd "$d"
curl -fsSL -o ggml-large-v3-turbo-q8_0.bin \
  https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q8_0.bin
echo '317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1  ggml-large-v3-turbo-q8_0.bin' | shasum -a 256 -c -
```

Em cada cópia de `crates/prosa-local/examples/avaliar.rs`, substitua `DeviceChoice::Cpu` por `DeviceChoice::Auto`. Imediatamente após o aquecimento e após cada chamada a `engine.transcribe`, confira que o motor permaneceu em Metal.

```rust
assert!(matches!(engine.device().backend, prosa_local::Backend::Metal)
    && !engine.is_fallback());
```

Compile o exemplo em cada pasta com `cargo build --release --locked -p prosa-local --example avaliar`. Para repetir a divisão em duas execuções, defina `d` como a pasta temporária, `raiz` como a raiz do projeto e `antes` e `depois` como os caminhos absolutos dos executáveis. O exemplo recebe primeiro as gravações humanas e o controle de silêncio, depois a síntese, na ordem do manifesto em cada grupo.

```sh
python3 - "$d" <<'PY'
from pathlib import Path
import json, sys
p = Path(sys.argv[1])
rows = json.loads((p / "casos/casos.json").read_text())
for folder, synthetic in (("humanas", False), ("sintese", True)):
    target = p / folder
    target.mkdir(exist_ok=True)
    batch = [r for r in rows if r["grupo"].startswith(("Joana", "Luciana")) == synthetic]
    (target / "casos.json").write_text(json.dumps(batch))
PY
for lote in humanas sintese; do
  python3 "$raiz/scripts/avaliar-precisao.py" "$d/$lote" \
    --modelo "$d/ggml-large-v3-turbo-q8_0.bin" --antes "$antes" --depois "$depois"
done
```

Some as distâncias de edição e as palavras de referência antes de calcular os percentuais. Separe os originais e as cópias ruidosas. O controle de silêncio não entra no cálculo da taxa de erro.
