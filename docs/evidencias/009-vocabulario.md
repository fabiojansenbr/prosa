# 3.2 · Vocabulário do projeto

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios de aceite](../../specs/009-vocabulario.md) · [Guia de uso](../INSTALACAO.md#vocabulário-do-projeto-na-versão-em-desenvolvimento)

## O que mudou

- Nomes de classes, funções e bibliotecas exigiam cadastro manual → o [leitor local](../../crates/prosa-core/src/project_words.rs) sugere grafias encontradas em declarações e importações de código. Agrupa repetições, prioriza as mais frequentes e desconta as palavras já conhecidas antes de preencher a prévia.
- A pasta pode conter nomes internos → a [prévia](../../ui/src/components/Vocabulario.svelte) abre sem seleção. É possível pesquisar, filtrar, marcar termos visíveis em grupo e conferir quantos marcados ficaram fora do filtro. Só a confirmação altera o dicionário.
- Uma leitura antiga pode terminar depois de uma troca de pasta → a [sessão](../../crates/prosa/src/project_words.rs) confere se a escolha ainda é a atual. Cancelar, trocar de pasta, fechar ou recarregar a janela invalida a prévia. Confirmar consome a autorização uma única vez e usa as grafias na ordem da prévia.
- Um projeto pode deixar de ser relevante → cada [importação](../../crates/prosa-core/src/store/project.rs) recebe um identificador. A remoção confirmada afeta apenas as palavras ainda vinculadas a ela. Editar uma palavra a transforma em pessoal.

## Dados e limites

Apenas a janela principal pode abrir o seletor e operar as importações. A interface recebe o nome da pasta para o título, contagens, sugestões e o identificador da prévia. O banco guarda as palavras aprovadas e o número do lote, sem nome ou caminho da pasta. A migração 6 acrescenta uma coluna opcional e um índice parcial. Não há monitoramento da pasta. Como os termos entram no dicionário geral, os provedores configurados podem recebê-los durante o uso do Prosa.

A leitura considera somente as exclusões locais da pasta escolhida e de suas subpastas. A prioridade é de `.ignore`, seguida de `.gitignore` e `.git/info/exclude`. Uma regra local inválida ou ilegível interrompe a preparação. Ao escolher uma subpasta isoladamente, as regras dos diretórios acima dela ficam fora da leitura. Para considerar essas regras, escolha a raiz do projeto.

O limite é de 30 mil entradas antes dos filtros, 20 níveis, 1.800 arquivos de código, 256 KiB por arquivo e 16 MiB no total, incluindo regras. O leitor considera até 10 mil termos distintos e oferece até 300 por vez. A interface avisa quando a leitura atinge um limite. A extração considera declarações e importações no início de linhas de até 1.800 bytes e grafias de 3 a 48 caracteres. Os filtros de arquivos, comentários, literais e nomes sensíveis são heurísticos. Pode haver omissões ou sugestões indevidas. Revise a seleção.

## Verificações

- **Leitura e privacidade** — 13 testes no macOS com pastas temporárias. Incluem pasta vazia, deduplicação Unicode, prioridade de exclusões, regras inválidas, links, arquivos binários, atributos ocultos, limites e textos multilinha.
- **Revisão independente** — corrigimos leitura de regras ancestrais, falha ao interpretar exclusões, contagem incompleta dos limites, prévia antiga após recarga e declarações falsas dentro de strings Rust. A segunda rodada cobriu a precedência de regras, aspas em caracteres Rust, arquivos ocultos e vínculos físicos no Windows. A conferência final confirmou as correções por inspeção. No Windows, regras de exclusão com atributo oculto são permitidas apenas como filtros e continuam sujeitas às verificações de vínculos.
- **Sessão e banco** — cinco testes de integração usam arquivos e SQLite temporários. Um deles remove o arquivo antes da confirmação e verifica a grafia no modo desenvolvedor. Há testes de seleção adulterada, repetida, expirada e concorrente. Os testes do armazenamento cobrem migração desde a versão 5, reversão de falhas, edição, remoção, recriação, reabertura e atualização entre duas conexões. Os cinco comandos foram conferidos na interface, no registro Rust e nas permissões da janela principal.
- **Interface** — 50 testes unitários e 101 fluxos no Chromium, dos quais nove específicos da pasta também passaram no WebKit. O axe verificou 16 telas do dicionário em cada idioma, português, inglês e espanhol, sem apontamentos. Com 300 termos, o foco inicial abria a lista já deslocada. O ajuste coloca o foco na busca e passou no teste de teclado nos dois motores. A análise do Svelte e a compilação passaram. Esses testes usam o serviço simulado da interface.

A bateria completa no Mac com a linha de comando habilitada terminou com 415 testes Rust aprovados, zero falhas e 36 ignorados por padrão. Os ensaios opcionais de volume e voz descritos abaixo também passaram em execuções separadas. A formatação, a verificação de espaços e os links locais desta entrega foram conferidos.

## Plataformas

- **macOS** — aplicação e interface compiladas, formatação aprovada e Clippy sem avisos. A primeira bateria, iniciada durante as correções, ainda usava o caminho incorreto de `chflags` e o tratamento anterior de aspas Rust. Os dois testes passaram com o código final. Outros três testes de subprocessos excederam o prazo enquanto havia compilações concorrentes. Um script mínimo levou 13,7 s para iniciar naquele período. Os três testes passaram em série após as compilações, com os prazos e as asserções originais.
- **Omarchy/Linux** — em um projeto temporário com o leitor e os filtros compartilhados, o agente conferiu o SHA-256 da cópia. Os 12 testes do módulo e o Clippy passaram. Um ensaio adicional tornou o `.gitignore` ilegível pelo usuário com permissão `000`. O sistema devolveu `PermissionDenied` e o leitor não entregou prévia. O teste foi feito sem privilégios elevados.
- **Windows** — o leitor e seus testes passaram em `cargo check --tests` e no Clippy para os alvos x86_64 GNU e MSVC em projeto temporário isolado. A compilação cruzada não exercita as chamadas de sistema em um Windows real.

A janela nativa de escolha de pasta não foi operada manualmente. A integração Rust usa pastas temporárias reais. Os ensaios físicos de 2.4 e 2.9 seguem adiados. Não houve instalação ou publicação da versão.

## Ensaio de voz

No [teste do fluxo de ditado](../../crates/prosa/src/pipeline.rs), a declaração sintética `class Mediterrâneo {}` forneceu uma grafia à prévia. A pasta foi descartada antes de inserir a palavra. O teste verificou que o modelo local Small Q8_0 em CPU recebeu essa grafia junto de uma correção aprendida e de uma palavra do dicionário manual, tanto no fluxo em blocos quanto no arquivo inteiro e na repetição pelo histórico. As três transcrições da [amostra do repositório](../../crates/prosa-local/tests/audio/fala3.wav) passaram nas verificações de “Sicília” e “maior ilha do mar”. O teste comprova a entrega das sugestões ao motor. Uma gravação isolada não permite estimar a taxa de acertos com outros nomes e vozes.

## Ensaio de volume

O [teste de volume](../../crates/prosa-core/tests/project_words_volume.rs) usou um Apple M2, a compilação de testes sem otimizações e uma pasta temporária com 1.801 arquivos TypeScript pequenos. A primeira prévia leu 1.800 arquivos em 119 ms, exibiu 300 sugestões e sinalizou o limite. A segunda levou 120 ms e descontou os 300 termos da primeira importação. Cada lote de 300 levou cerca de 4 ms para entrar no banco.

Após editar uma palavra, fechar e reabrir o banco, a remoção dos lotes apagou 300 e 299 entradas. Restaram a palavra pessoal e a editada. Em outra pasta, 64 arquivos de 256 KiB atingiram 16 MiB em 964 ms. O arquivo seguinte, de um byte, ficou fora da leitura. São tempos de uma execução local, sem o custo do seletor ou da interface. O ensaio não mede tempo de ditado nem ganho de precisão.

No Omarchy, um segundo agente conferiu o mesmo fonte por SHA-256 e mediu somente a leitura com cache aquecido, sem SQLite. Para 1.801 arquivos sintéticos, o leitor processou 1.800 em 44,65 ms, exibiu 300 sugestões e sinalizou o limite. Com as 300 chaves conhecidas, ofereceu 300 outras em 36,11 ms, sem nenhuma repetição.

O ensaio no Linux separou o limite de arquivos do limite de sugestões usando uma classe repetida. O aviso apareceu com o arquivo 1.801 e com a entrada oculta 30.001. Com código e os três arquivos de exclusão somando exatamente 16 MiB, a prévia terminou sem aviso. Somar um byte acionou o limite. Retirar um byte de uma das regras liberou o último arquivo de código.

## Como repetir

Execute na raiz do projeto com as dependências da interface e os navegadores de teste instalados. Para os temas do Omarchy, defina `OMARCHY_THEMES`. O ensaio de voz opcional requer `PROSA_TEST_MODEL` apontando para o arquivo local do modelo Small Q8_0.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --features prosa/cli -- -D warnings
cargo build --locked --workspace --features prosa/cli
RUST_TEST_THREADS=1 cargo test --locked --workspace --features prosa/cli
cargo test --locked -p prosa-core --test project_words_volume -- --ignored --nocapture
cargo test --locked -p prosa --features cli --bin prosa contextual_dictionary_with_live_audio_and_history_replay -- --ignored --test-threads=1
npm --prefix ui run check
npm --prefix ui test
npm --prefix ui run build
npm --prefix ui run fluxos
LINGUA=pt npm --prefix ui run telas -- /tmp/prosa-009-pt dicionario
LINGUA=en npm --prefix ui run telas -- /tmp/prosa-009-en dicionario
LINGUA=es npm --prefix ui run telas -- /tmp/prosa-009-es dicionario
```
