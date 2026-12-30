---
status: done
depends: [028]
---

# 029 — Leitura ao vivo com palco fixo

## Contexto

No uso real da 028 (vídeo do Fábio, 29/12/2026), a leitura ao vivo cansou a vista em dois minutos. Três causas, vistas quadro a quadro: a linha "Traduzindo…" da página aparece e some e empurra tudo uns 27px; o indicador alterna duas vezes por segundo entre a tradução provisória da frase em andamento e a última confirmada (`publish` limpa o rascunho a cada prévia); e a lista da janela, ancorada embaixo, se rearruma a cada palavra. Entre três propostas novas, ele escolheu a **1 · Palco fixo**: a frase atual fica parada em um espaço de altura fixa e troca no lugar, uma vez por fala; o que está sendo dito corre em uma linha fixa; o histórico só anda quando uma fala termina.

Definições fixas:

**Regra da leitura** (a mesma no Rust e na interface). Sobre as falas em ordem de horário:

- *Atrasadas*: com idioma de destino, a sequência final de falas sem tradução **nesse idioma** (`translation.lang == target`), parando na primeira `pause` ou na primeira fala traduzida, limitada às **3 mais novas**. Sem idioma de destino, nenhuma.
- *Atual*: a fala imediatamente antes das atrasadas, se existir e não for `pause`. Senão, não há atual.
- *Histórico*: tudo o que vem antes da atual. Sem atual, tudo o que não é atrasada.
- *Ouvindo*: os textos das atrasadas, da mais antiga para a mais nova, e depois a frase em andamento (`partial`), unidos por um espaço, sem partes vazias.

Com mais de 3 falas sem tradução no fim, a atual é uma fala ainda sem tradução e aparece no original.

**Tradução provisória deixa de existir.** A frase em andamento não é mais enviada à IA: saem de `crates/prosa/src/assistant/translate.rs` os campos `Worker.pending`, `Worker.draft` e `Worker.last`, e as funções `accept_draft`, `last_translation` e `earlier_translation`. A prévia só grava `view.partial` (e deixa de precisar de `&Arc<App>`). O aquecimento do Ollama no início da escuta (`warm`) e `fast_captions` continuam.

**Estado (`Status` em `crates/prosa/src/assistant/mod.rs`)**: saem `earlier` e `earlier_translation`; entra `waiting: String`. Nas mesmas condições de hoje (fase `Listening`, e nunca no indicador em modo discreto; fora delas `""` e `None`), pela regra acima com `target = view.target`:

- `caption`: o texto original da atual, ou `""`.
- `translation`: a tradução da atual, só se `lang == target`; senão `None`.
- `waiting`: os textos das atrasadas unidos por um espaço, só os últimos 400 caracteres.

**`rolo(s)` em `ui/src/lib/legenda.ts`** passa a receber `{ caption, partial, waiting, target, translation, translation_error }` e a devolver `{ main, under, translated, failed, long }`:

| Caso | `translated` | `failed` | `main` | `under` |
|---|---|---|---|---|
| `translation_error` não vazio | `false` | `true` | `caption` | `t('Tradução indisponível')` |
| senão, `target` não vazio e `translation` presente | `true` | `false` | `translation.text` | `waiting` e `partial` unidos por espaço, sem partes vazias |
| senão | `false` | `false` | `caption` | idem |

`long` é `main.length > 160`. O indicador não mostra mais `Traduzindo…`.

**`palco(lines, partial, target, primary)` em `ui/src/lib/legenda.ts`** (nova, pura): `lines` é a saída de `withTranslations`, em qualquer ordem; `primary` é `'translation' | 'original'`. Ordena por `at` (estável) e devolve `{ history, now, heard, pending }` pela regra acima, com idioma de destino valendo só quando `target` não é vazio **e** `primary === 'translation'`. `now` é a atual ou `undefined`; `heard` é o "Ouvindo"; `pending` é `true` quando há atrasadas.

**Indicador (`ui/src/Escuta.svelte`)**, área `.legenda` (continua com 118px; `ASSISTANT_SIZE` não muda), duas faixas fixas, sempre no DOM durante a escuta sem modo discreto:

- `.agora`: `main`, alinhado ao topo, altura fixa `78px`, 20px/26px, no máximo 3 linhas (o que passar é cortado no fim com reticências). Com `long`, classe `longa`: 16px/19.5px, no máximo 4 linhas. Mantém `aria-live="polite"`. Com `translated`: `#ffdf94`, peso 600, `lang={s.target}`; sem: `#f8f9f6`, peso 400. `main` e `under` vazios → `t('Aguardando fala…')` em `#c7c7d1`; `main` vazio com `under` não vazio → faixa vazia.
- `.original`: `under`, uma linha, altura fixa `17px`, 13px/17px, `#a9a9b8`; quando não cabe, mostra o fim. Com `failed`, classe `falha` (`#ffb2a7`). Vazia quando `under` é vazio, mas presente.
- A faixa `.antes` deixa de existir.
- Quando `main` muda, o texto novo entra com esmaecer de 180ms (opacidade); com `prefers-reduced-motion: reduce`, sem animação. Nada muda de posição.

**Janela (`ui/src/components/AssistantTranscript.svelte`)**. Props: `lines`, `partial`, `target`, `consult?`, e a nova `listening: boolean`. De cima para baixo, dentro do cartão:

- Cabeçalho como hoje (título, `Ao vivo ↓`, chave Tradução / Original).
- **Histórico** (`.lista`, `height: max(8rem, calc(100dvh - 37rem))`, `overflow: auto`): as falas de `history`, com a mesma linha de hoje (horário, origem, principal, secundário, `espera`), a mais nova embaixo e encostada no palco mesmo com poucas falas. A linha da frase em andamento (`andamento`) deixa de existir. `Consultar` deixa de ocupar uma linha em cada fala: o botão fica no canto superior direito da fala, posicionado por cima, invisível até o ponteiro passar pela fala ou o foco do teclado chegar a ele. Sem `lines` e sem `partial`: `t('Ainda não há falas confirmadas.')`.
- **Palco** (`.palco`, altura total fixa, separado do histórico por `border-top: 2px solid var(--tinta)`):
  - Linha de rótulo: `t('Agora')`; ao lado, `t('Traduzindo…')` (classe `status`), sempre no DOM, com `visibility: hidden` quando `pending` é `false`; à direita, `t('Consultar')` quando `consult` existe e há `now`, chamando `consult(now.text)`.
  - `.frase`: altura fixa `5.625rem`, `font: 400 1.375rem/1.875rem var(--escrita)`, no máximo 3 linhas. Mostra a tradução de `now` (com `lang` dela) quando `primary === 'translation'` e `now.translation` existe; senão o original, com a classe `espera` se `target` não é vazio e `primary === 'translation'`. Texto que passa de 3 linhas leva a classe `longa` (`1.125rem/1.40625rem`, no máximo 4 linhas; o que ainda passar é cortado no fim com reticências). Sem `now`, vazia. Quando `now` muda, o texto novo entra com esmaecer de 180ms; com `prefers-reduced-motion: reduce`, sem animação.
  - `.ouvindo`: rótulo `t('Ouvindo')` (com `visibility: hidden` quando `listening` é `false`) e `.cauda` com `heard`, altura fixa `2.25rem` (duas linhas de `.8125rem/1.125rem`, `var(--tinta-3)`); quando não cabe, mostra o fim. Sempre no DOM.
- Acompanhamento: enquanto a pessoa está no fim (até 24px), cada fala que entra no histórico leva `scrollTop` ao fim **de imediato** (sem `scroll-behavior: smooth`) e o conteúdo desliza por `transform` em 350ms; com `prefers-reduced-motion: reduce`, sem animação. Rolar para cima para o acompanhamento e mostra `Ao vivo ↓`, como hoje.

**Página (`ui/src/pages/Assistente.svelte`)**: a linha `{#if s.translating}<small>Traduzindo…</small>{/if}` só aparece na fase `review`; passa `listening={s.phase === 'listening'}` ao componente.

Texto novo da interface: `Agora`, com `en` (`Now`) e `es` (`Ahora`).

## Critérios de aceite

- **AC-029-01:** Dado uma sessão em `Listening` com `target == "pt-BR"` e as falas `a`, `b`, `c` (`system`), então: com traduções `pt-BR` em 0 e 1, `caption == "b"`, `translation.text` é a da fala 1 e `waiting == "c"`; sem nenhuma tradução, `caption == ""`, `translation == None`, `waiting == "a b c"`; com cinco falas `a`…`e` e nenhuma tradução, `caption == "b"`, `translation == None`, `waiting == "c d e"`; com tradução em 0 e 1 no idioma `es`, o resultado é o de nenhuma tradução; com `a` traduzida, `pause`, `c` sem tradução, `caption == ""` e `waiting == "c"`; com a última fala `pause`, os três vazios; com `target == ""`, `caption == "c"`, `translation == None` mesmo havendo tradução salva, `waiting == ""`. `waiting` nunca passa de 400 caracteres e guarda o fim. No indicador em modo discreto e fora de `Listening`, os três vazios. Com Ollama local, idioma de destino e fase `Listening`, registrar uma prévia grava `view.partial` e deixa `view.translating == false` e `status(true).translation == None`.
- **AC-029-02:** Dado `rolo` e `palco`, então cada linha da tabela de `rolo` vale com os valores exatos (incluindo erro com um `translation_error` diferente do aviso, `target` vazio com `translation` presente → `translated == false`, `long` em 160 → `false` e em 161 → `true`); e `palco` devolve `history`, `now`, `heard` e `pending` pela regra para: falas fora de ordem; 1, 3 e 4 atrasadas (com 4, `now` é a mais antiga delas e `heard` tem as outras 3); tradução em idioma diferente do `target` contando como atrasada; `pause` no fim (sem `now`, a pausa no histórico); `primary === 'original'` e `target` vazio (nenhuma atrasada, `now` é a última fala, `heard == partial`); lista vazia.
- **AC-029-03:** Dado o indicador, então no render com estado falso: com tradução, `.agora` tem o texto da tradução e `lang` igual ao `target`, `.original` tem `waiting` e `partial`; sem idioma, `.agora` tem `caption` e `.original` tem `partial`; `.original` existe mesmo vazia; `.antes` não existe; erro mostra `Tradução indisponível` em `.original.falha` e nunca o diagnóstico; `main` com 161 caracteres leva `longa`; tudo vazio mostra `Aguardando fala…`; modo discreto não mostra nenhuma faixa. E no Chromium, montando só o indicador com uma sessão falsa, a posição e o tamanho (`getBoundingClientRect`) de `.agora` e de `.original` são idênticos ao longo desta sequência: frase em andamento crescendo palavra a palavra (8 passos), fala confirmada entrando em `waiting`, tradução chegando (troca de `main`), frase com 161 caracteres ou mais, `under` vazio; `.agora` mede 78px e `.original` 17px de altura.
- **AC-029-04:** Dado `AssistantTranscript` no Chromium (só ele montado), então a posição e o tamanho de `.palco`, `.frase` e `.cauda` e a altura de `.lista` são idênticos ao longo desta sequência: `partial` crescendo palavra a palavra (8 passos), fala confirmada sem tradução, tradução chegando (a atual muda e a anterior entra no histórico), frase que passa de 3 linhas, `partial` vazio; durante toda a sequência `Ao vivo` nunca aparece e, um quadro depois de cada passo, a distância de `.lista` ao fim é 0; a frase que passa de 3 linhas leva `longa` e a curta não; depois de rolar para longe do fim aparece `Ao vivo`, uma fala nova não rola a lista, e o clique volta ao fim e some com o botão; o clique em `Consultar` do palco chama `consult` com o original da atual e o de uma fala do histórico com o original dela; a chave troca o texto do palco e continua gravando `assistant.primary`. E no render de servidor: `.frase` mostra a tradução da atual com o `lang` dela, ou o original com `espera`; `.status` existe sempre e só não tem `visibility: hidden` com atrasadas; o rótulo de `.ouvindo` fica oculto com `listening == false`; não existe `.andamento`.
- **AC-029-05:** Dado `Assistente.svelte` com a sessão falsa, então na escuta com `translating == true` o corpo não contém `<small>Traduzindo…</small>` fora do componente e na revisão contém; o componente recebe `listening` verdadeiro só na fase `listening`. `docs/MODO-ASSISTENTE.md` descreve o palco fixo no indicador e na janela, e os três guias (`docs/INSTALACAO.md`, `docs/INSTALL.md`, `docs/INSTALACION.md`) trocam a frase da linha grande pela do palco e não citam mais tradução provisória; provado pelos `grep` da Validação.

## Edge cases

- Estado vazio: sem fala, o indicador mostra `Aguardando fala…`; a janela mostra `Ainda não há falas confirmadas.` no histórico e o palco vazio.
- Limites/overflow: frase mais longa que o espaço diminui a letra uma vez (`longa`) e depois é cortada no fim; o texto inteiro aparece no histórico quando a fala seguinte assume o palco. "Ouvindo" mostra sempre o fim.
- Erro/indisponibilidade: com `translation_error` o backend limpa `target`; o indicador mostra a última fala confirmada no original e o aviso na faixa de baixo; a janela segue no original.
- Tradução que não acompanha: com mais de 3 falas atrasadas, o palco mostra o original da fala mais antiga ainda sem tradução, esmaecido (`espera`), em vez de parar na última traduzida.
- Troca de idioma no meio da escuta: as falas no idioma antigo contam como atrasadas; no histórico continuam com a tradução que têm.

## Fora de escopo

- Velocidade da tradução, modelos de tradução e resposta em fluxo (decisão do Fábio em 29/12/2026).
- Propostas 2 e 3; ordem dos blocos da página; o aviso `Atualizando resumo…`; a tela de revisão e `AssistantReview`.
- `instant.rs`, `panels.rs`, o Whisper e o ditado.

## Tasks

- [x] **TASK-029-01** Testes do estado em `crates/prosa/src/assistant/mod.rs` e `translate.rs` (AC-029-01). Os testes `status_carries_the_line_spoken_before_the_caption`, `status_carries_the_translation_before_the_current_one` e `stale_previews_are_never_saved` descrevem o que sai e são **substituídos** pelos novos; o trecho final de `stale_previews_are_never_saved` (com Anthropic, `fast_captions()` é `false`) continua coberto. Em `translation_needs_consent_and_rejects_stale_results`, as duas asserções com `last_translation()` passam a ler o mesmo fato em `s.content.translations` (depois do `accept`, a fala 0 tem `"Olá"`; depois de `set_translation("fr")` e do resultado atrasado recusado, a fala 0 continua `"Olá"` em `pt-BR`); nenhuma outra asserção existente muda.
- [x] **TASK-029-02** Implementar a regra no Rust, tirar a tradução provisória e os campos que saem, incluir `waiting`; ajustar `publish` em `transcribe.rs` e os tipos em `ui/src/lib/assistente.svelte.ts`.
- [x] **TASK-029-03** `ui/src/lib/legenda.test.ts` reescrito para a tabela nova de `rolo` e para `palco`; depois `rolo` e `palco` em `ui/src/lib/legenda.ts` (AC-029-02).
- [x] **TASK-029-04** `ui/src/Escuta.test.ts` reescrito para as duas faixas; depois `ui/src/Escuta.svelte` (AC-029-03, parte de servidor).
- [x] **TASK-029-05** `ui/src/components/AssistantTranscript.test.ts` ajustado (saem os casos de `andamento` e de `Consultar` por linha; entram os do palco e o de `Traduzindo…` da página); depois `AssistantTranscript.svelte` e `ui/src/pages/Assistente.svelte` (AC-029-04 parte de servidor, AC-029-05).
- [x] **TASK-029-06** `ui/scripts/leitura.mjs`: as provas de Chromium dos AC-029-03 e AC-029-04. O indicador entra em uma segunda página e um segundo pacote, só com `Escuta.svelte`, trocando `./lib/assistente.svelte` por uma sessão falsa no próprio plugin do script (os dois componentes nunca no mesmo pacote: o estilo global de `body` do indicador vaza). As provas da 028 que continuam valendo (chave, rolagem, `Ao vivo`) ficam. Com um diretório como argumento, grava também `palco.png` e `indicador.png`. Termina imprimindo `leitura: ok`.
- [x] **TASK-029-07** `Agora` em `ui/src/textos/en.json` e `es.json`. `docs/MODO-ASSISTENTE.md`: reescrever "Leitura ao vivo" para o palco fixo (indicador com a frase atual em espaço fixo e a linha do que está sendo dito; janela com histórico, palco **Agora** e **Ouvindo**; a tradução troca uma vez por fala; com a tradução atrasada o palco mostra o original). Nos três guias: trocar a frase "No indicador, a linha grande mostra…" (e as equivalentes `On the indicator, the large line…` e `En el indicador, la línea grande…`) por uma que diga que a frase atual fica em um espaço fixo e troca uma vez por fala, e que a linha de baixo mostra o que está sendo dito; e remover "O Ollama local pode antecipar traduções provisórias. Só as confirmadas são salvas." e as equivalentes (`Local Ollama can preview translations. Only confirmed translations are saved.`, `Ollama local puede anticipar traducciones provisionales. Solo se guardan las confirmadas.`).

## Validação

Seam: testes de unidade em `crates/prosa/src/assistant/mod.rs` e `translate.rs`; `ui/src/lib/legenda.test.ts`; testes de componente por render de servidor em `ui/src/Escuta.test.ts` e `ui/src/components/AssistantTranscript.test.ts` (o vitest do projeto não tem DOM); tudo o que pede medida ou evento é provado no Chromium por `ui/scripts/leitura.mjs`. Sem rede e sem recursos mutáveis. Da raiz, nesta ordem:

```
export PATH=$HOME/.cargo/bin:$PATH
npm --prefix ui run check          # exit 0, "COMPLETED ... 0 ERRORS 0 WARNINGS"
npm --prefix ui test               # exit 0, linha "Test Files" sem "failed"
npm --prefix ui run build          # exit 0, "✓ built in"
node ui/scripts/fluxos.mjs         # exit 0, nenhuma linha "FALHA"
node ui/scripts/leitura.mjs        # exit 0, última linha "leitura: ok"
cargo fmt --all --check            # exit 0, sem saída
cargo clippy --locked -p prosa --all-targets -- -D warnings   # exit 0, "Finished"
cargo test --locked -p prosa -p prosa-i18n   # exit 0, toda linha "test result: ok."
git diff --stat beta-028 -- crates/prosa-local/src crates/prosa-core/src crates/prosa/src/pipeline.rs crates/prosa/src/panels.rs crates/prosa/src/assistant/instant.rs Cargo.toml Cargo.lock ui/package.json ui/package-lock.json   # sem saída
grep -rnE "accept_draft|last_translation|earlier_translation|earlier:" crates/prosa/src ui/src   # exit 1, sem saída
grep -cE "linha grande|traduções provisórias" docs/INSTALACAO.md     # exit 1, "0"
grep -cE "large line|preview translations" docs/INSTALL.md           # exit 1, "0"
grep -cE "línea grande|traducciones provisionales" docs/INSTALACION.md   # exit 1, "0"
grep -c "espaço fixo" docs/INSTALACAO.md docs/MODO-ASSISTENTE.md     # exit 0, as duas contagens ≥ 1
grep -c "fixed space" docs/INSTALL.md                                # exit 0, ≥ 1
grep -c "espacio fijo" docs/INSTALACION.md                           # exit 0, ≥ 1
```

`beta-028` é a tag local do commit de partida (o da spec 028). As frases novas dos guias usam as expressões "espaço fixo", "fixed space" e "espacio fijo".

**Orçamento:** 2 rodadas do gate caro. Estourou → `ESCALAR`, não insista.

## Execução

| AC | Veredito | Prova |
|---|---|---|
| AC-029-01 | pass | crates/prosa/src/assistant/mod.rs:886, :940; crates/prosa/src/assistant/translate.rs:172, :197 |
| AC-029-02 | pass | ui/src/lib/legenda.test.ts:11 (rolo), :67 (palco) |
| AC-029-03 | pass | ui/src/Escuta.test.ts:41; ui/scripts/leitura.mjs:108 |
| AC-029-04 | pass | ui/src/components/AssistantTranscript.test.ts:98-260; ui/scripts/leitura.mjs:208, :272, :299, :325 |
| AC-029-05 | pass | ui/src/components/AssistantTranscript.test.ts:321; grep dos três guias e de docs/MODO-ASSISTENTE.md |

| Data | Evento/decisão |
|---|---|
| 2026-12-29 | Despacho: base beta-028 |
| 2026-12-29 | TASK-029-01 feita. Prova: `assistant::tests::status_splits_the_current_line_from_the_ones_waiting_for_translation` e `assistant::tests::waiting_keeps_only_the_last_400_characters` (`mod.rs:886`, `:940`); `assistant::translate::tests::previews_are_shown_but_never_translated` e `…::status_carries_the_translation_of_the_current_line_in_the_target_language` (`translate.rs:172`, `:197`). Vistos falhando antes do código: primeiro na compilação (`no field waiting on type assistant::Status`; `preview_caption` ainda pedia `&Arc<App>`), depois, com o campo criado e a legenda antiga, por asserção (`left: ("c", false, "") right: ("", false, "a b c")`; `left: 0 right: 400`; `left: ("c", None, "") right: ("b", Some("B"), "c")`). Os três testes antigos foram substituídos; em `translation_needs_consent_and_rejects_stale_results` só mudaram as duas asserções de `last_translation()`, que agora leem `s.content.translations[&0]` (`"Olá"`; depois do resultado atrasado, `"Olá"` em `pt-BR`). |
| 2026-12-29 | TASK-029-02 feita. Prova: os quatro testes acima passam (`cargo test --locked -p prosa assistant::` → `test result: ok. 100 passed`); `grep -rnE "accept_draft|last_translation|earlier_translation|earlier:" crates/prosa/src ui/src` sem saída, exit 1. Saíram `Worker.pending`, `draft` e `last` e as três funções; `Status` perdeu `earlier` e `earlier_translation` e ganhou `waiting`; `publish` chama `preview_caption(text)`; tipos em `ui/src/lib/assistente.svelte.ts`. |
| 2026-12-29 | Decisão (TASK-029-02): `clear_draft` e `preview_caption` continuam em `translate.rs`, agora só mexendo em `view.partial` (a spec lista o que sai e elas não estão na lista). `preview_caption` perdeu também o parâmetro `at`, que só servia ao rascunho. O aquecimento segue no laço de `enqueue`, com o mesmo texto `Hello` e a mesma condição (`fast_captions`, fase `Listening`, `warm`). |
| 2026-12-29 | TASK-029-03 feita. Prova: `ui/src/lib/legenda.test.ts` (8 testes de `rolo` em `:11`, 11 de `palco` em `:67`), vistos falhando antes do código (`Tests 18 failed | 1 passed`). `legenda.ts` passou a exportar o tipo `Primary`, usado pelo componente. |
| 2026-12-29 | TASK-029-04 feita. Prova: `ui/src/Escuta.test.ts` (12 testes; `:42` tradução e `lang` do destino com a tradução do estado falso em `es`, `:67` `.original` vazia e sem `.antes`, `:74` erro sem o diagnóstico, `:88` 161 e 160 caracteres, `:95` `Aguardando fala…`, `:110` modo discreto). Antes do componente, 4 falhavam (`.original` vazia, `longa`, `Aguardando fala…` com a faixa de baixo, faixa de cima vazia). |
| 2026-12-29 | Decisão (TASK-029-04): `.original` ocupa a largura toda da área e tem duas caixas por dentro. Com a técnica da 028 (`align-self: flex-start`), a largura da faixa acompanhava o texto e a medida do AC-029-03 mudava a cada palavra. Do jeito novo, o texto curto fica à esquerda e o longo mostra o fim. |
| 2026-12-29 | TASK-029-05 feita. Prova: `ui/src/components/AssistantTranscript.test.ts` (31 testes; palco em `:135`–`:179`, sem `andamento` em `:108`, página em `:316` e `:321`). Antes do componente, 19 falhavam. Um teste novo meu tinha a expectativa errada (a fala `Hi` tem tradução, o palco mostra `Olá`) e foi corrigido antes de qualquer rodada do gate. Os casos de `Consultar` no histórico continuam (o botão segue em cada fala, agora por cima) e ganharam o do palco. |
| 2026-12-29 | Decisão (TASK-029-05): o histórico tem uma caixa a mais, `.trilho`, com `overflow: hidden`. Sem ela, o `transform` do deslize aumenta a área de rolagem enquanto dura, a distância ao fim deixa de ser 0 e `Ao vivo` aparece para quem estava acompanhando (visto ao tirar o corte: `início: "Ao vivo" não aparece para quem acompanha`). |
| 2026-12-29 | Decisão (TASK-029-05): a classe `longa` da `.frase` vem de medida no navegador (`scrollHeight > clientHeight` do texto cortado em 3 linhas), refeita a cada frase e a cada largura; não existe no render de servidor. O deslize só acontece quando o número de falas do histórico cresce; falas que chegam todas juntas depois da montagem deslizam uma vez, juntas. |
| 2026-12-29 | TASK-029-06 feita. Prova: `node ui/scripts/leitura.mjs` → `leitura: ok`, exit 0. Indicador em `:108` (segunda página, 680×164, segundo pacote só com `Escuta.svelte` e a sessão falsa trocada no plugin do script), palco fixo em `:208`, acompanhamento em `:272`, `Consultar` em `:299`, chave em `:325`. Além do que os ACs pedem, o script confere o esmaecer de 180ms, o deslize de 350ms, a ausência dos dois com movimento reduzido, o fim à vista em `.original` e em `.cauda`, o `Consultar` do histórico invisível até o ponteiro ou o foco do teclado, e a fala mais nova encostada no palco com poucas falas. |
| 2026-12-29 | Quebras de propósito, fora do repositório (`/tmp/prosa-029/mutar.py`, cada uma desfeita em seguida). Interface: 35, todas pegas ao fim, 20 por `leitura.mjs` e 15 pelo vitest (entre elas: `.original` da largura do texto, `.agora` e `.frase` só com altura máxima, `.cauda` sem altura, histórico sem encostar no palco, sem `longa`, `Consultar` com o texto em destaque, acompanhar rolada, rolagem suave, não gravar a escolha, deslizar com movimento reduzido, `Traduzindo…` da página em toda fase, `listening` sempre verdadeiro, 4 atrasadas, tradução em outro idioma aceita, pausa como atual, `long` em 160). Rust: 7, todas pegas por `cargo test --locked -p prosa assistant::` (4 atrasadas, qualquer idioma, não parar na pausa, pausa como atual, guardar o começo de `waiting`, sem limite de 400, esperar sem idioma). |
| 2026-12-29 | Decisão (TASK-029-06): duas quebras sobreviveram na primeira passada porque `.ouvindo` e `.cauda` fixavam a mesma altura. Ficou só a de `.cauda`, que é a da spec; a quebra passou a ser pega (`fala confirmada sem tradução: o palco ou a lista mudaram de lugar ou de tamanho`). |
| 2026-12-29 | TASK-029-07 feita. Prova: `lib/texto.test.ts` (`en` e `es`: nada falta, nada sobra) falhava com `expected [ 'Agora' ] to deeply equal []` e passa com `Now` e `Ahora`; os `grep` da Validação abaixo. `docs/MODO-ASSISTENTE.md`: seção "Leitura ao vivo" reescrita. Nos três guias, a frase do indicador foi trocada e as duas frases da tradução provisória saíram. |
| 2026-12-29 | Desvio: `ui/scripts/fluxos.mjs`, `ui/src/lib/mock.ts` e `docs/CONTRATOS.md` não citam o indicador, a transcrição nem os campos de `assistant_status`. Ficaram intocados. |
| 2026-12-29 | Validação, rodada 1, da raiz e na ordem: check `COMPLETED 333 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS`, exit 0 · test `Test Files 14 passed (14)`, `Tests 130 passed \| 1 skipped (131)`, exit 0 · build `✓ built in 613ms`, exit 0 · fluxos 112 linhas `ok`, nenhuma `FALHA`, exit 0 · leitura última linha `leitura: ok`, exit 0 · fmt sem saída, exit 0 · clippy `Finished`, exit 0 · cargo test quatro linhas `test result: ok.` (224, 2, 1 e 0 testes), exit 0 · git diff sem saída, exit 0 · grep dos nomes que saem sem saída, exit 1 · `INSTALACAO.md` `0`, exit 1 · `INSTALL.md` `0`, exit 1 · `INSTALACION.md` `0`, exit 1 · "espaço fixo" `docs/INSTALACAO.md:1` e `docs/MODO-ASSISTENTE.md:2`, exit 0 · "fixed space" `1`, exit 0 · "espacio fijo" `1`, exit 0. Orçamento do gate caro usado: 1 de 2. |
| 2026-12-29 | `node ui/scripts/leitura.mjs /tmp/prosa-029` → `leitura: ok`, exit 0; gravou `palco.png`, `indicador.png`, `janela-ao-vivo.png`, `janela-rolada.png` e `janela-original.png` nessa pasta. |
| 2026-12-29 | Verify rodada 1: APROVADO |
