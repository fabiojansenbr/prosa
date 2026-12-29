# Precisão do ditado · evidências da entrega 001

Em 28/12/2026, o texto bruto foi idêntico nos 16 pares comparados em desenvolvimento e nos mesmos 16 pares em produção. A amostra permite detectar regressões nessas quatro frases. Ela ainda não demonstra que o Prosa ficou mais rápido ou mais preciso.

[Plano e metas](../PRD-evolucao-do-prosa.md) · [Critérios e registro da execução](../../specs/001-precisao.md)

## Experimento local

Apple M2, macOS 26.5.2, Rust 1.95.0, CPU, Whisper multilíngue Q8_0. As quatro [gravações públicas do Common Voice](../../crates/prosa-local/tests/audio/) têm 36 palavras no total. Cada uma foi usada no original e com uma cópia ruidosa. Duas versões do motor e dois modelos totalizaram 32 transcrições por perfil de compilação. A coluna de erros vale para ambas as versões nos dois perfis. Os tempos da tabela são da rodada de desenvolvimento sem compilações concorrentes.

| Modelo | Áudio | Erros / palavras | Taxa de erro | Mediana 0.3.1 | Mediana nesta entrega |
| --- | --- | --- | --- | --- | --- |
| Small | Original | 1 / 36 | 2,8% | 236 ms | 216 ms |
| Small | Com ruído | 3 / 36 | 8,3% | 87 ms | 81 ms |
| Base | Original | 3 / 36 | 8,3% | 115 ms | 133 ms |
| Base | Com ruído | 8 / 36 | 22,2% | 25 ms | 43 ms |

O tempo vai do pedido de finalização ao texto local, com o modelo aquecido. A duração restante depende da quantidade de áudio já processada em paralelo. Por isso, menor tempo nas cópias ruidosas não significa que o ruído facilite o reconhecimento. Cada mediana reúne só quatro valores. Houve variação nos dois sentidos e o aumento de 18 ms no Base merece nova medição. A rodada inicial, concorrente com outras tarefas, foi excluída dos tempos da tabela.

### Como reproduzir

1. Compilar o [exemplo medir](../../crates/prosa-local/examples/medir.rs) com `cargo build --locked -p prosa-local --example medir` na base `4b1c99e` e na versão com a mudança do motor. Guardar cada executável separadamente. O ensaio exploratório usou o perfil de desenvolvimento antes da extração da função de decisão para testes.
2. Ordenar os WAVs de `fala1` a `fala4`. Para cada arquivo PCM de 16 bits, criar uma cópia com ruído gaussiano de 15 dB de relação sinal/ruído. Usar Python, `rng = random.Random(i)` com i entre 1 e 4, calcular a raiz da média dos quadrados das amostras do arquivo inteiro e dividir por `10 ** (15 / 20)` para obter o desvio. Para cada amostra, somar `rng.gauss(0, desvio)`, arredondar e limitar ao intervalo de −32768 a 32767.
3. Executar uma rodada de cada vez, sem compilações concorrentes. Passar ao executável o arquivo do modelo, os quatro originais e as quatro cópias nessa ordem, seguidos de `--aparelho cpu --idioma pt --palavras 'Uber, Sicília, Mediterrâneo' --json saida.jsonl`. Usar um arquivo de saída por rodada. Para Small rodar primeiro a base e para Base começar pela versão nova.
4. Calcular as medianas do campo `ms` e comparar `texto` com [SAID](../../crates/prosa-local/tests/modelo.rs) por distância de edição em palavras. Somar substituições, omissões e inserções e dividir pelo total de palavras de referência. Usar minúsculas, preservar acentos e separar por caracteres não alfanuméricos. Assim, “4” e “quatro” contabilizam uma diferença.

### Conferência em modo de produção

Repeti o procedimento com `cargo build --offline --locked --release -p prosa-local --example medir` na base e no código final. As 32 leituras confirmaram os textos e as taxas de erro. Durante parte do ensaio houve compilação de testes em paralelo. O pior tempo observado foi de 1.898 ms no Small atualizado, na terceira gravação com ruído. Essa rodada sob carga não serve para estimar a latência típica.

Após o fim das compilações, repeti apenas essa cópia ruidosa de `fala3.wav` com `--vezes 4`, primeiro na versão nova e depois na base. Todas as oito transcrições produziram “A Sicília é a maior ilha do mar Mediterrâneo.” O atraso não reapareceu. Nos dois executáveis, sobrou menos de 1 ms de espera após o fim do áudio, pois o processamento acompanhou a reprodução. Isso não mede o tempo total do ditado e não determina a causa do pico sob carga.

### Limites

O exemplo mede o motor com sugestões fixas. Ele não mede aprendizado por aplicativo, revisão por IA, colagem nem tempo até a última tecla. As gravações não trazem informação suficiente sobre sotaques. A [etapa 1.6](002-avaliacao.md) ampliou a avaliação em produção com mais falantes, frases curtas, nomes próximos e termos técnicos. O ensaio incluiu inserções indevidas de termos. O efeito da revisão por IA ainda precisa de medição separada.

## Validação funcional

- Bancos SQLite temporários cobrem migração, reabertura, conflitos entre grafias, prioridades, edição e remoção. Também apliquei o SQL da migração 4 → 5 a uma cópia de teste criada a partir do esquema de 0.3.1. Os 3.000 termos, o histórico, o estilo e as estatísticas continuaram idênticos. A verificação de integridade e a de chaves estrangeiras passaram depois de editar e excluir palavras. O banco pessoal ficou intacto. A versão antiga não abre um banco migrado. Antes de experimentar no perfil real, [guardar uma cópia](../INSTALACAO.md#correções-por-aplicativo-na-versão-em-desenvolvimento).
- A primeira revisão detectou uma falha reproduzível em “Alen fez o balanço”. O teste falhou com a busca por trecho e passou após exigir um termo inteiro. “Alen e Alan” preserva as duas pessoas.
- O teste com 122 termos confere a ordem exata na abertura, no filtro de eco, no WAV e ao repetir. Quando o foco demora, o fluxo ao vivo mantém a lista global. Perguntar e Traduzir também usam a ordem global. O teste com Whisper confere o texto bruto de “Sicília” sem corrigir o resultado depois.
- A decisão de reler compara 1,20 s com 1,18 s e log de probabilidade −2,54 com −2,53. O limite de 150 ms é uma estimativa de custo. Não constitui garantia de latência no hardware.
- A conferência de nomes, números e códigos é local e baseada na grafia. Há limites para números complexos por extenso e para mudanças de sentido. O ensaio não chamou uma IA externa nem validou a captura física, a colagem ou o desempenho de uma GPU real.

## Como repetir os testes

Em um ambiente de desenvolvimento configurado, usar Node 24 e um arquivo de modelo local por variável. `PROSA_TEST_MODEL` deve apontar para Small Q8_0 e `PROSA_ASSISTANT_MODEL` para Base Q8_0. Usar `PROSA_TEST_DEVICE=cpu`. Os testes que dependem de um modelo rodam em série.

```sh
cargo fmt --all -- --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked -p prosa
cargo test --locked --release -p prosa-local --test modelo -- --ignored --test-threads=1
cargo test --locked -p prosa --bin prosa -- --ignored contextual_dictionary_with_live_audio_and_history_replay what_the_microphone_hears_reaches_the_model_even_if_it_opens_late --test-threads=1
cargo test --locked -p prosa-local --lib -- --ignored dictionary_does_not_change_the_detected_language
cargo test --locked -p prosa-core --test abertura --test assistente -- --ignored --test-threads=1
cargo test --locked --release -p prosa-local --lib -- --ignored two_hours
npm --prefix ui run check
npm --prefix ui test
npm --prefix ui run build
npm --prefix ui run fluxos
```

A suíte Rust padrão aprovou 344 testes, incluindo um exemplo da documentação. Dos 31 ignorados por padrão, 20 passaram em execuções explícitas, incluindo os 14 testes de modelo em modo de produção. Os outros 11 envolvem o cofre ou áudio do sistema, conexão externa, assinaturas ou processos auxiliares. Na interface, 49 testes e 77 fluxos passaram. Um teste condicional das paletas do Omarchy ficou de fora. O Svelte não apontou erros ou avisos.

## Conferência independente

A primeira rodada encontrou uma falha de correção de nomes, dois pontos sem prova suficiente e uma pendência de documentação. Após as correções, a revisão independente inseriu sete defeitos em uma cópia isolada. Os testes falharam nos sete casos e passaram na árvore original.

| Entrega | Estado | Critérios aprovados | Tarefas | Despachos | Rodadas | Escalações |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 001 | Concluída | 5/5 | 6/6 | 1 | 2 | 0 |

| Plano | Critério da entrega 001 | Evidência |
| --- | --- | --- |
| 1.1 Prioridade | AC-001-01 e AC-001-02 | Ordenação por frequência, contexto autorizado e limite de dicas. |
| 1.2 Aprendizado | AC-001-01 e AC-001-05 | Reabertura do banco, conflito, remoção e correção de termos inteiros. |
| 1.3 Proteção do texto | AC-001-03 | Alterações indevidas rejeitadas e pontuação válida aceita. |
| 1.4 Releitura | AC-001-04 | Limites de duração, confiança e custo, além de silêncio e cancelamento. |
| 1.5 Integração | AC-001-02, AC-001-03 e AC-001-05 | Voz real, lista de termos enviada, foco tardio e modos sem revisão. |

O item 1.6 segue no plano. A aprovação da entrega 001 não encerra a fase inteira.
