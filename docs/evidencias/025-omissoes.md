# 5.5 · Omissões em falas curtas

[Metas](025-metas.md) · [Colagem](025-colagem.md) · [Reprodução dos controles](../../scripts/e2e-linux/README.md#controles-curtos-no-mac) · [Hashes e resultados dos controles](025-controles.json)

**29/12/2026.** Mantivemos o filtro de silêncio. Nas gravações em que o
motor não devolveu texto, só uma das 11 leituras rejeitadas estava correta.
O filtro também impediu que o Prosa escrevesse sobre ruído.

## Em que ponto o texto desapareceu

No Apple M2, em CPU, usamos português fixo, sem dicas, e os mesmos
39 originais de até cinco segundos do [ensaio de colagem](025-colagem.md).
Foram 11 áudios humanos e 28 sintéticos. Os modelos foram Base e Small Q8_0.
Cada arquivo inteiro foi entregue individualmente ao motor aquecido.
Uma cópia temporária do [decodificador](../../crates/prosa-local/src/decode.rs)
registrou a decisão de `is_silence` antes de limpar o candidato. A
instrumentação ficou fora do aplicativo e dos pacotes de validação.
O avaliador recompilado sem a instrumentação reproduziu os 78 textos,
inclusive os vazios.

- **Base.** As nove omissões tinham candidatos. Só “Sim.” estava correto.
  Nesses nove casos, aceitar tudo trocaria 32 erros por omissão por 22
  erros de reconhecimento. Entre os erros havia trocas de nomes técnicos.
- **Small.** As duas omissões tinham candidatos incorretos. Aceitá-los
  manteria os cinco erros de palavra dessas duas frases.
- **Segunda leitura.** Nos 39 originais, com os parâmetros normais, não
  observamos uma primeira leitura aceita pelo filtro seguida de outra
  rejeitada na tentativa de recuperação com janela maior.

As 11 omissões são observações de dois modelos sobre a mesma seleção.
Não comprovam a causa das falhas no Omarchy, que incluem captura em
tempo real. Em particular, o efeito de liberar texto em ruído não entra
na taxa de erro das 39 falas.

## Controles independentes

Usamos mais 16 frases sintéticas em português brasileiro, com 53 palavras,
nomes, datas, números e expressões cotidianas. A voz Luciana leu as frases
a 150, 165, 175 ou 190 palavras por minuto. Outros 16 WAVs contêm silêncio
digital, estalos, ruído baixo ou de intensidade variável, com quatro
durações por tipo, entre 0,65 e 4,5 segundos. Os 32 arquivos regerados
pelo [roteiro](../../scripts/e2e-linux/controles_curtos.py) coincidiram
por SHA-256 com os do ensaio. O avaliador de produção reproduziu as
contagens da leitura normal.

Cada modelo manteve os 16 controles sem texto. Antes do descarte final,
havia candidatos com palavras em cinco controles por modelo. Se todos
passassem, seriam 12 palavras inventadas pelo Base e cinco pelo Small.
Também executamos `what_is_not_speech_gives_no_text` em cada modelo.
O teste passou com dicionário ativo, em arquivo e em fluxo, para silêncio,
chiado, zumbido, acordes e batidas. Com o Small em CPU, passaram também
os 15 testes opcionais do arquivo `modelo.rs`, incluindo releitura,
cancelamento, histórico de contexto e encerramento com uma parcial ativa.
Essa execução em CPU não exercita a falha de uma GPU real.

```sh
PROSA_TEST_MODEL="$modelos/ggml-small-q8_0.bin" PROSA_TEST_DEVICE=cpu \
  cargo test --release --locked -p prosa-local --test modelo -- --ignored --test-threads 1
```

## Antecipar o início do áudio

Adicionamos 100 ou 200 ms de amostras zeradas no começo de cada trecho,
logo após o ajuste de volume no decodificador temporário. Com a leitura
normal, foram 71 WAVs × 2 modelos × 3 condições, ou 426 leituras.
A contagem usa [erros de palavra](../../scripts/avaliar-precisao.py),
incluindo omissões. Os controles sem fala ficaram vazios nas seis séries.

| Modelo e silêncio inicial extra | Omissões em 39 | Erros em 152 palavras | Omissões em 16 adicionais | Erros em 53 palavras |
| --- | ---: | ---: | ---: | ---: |
| Base, nenhum | 9 | 87 | 1 | 28 |
| Base, 100 ms | 9 | 88 | 0 | 26 |
| Base, 200 ms | 9 | 87 | 0 | 22 |
| Small, nenhum | 2 | 41 | 0 | 18 |
| Small, 100 ms | 1 | 50 | 0 | 18 |
| Small, 200 ms | 3 | 45 | 0 | 19 |

No Small, 100 ms recuperaram uma entrega, mas aumentaram o número de erros
de 41 para 50. No Base, os ganhos nos 16 casos adicionais não se repetiram
no conjunto de 39. Mantivemos a janela e os critérios de descarte originais.
Esse experimento modifica o início de um trecho já segmentado. A última
sílaba em microfone físico continua pendente.

## Gravação cv9353 com o Preciso

Em 29/12/2026, conferimos por escuta a referência de seis palavras,
“Ri melhor quem ri por último”. As três cópias da gravação usadas para
audição, transcrição e envio ao ensaio no Omarchy têm o mesmo SHA-256
`d27f828cbf3f0d7cf6ba9bf7ebcc4df02f19fc4d1d5fda1b2bd1db7acd2b6563`.
As [três tentativas na RTX](025-wayland.md#omarchy-com-rtx) ficaram sem
texto. A ausência também ocorreu ao entregar o arquivo inteiro diretamente
ao motor no M2, tanto em CPU quanto em Metal, com português e sem dicas.

No diagnóstico temporário em CPU, a primeira tentativa e a recuperação
com 768 quadros ficaram abaixo do critério de fala. A melhor hipótese
teve nota −1,16, abaixo do limite −1. O candidato descartado somaria oito
erros de palavra, frente às seis omissões. A releitura manual com janela
completa produziu cinco erros em CPU e em Metal. Isso explica o descarte
observado na CPU. Não temos a nota interna das tentativas da RTX.

Em Metal, experimentamos também 31 variações do mesmo arquivo, incluindo
corte, ritmo, ganho e filtragem. Dezesseis ficaram sem texto e quinze
geraram frases incorretas. Os melhores resultados, com remoção de ruído
ou banda de 300 a 3.200 Hz, ainda tinham três erros. Não alteramos o
filtro nem o pré-processamento a partir desse caso.

Para repetir as duas leituras sem instrumentação, use o arquivo original
em `wav` e o caminho do modelo Large V3 Turbo Q8_0 em `modelo`. Troque
`metal` por `cpu` para a conferência no processador.

```sh
cargo build --release --locked -p prosa-local --example avaliar
target/release/examples/avaliar "$modelo" --backend metal "$wav"
target/release/examples/avaliar "$modelo" --backend metal --repetir "$wav"
```

O [avaliador](../../crates/prosa-local/examples/avaliar.rs) exige o
dispositivo solicitado e interrompe a execução se houver troca durante
o lote. Um pedido explícito de CUDA neste Mac retornou erro, como esperado.
A opção de releitura usa a janela completa do motor local. Ela não aciona
a interface, o armazenamento nem a revisão por IA.
