# 4.7 · Tarefas da reunião

[Critérios de aceite](../../specs/020-tarefas.md) · [Extração](../../crates/prosa/src/assistant/notes.rs) · [Revisão](../../ui/src/components/AssistantTask.svelte) · [iCalendar](../../ui/src/lib/assistant-task.ts)

## Da fala ao arquivo

A análise da reunião solicita uma ação por tarefa, com o índice da fala. Em respostas novas, o modelo deve marcar o acordo de forma explícita. O responsável e o prazo têm índices próprios. Cada valor precisa constar literalmente na fala indicada, dentro do mesmo bloco analisado, ter até 120 caracteres e incluir a marca de confirmação. Um campo inválido é descartado de modo independente. Pausas, notas e referências fora do bloco não servem como fonte. A sessão guarda os campos opcionais junto aos próximos passos. Uma sessão anterior continua legível, sem deduzir atribuições a partir do título ou dos rótulos de voz.

Em **Resumo → Próximos passos → Revisar tarefa**, a pessoa confere o texto e pode abrir cada trecho pelo horário. Os campos começam desmarcados. O título editado, a seleção e a data escolhida valem só para a exportação. Para uma expressão como “amanhã”, o aplicativo conserva a expressão e deixa a data em branco. Só uma data literal válida no formato AAAA-MM-DD preenche o calendário automaticamente. O usuário pode ajustar ou apagar a data. A revisão fica indisponível durante a análise e depois de uma correção que deixe o resumo desatualizado.

A prévia mostra o título, a descrição e, quando escolhida, a data. **Confirmar e salvar .ics** solicita o destino pelo seletor de arquivos existente. O arquivo contém um VTODO com identificador novo, data de geração UTC, título e descrição com os horários de origem. A data escolhida gera DUE de dia inteiro. O responsável só aparece como texto da descrição. Não há convidados, envio, sincronização ou importação automática. O exportador não inclui o áudio, a transcrição completa, o resumo nem o nome da sessão. O conteúdo que a pessoa aprova no título e nos campos fica em texto simples no arquivo, separado da retenção do Prosa.

## Verificações com dados sintéticos

- **Extração** — os seis testes de `assistant::notes::tests` passaram no binário de testes recém-compilado com a opção `cli`. Três são específicos de tarefas. Eles cobrem a reabertura de sessões antigas e novas, ordenação temporal com índices independentes, propostas sem acordo, pausas, referências fora do bloco, campos malformados e recortes indevidos de nomes e números. A primeira compilação encontrou erros em outras alterações simultâneas do projeto. Após as correções paralelas, o filtro foi executado diretamente no binário compartilhado. A segunda compilação isolada, ainda na fila, foi cancelada para evitar trabalho duplicado.
- **Interface** — 17 testes focados passaram, incluindo cinco [testes de tarefas](../../ui/src/lib/assistant-task.test.ts), regressões do Assistente e catálogos. Foram verificados campos ausentes ou desmarcados, fontes inválidas, resumo desatualizado, datas ambíguas e impossíveis, ano bissexto, ausência de convites, escape de texto, quebras CRLF e linhas de até 75 octetos em UTF-8. A análise Svelte focada nos componentes de revisão e tarefa não apontou erros nem avisos.
- **Interação** — o [fluxo isolado](../../ui/scripts/tarefas.mjs) passou no Chromium e no WebKit em PT, EN e ES. Em cada execução, os três botões de origem entregaram os índices corretos. Cancelar a prévia não acionou o salvamento. Reabrir zerou as escolhas. Após a desistência simulada no seletor, uma nova confirmação por teclado salvou a tarefa com título editado, prazo e data, sem o responsável desmarcado. O teste intercepta a chamada ao Tauri e inspeciona os bytes em memória. O WebKit local foi a revisão 2405, indicada por EXECUTAVEL.

## Regressão após a integração

A revisão identificou que a prévia antiga podia ser confirmada nos 300 ms entre pedir uma nova análise e atualizar a tela. Ao clicar em **Refazer análise** ou **Tentar de novo**, o [Assistente](../../ui/src/lib/assistente.svelte.ts) invalida a revisão local e descarta leituras anteriores ainda em trânsito. A [gravação nativa](../../crates/prosa/src/assistant/task_export.rs) exige o número da revisão exibida. Ela verifica a fase, a revisão e se a análise continua válida antes de abrir o seletor e novamente antes de escrever. A sessão fica livre enquanto a pessoa escolhe o destino. Uma mudança de revisão, inclusive por edição de outro conteúdo da sessão, exige uma nova conferência.

- O fluxo de tarefas montou a tela de revisão no Chromium e no WebKit nos três idiomas. O teste disparou **Refazer análise** e a confirmação antiga no mesmo evento, atrasou a resposta da leitura anterior e verificou que nenhuma gravação foi solicitada. Com o novo resumo, foi preciso revisar e confirmar novamente. O salvamento recebeu o título novo e a revisão 10, em vez da revisão 7. O [fluxo de vozes](../../ui/scripts/vozes.mjs) também passou no Chromium após a integração das leituras de conteúdo.
- Dois testes Rust do módulo de gravação passaram em execução isolada com `rustc --test`, estrutura mínima de sessão, seletor simulado e arquivo temporário real. Foram recusadas revisões ausentes ou antigas, análise em andamento, resumo desatualizado e sessão fechada. Uma reanálise que começou e terminou durante a escolha do destino preservou os bytes do arquivo existente. O cancelamento também preservou o arquivo e uma confirmação atualizada gravou o conteúdo esperado. Essa execução isolada não exerceu o registro do comando no Tauri.

## Como repetir

Na raiz do projeto, com as dependências já disponíveis, execute os testes focados.

```sh
CARGO_BUILD_JOBS=2 cargo test --offline -p prosa --features cli --bin prosa assistant::notes::tests
CARGO_BUILD_JOBS=2 cargo test --offline -p prosa --features cli --bin prosa assistant::task_export::tests
cd ui
./node_modules/.bin/vitest run src/lib/assistant-task.test.ts src/lib/assistant.test.ts src/lib/texto.test.ts
node scripts/vozes.mjs
for LINGUA in pt en es; do
  LINGUA="$LINGUA" node scripts/tarefas.mjs
  LINGUA="$LINGUA" MOTOR=webkit node scripts/tarefas.mjs
done
```

Quando o motor estiver em outro local, defina EXECUTAVEL para o binário correspondente na chamada do teste.

## Limites

A ocorrência literal não comprova o sentido do acordo. Uma fala pode negar uma atribuição ou outra parte da reunião pode mudar o prazo. A conferência humana continua necessária. O teste usa respostas sintéticas e não estima a precisão de provedores reais. O fluxo não operou o seletor nativo nem importou arquivos em aplicativos externos. A compatibilidade depende do suporte a VTODO no aplicativo de destino.
