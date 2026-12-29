# R16 · Primeiro ditado na abertura da CPU

[Plano](../PRD-evolucao-do-prosa.md) · [Abertura anterior](026-primeiro-ditado.md) · [Motor](../../crates/prosa-local/src/engine.rs) · [Integração](../../crates/prosa-local/INTEGRACAO.md)

A abertura do Whisper já executa o codificador para guardar o silêncio que completa cada trecho. Quando um ditado aguardava a CPU primária, o Prosa ainda exigia uma leitura sintética de cinco segundos de áudio e vinte passos de decodificação. Esses cinco segundos descrevem a entrada do teste. O tempo de processamento depende da máquina.

- Se o ditado já aguarda o motor após a carga, a primeira leitura passa a ser a da fala. Se a reserva chegar durante uma leitura de aquecimento, a leitura termina antes de liberar o motor.
- O custo da primeira leitura válida de voz passa a orientar o trabalho opcional. Antes de conhecer esse custo, o motor espera a primeira pausa para tentar antecipar o texto. No perfil Rápido espera o primeiro trecho fechado. Isso pode adiar a prévia de uma fala contínua sem pausas.
- A abertura abreviada continua sem recomendar troca de modelo por lentidão. O aquecimento sem reserva, a calibração explícita, a GPU e a CPU que assume após falha da GPU nessa abertura mantêm três leituras.
- A carga do modelo e a preparação do silêncio continuam necessárias. Uma falha restrita ao decodificador pode agora aparecer no ditado em espera. A proteção contra falhas da placa e a validação do arquivo permanecem ativas.

## Controles

Na R15, os dois controles de regressão detectaram uma leitura sintética mesmo com uma reserva já pendente e o tratamento de custo desconhecido como processamento rápido. Ambos passaram após a correção. O teste do agendamento simula reservas antes de cada passagem e uma falha durante uma passagem.

Com Small Q8_0, o teste do motor confirmou que o silêncio manteve o custo desconhecido, a primeira leitura de voz ensinou o custo e uma calibração completa posterior voltou a fornecer uma medição. O [teste de prévias](../../crates/prosa-local/tests/modelo.rs) também passou na CPU com quatro áudios enviados em blocos de 20 ms, em tempo real. O motor entregou pelo menos quatro prévias e a última coincidiu com o texto final.

Para repetir com Small Q8_0, defina `PROSA_TEST_MODEL` com o caminho do modelo.

```sh
cargo test --release --locked --offline -p prosa-local --lib engine::tests
cargo test --release --locked --offline -p prosa-local --lib pending_cpu_dictation -- --ignored
PROSA_TEST_DEVICE=cpu cargo test --release --locked --offline -p prosa-local --test modelo the_live_text_grows_and_ends_like_the_final -- --ignored
cargo test --release --locked --offline -p prosa-core --test primeiro_ditado -- --ignored --nocapture
```

## Comparação no M2

Em 29/12/2026, no macOS 26.5.2, comparamos dois executáveis em modo de produção do [teste de reserva durante a abertura](../../crates/prosa-core/tests/primeiro_ditado.rs). A usou as fontes arquivadas da R15. B usou a mesma árvore com apenas `crates/prosa-local/src/engine.rs` desta entrega. Os [registros das 16 execuções](035-inicio.json) incluem SHA-256 dos executáveis, do arquivo modificado, dos modelos e do áudio.

O [comparador](../../scripts/medir-primeiro-ditado.py) abre um processo novo a cada rodada, em ordem ABBA BAAB por modelo. O teste usa duas threads de CPU, português e o [terceiro áudio de teste](../../crates/prosa-local/tests/audio/fala3.wav) em blocos de 320 amostras sem pausa. A mediana até o primeiro texto inclui a abertura. O tempo de CPU do processo inclui também a segunda transcrição e o encerramento. O microfone, a interface e a colagem ficam fora desse ensaio.

| Modelo Q8_0 | Versão | Abertura | Até o primeiro texto | CPU do processo |
| --- | --- | ---: | ---: | ---: |
| Small | A | 7.324 ms | 8.129 ms | 7.946 ms |
| Small | B | 4.389 ms | 4.943 ms | 6.916 ms |
| Base | A | 1.772 ms | 2.081 ms | 2.763 ms |
| Base | B | 993 ms | 1.226 ms | 2.142 ms |

Cada modelo repetiu o mesmo texto nas duas versões e nos dois ditados de cada processo. O Small acertou a frase. O Base continuou trocando “Sicília” por “cicilha”. A carga de compilações e de outros testes variou durante a coleta. Com quatro observações por condição e uma única frase, o ensaio confirma que foi possível entregar o primeiro texto antes nesse cenário. A melhoria garantida pelo controle de regressão é a eliminação de uma leitura sintética quando a reserva já chegou. A variação de tempo depende do ambiente.

Para reproduzir, em cada árvore compile o teste com `cargo test --release --locked --offline -p prosa-core --test primeiro_ditado --no-run`. Guarde os executáveis em caminhos distintos, indicados por `ANTES` e `DEPOIS`. Rode o comando uma vez por modelo.

```sh
python3 -B scripts/medir-primeiro-ditado.py "$ANTES" "$DEPOIS" "$PROSA_TEST_MODEL"
```

## Nova série sem compilação

Repetimos as oito execuções por modelo com os mesmos binários, após a compilação do aplicativo. Ainda havia serviços do sistema e verificações de pacote em andamento. As transcrições coincidiram com as da primeira série, inclusive o erro do Base. Os tempos abaixo são medianas em processos novos, com cache do sistema operacional disponível. Os dados de cada rodada estão em [sem_compilacao](035-inicio.json).

| Modelo Q8_0 | Versão | Abertura | Até o primeiro texto | CPU do processo |
| --- | --- | ---: | ---: | ---: |
| Small | A | 2017 ms | 2284 ms | 4767 ms |
| Small | B | 1774 ms | 2040 ms | 4269 ms |
| Base | A | 626 ms | 716 ms | 1480 ms |
| Base | B | 554 ms | 646 ms | 1335 ms |

A redução da mediana até o primeiro texto foi de aproximadamente 245 ms no Small e 69 ms no Base. A diferença observada foi menor que na série sob carga. Não extrapolamos o resultado de uma frase para todos os ditados.
