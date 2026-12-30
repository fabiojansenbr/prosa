# 018 — Agrupamento de vozes e correção na revisão

[Critérios de aceite](../../specs/018-vozes.md) · [Classificador](../../crates/prosa/src/assistant/speaker.rs) · [Ensaio reproduzível](../../crates/prosa/src/assistant/speaker/tests.rs)

Em 28/12/2026, no macOS 26.5.2 arm64 com Rust 1.95.0, comparei a base `4b1c99e` e a alteração local no mesmo ensaio isolado com `rustc -O`. O agrupamento usa autocorrelação local. Não há modelo de reconhecimento, captura, microfone, provedor externo ou perfil pessoal no ensaio. A medição conta rótulos por trecho, sem medir velocidade, palavras reconhecidas ou tempo por locutor.

## AC-018-01 e AC-018-02 · O que mudou

O algoritmo examina até 24 quadros de 40 ms. Descarta quadros pouco periódicos ou sem energia suficiente na frequência fundamental. Exige pelo menos cinco quadros compatíveis com a altura mediana e maioria entre os quadros ativos. Calcula o timbre pela mediana das autocorrelações de cada atraso. Se a média de dois grupos conhecidos explicar o timbre muito melhor que uma voz isolada, deixa o trecho sem rótulo. A abstenção preserva o texto e não treina nem cria grupos. As características ficam na sessão. A revisão recebe os números de voz.

Os sinais sintéticos duram um segundo a 16 kHz e têm fundamental, dois harmônicos e variações de fase e amplitude. Cada ensaio parte dos mesmos quatro grupos formados com 101, 147, 211 e 306 Hz. Para cada fonte, testei a frequência original e variações de ±4%. A interferência tem a mesma amplitude nominal e percorre cada uma das três outras fontes. Na mistura parcial, ela ocupa os 40% centrais do sinal. Na mistura completa, uma atribuição individual conta como erro. Os 36 casos são combinações ordenadas, com repetições simétricas quando as duas frequências são originais.

| Cenário | Base | Alteração |
| --- | --- | --- |
| Fonte isolada, 12 casos | 12 acertos | 12 acertos |
| Sobreposição parcial, 36 casos | 16 acertos e 20 abstenções | 36 acertos |
| Mistura completa, 36 casos | 19 atribuições a grupos existentes, 7 grupos espúrios e 10 abstenções | 1 atribuição a grupo existente e 35 abstenções |
| Mistura completa sem nenhum grupo prévio, 36 casos | 29 atribuições e 7 abstenções | 18 atribuições e 18 abstenções |

Não houve troca de grupo nem criação indevida nos casos isolados e parciais. Os testes também verificam silêncio, ruído determinístico, fala curta, limite de oito grupos e manutenção dos grupos após mistura ambígua ou alternância equilibrada.

Em outro ensaio, cada par começa sem grupos e tem duas fontes sintéticas distintas com o mesmo timbre. As frequências iniciais foram 90, 120, 155 e 195 Hz. **Nas diferenças de 5% e 12%, as duas versões fundiram as fontes nos oito pares.** Com diferença de 25%, a base fundiu dois pares e se absteve em dois. A alteração separou dois pares e se absteve em dois. Com diferença de 50%, ambas separaram os quatro pares. Alturas próximas continuam sendo um limite e exigem revisão manual. Uma única fala que muda de altura também pode acabar em grupos diferentes.

Nos quatro [WAVs públicos CC0](../../crates/prosa-local/tests/audio/LEIAME.md), normalizei o RMS para 0,08 e repeti a sequência com ganho de 0,7. Ambas as versões mantiveram a sequência Voz 1, Sistema, Voz 2, Sistema nas duas rodadas. **Só 2 de 4 gravações receberam rótulo.** Nas seis somas par a par, alinhadas no início e truncadas à menor duração, as atribuições individuais passaram de 3 para 0. Os arquivos contêm pausas e não têm anotação de identidade nem de sobreposição por instante. Esses resultados medem estabilidade e abstenções. Não estimam a precisão em reuniões reais.

## AC-018-03 e AC-018-04 · Revisão

O [controle de voz](../../ui/src/components/AssistantVoice.svelte) distingue a escolha individual, incluindo deixar o trecho sem rótulo, do nome que vale para a sessão inteira. O nome exige salvar explicitamente. Salvar o campo vazio restaura o número da voz sem desfazer a atribuição. Os números continuam visíveis no seletor mesmo com nomes iguais.

- O [teste do backend](../../crates/prosa/src/assistant/labels.rs) passou com `rustc` e Serde em uma sessão reduzida de teste. Verifica revisão e opção ativa, índices, microfone, pausas, teto de oito vozes, nomes de até 60 caracteres, remoção e ida e volta JSON dos campos existentes. Não houve alteração de esquema. Esse teste isolado não abre a biblioteca SQLite.
- O [teste da interface](../../ui/scripts/vozes.mjs) montou a revisão Svelte no Chromium sem interface gráfica, com o comando Tauri simulado. Conferiu teclado, filtro, ordem cronológica, índice original, rejeição de uma mudança, nome compartilhado, remoção, opção desligada, tradução e exportações Markdown e SRT. Uma troca recusada volta ao valor salvo. Sair do campo de nome não renomeia o grupo.
- Os 12 testes de `assistant.test.ts` e `texto.test.ts` passaram, incluindo a cobertura das chaves em português, inglês e espanhol. A execução no Chromium usou português.

## Correções após a revisão de 4.5

1. **Alternância equilibrada.** Antes, o salto de dois quadros escolhia sete quadros de 125 Hz e seis de 250 Hz em dois blocos de 13 quadros de 40 ms. Isso criava a Voz 1. Alternar a frequência a cada quadro também falhava. Agora o [classificador](../../crates/prosa/src/assistant/speaker.rs) amostra pares equidistantes dos extremos, com no máximo 24 quadros. O teste `balanced_turns_do_not_gain_a_majority_from_sampling` verificou as duas ordens e as duas cadências. Nenhum dos quatro casos criou grupo. Passaram os sete testes isolados de áudio, mantendo as medidas acima.
2. **Exportação após corrigir.** Com comando concluído e leitura de conteúdo retida, o [teste em Chromium](../../ui/scripts/vozes.mjs) encontrou Exportar habilitado. O [Assistente](../../ui/src/lib/assistente.svelte.ts) agora solicita o conteúdo imediatamente após trocar ou remover o rótulo e salvar ou limpar o nome. Durante o comando e a releitura, ficam bloqueados a exportação e os demais controles de voz. Uma resposta antiga não pode substituir a nova. Uma falha de leitura mantém o bloqueio até a consulta periódica recuperar o conteúdo. O ensaio reteve as respostas separadamente, entregou a mais antiga por último e conferiu o rótulo no Markdown recebido pelo comando simulado de gravação. Também provocou uma falha de leitura depois de limpar o nome e confirmou a recuperação.
3. **SRT simultâneo.** Com duas falas iniciadas em 1.000 ms e a próxima em 4.500 ms, a primeira acabava em 1.001 ms. Agora o [exportador](../../ui/src/lib/assistant-export.ts) reúne as duas e respectivas traduções na mesma legenda de 3.500 ms. O [teste](../../ui/src/lib/assistant.test.ts) confere numeração, rótulo, traduções, pausa ignorada e limite de oito segundos. A última legenda usa a duração da sessão. Se o fim informado não passar do início da última legenda, ela recebe dois segundos de exibição.
4. **SRT logo após salvar o texto.** O [teste em Chromium](../../ui/scripts/vozes.mjs) desligou o agrupamento de vozes e a consulta periódica, corrigiu a fala “Início” e reteve a resposta da releitura. Antes da correção, Exportar continuava disponível. Na primeira tentativa de ajuste, o botão Salvar ainda permitia um segundo clique. Agora [a revisão](../../ui/src/components/AssistantReview.svelte) bloqueia novas correções e a exportação até o [Assistente](../../ui/src/lib/assistente.svelte.ts) receber o conteúdo atualizado. Após liberar a resposta, o primeiro arquivo `Vozes.srt` enviado ao comando simulado continha “Abertura corrigida”, sem o texto anterior nem a tradução antiga “Start”.

O ensaio no Chromium passou duas vezes após a correção. A verificação `npm run check` da interface terminou sem erros nem avisos. A compilação geral e a integração com Tauri ficam na validação conjunta.

## Reprodução

A partir da raiz, com as dependências do projeto já disponíveis, execute o ensaio em um diretório temporário. A base deve falhar nas asserções de sobreposição dos dois testes de comparação.

```sh
d=$(mktemp -d)
export CARGO_MANIFEST_DIR="$PWD/crates/prosa"
src="$CARGO_MANIFEST_DIR/src/assistant/speaker.rs"
git show 4b1c99e:crates/prosa/src/assistant/speaker.rs > "$d/base.rs"
printf '#[path="%s"] mod evaluation;\n' "$CARGO_MANIFEST_DIR/src/assistant/speaker/tests.rs" >> "$d/base.rs"
printf '#[path="%s"] mod speaker;\n' "$d/base.rs" > "$d/lib.rs"
rustc --edition 2021 -O --test "$d/lib.rs" -o "$d/base"
"$d/base" --nocapture synthetic_confusions public_clips neighbouring_pitches
printf '#[path="%s"] mod speaker;\n' "$src" > "$d/lib.rs"
rustc --edition 2021 -O --test "$d/lib.rs" -o "$d/atual"
"$d/atual" --nocapture
cd ui
node scripts/vozes.mjs
npm run check
node_modules/.bin/vitest run src/lib/assistant.test.ts src/lib/texto.test.ts
```

## Checklist da entrega

- [x] Definir um resultado observável para cada requisito, com exemplo de sucesso, erro e limite.
- [x] Demonstrar que os testes detectam o defeito que pretendem evitar. Corrigir as falhas e executar novamente.
- [x] Verificar migração e recuperação em dados temporários quando houver mudanças de armazenamento. Sem migração nesta entrega.
- [x] Executar a suíte de regressão, as verificações estáticas e a compilação. Identificar casos ignorados.
- [x] Testar os fluxos afetados com áudio, interface e hardware aplicáveis. Registrar as condições e os limites. Ensaio local de arquivos e sinais, sem hardware.
- [x] Solicitar verificação independente, resolver os achados e vincular as evidências ao checklist.
- [x] Atualizar documentação, traduções e restrições conhecidas antes de fechar a entrega.

[Resultados da integração e verificações pendentes](fases-3-a-5.md)
