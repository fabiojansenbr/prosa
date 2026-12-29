# O `prosa-local` no Prosa

A crate transcreve com o Whisper dentro do próprio processo, na placa de vídeo quando há uma, e
enquanto a pessoa fala. Ela não depende do resto do Prosa.

## 1. Como manter

`vendor/whisper.cpp` é a versão 1.9.6 com oito mudanças, explicadas em
`vendor/whisper.cpp/PROSA.md`. Para atualizar, refaça-as sobre a versão nova.

Para desenvolver sem placa nem Vulkan: `cargo build -p prosa-local --no-default-features`. O recurso
`cuda` é opcional, só para um pacote à parte: exige o CUDA Toolkit e não foi compilado nem testado.

## 2. O que a crate oferece

| Item | Para quê |
|---|---|
| `Engine::load(arquivo, Options)` | abre o modelo; bloqueia |
| `Engine::warm_up()` | faz três passagens e mede a última com 5 s de fala |
| `Engine::warm_up_until(aguardando)` | permite dispensar as passagens restantes na CPU quando já há fala |
| `Engine::start_stream(&Dictation, parcial)` | começa um ditado; volta na hora |
| `Stream::feeder()`, `Feeder::push` | recebe o áudio de 16 kHz mono; não espera por nada |
| `Stream::finish(&cancelar)` | texto final |
| `Engine::transcribe(pcm, &Dictation, &cancelar)` | um áudio inteiro |
| `Engine::retranscribe(pcm, &Dictation, &cancelar)` | releitura manual com a janela completa |
| `Engine::device()` | aparelho em uso agora |
| `Engine::is_loaded()` | falso com o modelo fora da memória, ou se o motor parou: abra outro |
| `Engine::is_fallback()` | o processador está no lugar de uma placa que falhou |
| `devices()` | aparelhos; é o que carrega o driver de vídeo |
| `download(...)`, `verify(modelo, pasta)` | baixar conferindo a soma; conferir de novo, apagando o que não bate |
| `model::{MODELS, by_id, recommended}`, `Model::{installed, lighter}` | catálogo |

`Options`: `device`, `threads` (0 escolhe) e `idle_unload`.

`Dictation`: `languages` e `words`. **Mande o idioma sempre que souber.** Sem ele, palavra solta e ruído
erram mais; a seção 8 tem os números. As `words` são o dicionário: só cabem uns 140 tokens, então as
mais importantes vêm primeiro.

Ambas as chamadas de aquecimento bloqueiam quem as chamou. A consulta
`aguardando` roda na thread do motor e precisa retornar prontamente, sem
esperar pelo próprio motor. Na CPU primária a consulta ocorre **antes**
de cada uma das três passagens. Se indicar fala, o retorno é `Ok(None)`.
Quando a fala já aguarda a primeira passagem, o motor aprende o custo
com a primeira leitura de voz. Até lá, os perfis Equilibrado e Máxima precisão
só antecipam texto nas pausas e o Rápido espera o fechamento do trecho.
A GPU e a CPU que assume após falha da GPU mantêm as três passagens.
Só use `Ok(Some(velocidade))` para sugerir um modelo mais leve.
Veja a [comparação de abertura](../../docs/evidencias/035-inicio.md).

## 3. O que o motor resolve sozinho

- **Repetir em português** usa o algarismo quando ele e a forma por extenso
  do mesmo valor praticamente empatam. O desempate cobre tokens inteiros de
  zero e de dois a nove com espaço inicial. Exclui “um” e “uma”, que podem ser
  artigos. Veja os [limites e o teste entre dispositivos](../../docs/evidencias/035-r16.md#repetir-em-português).
- **Placa que falha**: o processador assume no mesmo ditado, sem perder texto. O motor tenta a placa de
  novo depois de 5 minutos, com ninguém ditando. A espera dobra a cada falha, e depois de seis ele
  desiste até o app abrir de novo.
- **Aparelho lento**: se uma leitura passa de 1 s, o motor para de reler e de adiantar texto, e lê de
  uma vez o que se acumulou.
- **Defeito no texto parcial**: um pânico na função que recebe o parcial perde só o parcial.
- **Microfone com defeito**: `NaN`, infinito e valores fora de -1 a 1 são corrigidos na entrada.
- **Arquivo errado ou cortado**: vira `Error::BadModel` antes de chegar ao whisper.cpp.
- **Sair do programa.** A ponte impede novas aberturas, espera até 10 s pelas operações de
  abertura, enumeração e liberação em curso e fecha os modelos. No Linux com Vulkan, se
  essas operações terminaram e não há outros consumidores, libera os dispositivos antes
  da desmontagem do driver. A espera pela fila da GPU não tem prazo próprio. Veja o
  [ensaio de encerramento](../../docs/evidencias/025-releitura.md#omarchy-com-rtx-5070-laptop).
- **Escolher o processador** não carrega o driver do Vulkan. Antes carregava.
- **Demora rara**: se `finish()` passar de 2 s, o motor escreve em `stderr` o que leu, quanto demorou e
  por quê, sem nada do que foi dito. Com `PROSA_WHISPER_LOG=1`, escreve sempre.

## 4. O que cabe ao app

O Prosa já faz tudo isto:

- marcar em disco o uso da placa (`prosa-placa`), para abrir no processador depois de uma queda do
  driver: o motor roda dentro do app, e um driver com defeito ainda pode derrubar os dois. A nova
  tentativa do motor com a placa, 5 minutos depois de uma falha, roda fora dessa marca;
- trocar de motor só quando ninguém está ditando;
- tentar o WAV inteiro se a leitura ao vivo falhar;
- mostrar o texto parcial só como prévia. Ele muda: o motor relê trechos com mais contexto.

## 5. Pacotes

| Sistema | Para compilar | Para usar |
|---|---|---|
| Arch | `cmake clang shaderc vulkan-headers spirv-headers` | nada obrigatório; com placa, `vulkan-icd-loader` e o driver |
| Windows | CMake, Visual C++, Vulkan SDK 1.4 | nada; `vulkan-1.dll` vem com o driver de vídeo |
| macOS | CMake e as ferramentas do Xcode | nada |

- O programa não é ligado ao Vulkan: procura a biblioteca ao usar a placa e, sem ela, usa o
  processador.
- **Windows, pasta de compilação curta.** O gerador dos programas da placa cria muitas subpastas e passa
  do limite de 260 letras. Use `CARGO_TARGET_DIR=C:\t`, como o fluxo do GitHub já faz.
- **Windows, bibliotecas do Visual C++.** O C++ é compilado com elas dentro (`MultiThreaded` em
  `build.rs`), como o Tauri faz com o Rust. O passo "Conferir as bibliotecas exigidas pelo Prosa" do
  fluxo falha se `prosa.exe` pedir `MSVCP140` ou `VCRUNTIME140`.
- As licenças do Prosa e do whisper.cpp (MIT) já vão em todos os pacotes.

## 6. Testes

    cargo test -p prosa-local
    PROSA_TEST_MODEL=ggml-small-q8_0.bin cargo test --release -p prosa-local --test modelo -- \
      --ignored --test-threads 1

Os 15 testes de `tests/modelo.rs` precisam de um modelo. `PROSA_TEST_DEVICE=cpu` os roda no processador.

## 7. Decisões que não são óbvias

- **Cancelamento da codificação.** Uma leitura abandonada porque chegou mais áudio
  retorna `1`. Uma falha do aparelho retorna `-1`, mesmo quando ocorre logo após
  um cancelamento. [Teste os dois caminhos](../../scripts/testes-motor/README.md)
  com o mesmo modelo aberto antes de substituir o código nativo.

- **Trecho de até 8 s.** Toda pausa fecha um trecho; sem pausa, o corte cai no ponto mais baixo do som
  aos 8 s. O limite era 20 s: a espera no fim caiu, e o `small` ao vivo passou a errar um pouco mais.
- **Corte sem pausa é remendado.** O pedaço seguinte é lido junto com o anterior, e as duas leituras são
  casadas palavra por palavra.
- **Janela reduzida.** O codificador lê só o tamanho do trecho, com folga de 2 s, e não 30 s. Quando o
  resultado é duvidoso, pode haver uma segunda leitura com janela de 15 s.
- **Códigos repetidos.** Se a primeira leitura do Preciso contiver apenas o mesmo “código N”
  mais de uma vez (quatro a seis algarismos), o motor pode refazer a leitura com a janela
  completa no lugar da tentativa de 15 s. A nova leitura precisa confirmar o idioma e todos os
  dígitos com menos ocorrências. Texto anterior ou tempo estimado acima do orçamento desativam
  essa tentativa. O orçamento não limita a duração real de uma leitura já iniciada.
  Veja [os controles de repetição](../../docs/evidencias/025-releitura.md).
- **Fim conferido.** Se o Whisper quer parar cedo, o fim é comparado com o de um áudio mudo. Só para se
  for mesmo fim, e não se o texto ainda é curto demais para tanta fala.
- **Repetição não apaga o resto.** O laço é cortado e a leitura recomeça depois dele.
- **Texto inventado.** Cada trecho recebe uma nota de fala. Frases que o Whisper costuma inventar
  ("Obrigado por assistir") pedem nota maior; despedidas curtas depois de fala são aceitas.
- **Leitura adiantada.** Com 60 ms de silêncio o motor já lê o trecho em aberto. Se a pessoa parou
  mesmo, o texto está pronto antes de `finish()`.
- **Threads.** `threads: 0` usa os núcleos de verdade, no máximo oito; no Apple Silicon, só os rápidos.


## 8. O que foi medido

Palavras erradas em 434 clipes, no Metal. "Ao vivo" é o áudio chegando em pedaços, como no app.

| Modelo | Ao vivo | Inteiro |
|---|---|---|
| `large-v3-turbo-q8_0` | 5,86% | 5,20% |
| `large-v3-turbo-q5_0` | 6,03% | 5,25% |
| `small-q8_0` | 11,9% | 10,5% |
| `small-q5_1` | 12,3% | 10,7% |
| `base-q8_0` | 20,4% | 19,1% |

Memória numa RTX 5070 com Vulkan, em MiB. O motor pede cerca de 1.050 no `turbo-q8_0`; o resto é do driver.

| Modelo | Aquecido | 60 ditados seguidos |
|---|---|---|
| `large-v3-turbo-q8_0` | 1.066 | 1.363 |
| `large-v3-turbo-q5_0` | 781 | 1.059 |
| `small-q8_0` | 489 | 1.323 |
| `small-q5_1` | 418 | 734 |
| `base-q8_0` | 209 | 726 |

- O uso estabiliza: em 252 ditados, com áudio longo e dicionário, parou em 1.407 no 42º.
- Soltar e abrir o modelo seis vezes levou a 1.903, também estável. Solto, o processo ainda segurava 850.
- O app aberto mostrou 1.994. Só o `turbo-q8_0` passou por esses dois casos. Para os outros, `Model::card`
  soma ao valor da tabela a mesma diferença, cerca de 600.
- A saída durante a abertura do Vulkan já causava falha na 0.2.0. Veja a
  [reprodução e os testes no Omarchy](../../docs/evidencias/021-plataformas.md).

## Encerramento

O aplicativo interrompe novas aberturas antes de chamar `EngineGroup::shutdown`.
O grupo encerra também motores retidos por um ditado ou uma transcrição. O dono de
cada motor continua responsável por registrá-lo antes de liberar o acesso dos demais
usuários. A saída deve ser solicitada fora do callback de transcrição.

No Linux com Vulkan, uma saída explícita do processo durante a descoberta da placa pode
começar a desmontar o driver antes dos callbacks de `atexit`. O executável do aplicativo
e os testes do motor usam `-Wl,--wrap=exit` para aguardar o código nativo antes de chamar
o `exit` original com o mesmo status. A proteção cobre chamadas a `exit` ligadas ao
executável. Não intercepta sinais fatais, `_exit` ou chamadas internas de bibliotecas
dinâmicas. Ao integrar o motor em outro executável, consulte
`DEP_PROSA_WHISPER_WRAP_EXIT` no script de compilação, como em
[crates/prosa/build.rs](../prosa/build.rs). A flag de ligação não é herdada pelo Cargo.

Limites conhecidos: o `small` no processador pode perder uma fala muito curta e solta ("E aí?"), e raros
trechos duvidosos levam cerca de 1 s no `turbo`, por causa da segunda leitura.
