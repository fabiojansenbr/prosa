---
status: done
depends: [027]
---

# 028 — Leitura ao vivo com a tradução em primeiro plano

## Contexto

No teste do Fábio no Omarchy (29/12/2026), o indicador "Ouvindo" mostrava só a última frase cortada e a transcrição da janela era lida de baixo para cima, com original e tradução no mesmo peso, numa caixa pequena. Entre três propostas, ele escolheu a **A · Tradução em primeiro plano**: a tradução vira o texto principal e o original acompanha, pequeno; a ordem passa a ser cronológica, com a frase em andamento no fim.

Definições fixas:

**Estado (`Status` em `crates/prosa/src/assistant/mod.rs`)** ganha dois campos, preenchidos em `Session::status` nas mesmas condições em que `caption` e `translation` são preenchidos hoje (fase `Listening`, e nunca no indicador em modo discreto); fora delas ficam `""` e `None`:

- `earlier: String`: o texto da linha que não é `pause` imediatamente anterior à linha que alimenta `caption`. Vazio se a última linha é `pause` ou se não há linha anterior que não seja `pause`.
- `earlier_translation: Option<Translation>`: a tradução confirmada que vem antes da que `translation` devolve. Com rascunho (`translator.draft`), é a tradução confirmada mais recente (a de `translator.last`). Sem rascunho, é a tradução confirmada de maior índice de linha menor que `translator.last`. `None` se não existir.

**Função pura `rolo` em `ui/src/lib/legenda.ts`** (nova), que recebe `{ caption, partial, target, translation, translating, translation_error, earlier, earlier_translation }` e devolve `{ before: string; main: string; under: string; translated: boolean; failed: boolean }`:

| Caso | `translated` | `before` | `main` | `under` |
|---|---|---|---|---|
| `target` não vazio, `translation` presente e `translation_error` vazio | `true` | `earlier_translation?.text ?? ''` | `translation.text` | `partial`, ou `caption` se `partial` é vazio |
| qualquer outro, com `partial` não vazio | `false` | `caption` | `partial` | ver abaixo |
| qualquer outro, com `partial` vazio | `false` | `earlier` | `caption` | ver abaixo |

Nos dois casos sem tradução, `under` é `''`, salvo: `translation_error` não vazio → `under = t('Tradução indisponível')` e `failed = true`; senão, `target` não vazio e `translating` → `under = t('Traduzindo…')`. `failed` é `false` em todo o resto.

**Indicador (`ui/src/Escuta.svelte`)**, área de legenda com três faixas, de cima para baixo, usando `rolo`:

- `.antes`: `before`, uma linha com reticências, 15px/20px, opacidade `.45`.
- `.agora`: `main`, 20px/26px, no máximo duas linhas com tradução e três sem; quando não cabe, mostra o fim do texto (mesma técnica de `.fala` de hoje); mantém o `aria-live="polite"` que `.fala` tem hoje. `main` vazio → `t('Aguardando fala…')` na cor `#c7c7d1`.
- `.original`: `under`, uma linha, 13px/17px, `#a9a9b8`; quando não cabe, mostra o fim do texto. Com `failed`, cor `#ffb2a7`. Ausente do DOM quando `under` é vazio.
- Com `translated`: `.antes` e `.agora` em `#ffdf94`, peso 600 e `lang={s.target}`. Sem: `#f8f9f6`, peso 400.
- `.legenda` passa de `100px` para `118px` de altura, e `ASSISTANT_SIZE` em `crates/prosa/src/panels.rs` de `(680, 146)` para `(680, 164)`.
- Cápsula, modo discreto, falha e "Abrir assistente" não mudam.

**Transcrição ao vivo (`ui/src/components/AssistantTranscript.svelte`, novo)**, usada em `ui/src/pages/Assistente.svelte` no lugar do `<article>` "Transcrição" das fases de escuta e pausa (a revisão não muda). Props: `lines` (a saída de `withTranslations`, em qualquer ordem), `partial: string`, `target: string`, `consult?: (text: string) => void`.

- O componente desenha o cartão inteiro: `<article>` com `<h2>{t('Transcrição')}</h2>`, a chave e o botão na mesma linha do título, e estilo próprio (`background: var(--folha); border: 1px solid var(--pauta); border-radius: 14px; padding: 1rem`), porque o CSS de `article` em `Assistente.svelte` é local da página.
- Linhas em ordem crescente de `at` (empate mantém a ordem recebida); a mais nova embaixo. Com `partial` não vazio, a última linha é a frase em andamento: sem horário, texto na cor `var(--tinta-3)`, classe `andamento`.
- Cada linha é uma grade de duas colunas (`2.75rem 1fr`): à esquerda `clock(line.at)` e, embaixo dele, `origin(line)` quando `line.speaker` existe ou `line.kind !== 'system'`; à direita o texto principal (`font: 400 1.125rem/1.4 var(--escrita)`) e, embaixo, o secundário (`.8125rem`, `var(--tinta-3)`). Linhas separadas por `border-top: 1px solid var(--pauta)`.
- Chave **Tradução / Original** (dois botões com `aria-pressed`, textos `t('Tradução')` e `t('Original')`), só quando `target` não é vazio ou alguma linha tem tradução. Guarda a escolha em `localStorage['assistant.primary']` (`'translation'` ou `'original'`; padrão `'translation'`).
- Linha com tradução: em `translation`, o principal é a tradução (com `lang={line.translation.lang}`) e o secundário é o original; em `original`, o contrário. Linha sem tradução: o original é o principal e não há secundário; se `target` não é vazio, a chave está em `translation` e `line.kind !== 'pause'`, o original leva a classe `espera` (cor `var(--tinta-3)`).
- Botão `t('Consultar')` em cada linha que não é `pause`, só quando `consult` é passado; chama `consult(line.text)`.
- Acompanhamento: a lista rola por dentro (`overflow: auto; height: max(19rem, calc(100dvh - 26rem))`). Enquanto a pessoa está no fim (até 24px do fim), cada atualização de `lines` ou `partial` rola até o fim. Se ela rola para cima, o acompanhamento para e aparece o botão `t('Ao vivo')` seguido de `↓`; o clique rola até o fim e retoma. No fim, o botão some.
- Sem linhas e sem `partial`: `t('Ainda não há falas confirmadas.')`.

**`latestSystem(lines)` em `ui/src/lib/assistant.ts`** (nova): o `text` da linha `system` de maior `at`, ou `''`. `Assistente.svelte` passa a usá-la para `latest`, que hoje depende da ordem decrescente.

Textos novos da interface: `Original` e `Ao vivo`, com `en` (`Original`, `Live`) e `es` (`Original`, `En vivo`).

## Critérios de aceite

- **AC-028-01:** Dado uma sessão em `Listening` com as linhas `a` (`system`), pausa, `b` (`mic`), `c` (`system`), então `status(false)` e `status(true)` devolvem `caption == "c"` e `earlier == "b"`; com uma linha só, `earlier == ""`; com a última linha `pause`, `earlier == ""`. Com traduções confirmadas nas linhas 0 e 2 e `translator.last == 2`, sem rascunho, `earlier_translation` é a da linha 0; com rascunho, `translation` é o rascunho e `earlier_translation` é a da linha 2; com uma tradução confirmada só e sem rascunho, `None`. Com traduções confirmadas nas linhas 0, 2 e 4 e `translator.last == 4`, sem rascunho, `earlier_translation` é a da linha 2 (a mais próxima antes, não a primeira). No indicador em modo discreto e fora de `Listening`, `earlier == ""` e `earlier_translation == None`.
- **AC-028-02:** Dado `rolo`, então cada linha da tabela acima vale com os valores exatos, incluindo: tradução presente mas `translation_error` não vazio → `translated == false`, `failed == true`, `under == 'Tradução indisponível'`; `target` vazio com `translation` antiga presente → `translated == false`; tudo vazio → `main == ''`.
- **AC-028-03:** Dado o indicador com um estado de escuta falso, então com tradução ele mostra `.antes`, `.agora` e `.original` com os textos de `rolo`, `.antes` e `.agora` com `lang` igual ao `target`; sem tradução e sem `under`, `.original` não existe no DOM; com `main` vazio mostra `Aguardando fala…`; em modo discreto mostra `Modo discreto` e nenhuma das três faixas. `ASSISTANT_SIZE == (680, 164)` e `.legenda` tem `118px`.
- **AC-028-04:** Dado `AssistantTranscript` com linhas fora de ordem e `partial`, então o DOM lista as linhas em ordem crescente de `at` e a frase em andamento por último, com a classe `andamento` e sem horário; a chave só aparece com `target` ou alguma tradução, começa em `translation`, e alternar troca principal e secundário e grava `assistant.primary`, que é lido na montagem seguinte; linha sem tradução com `target` leva `espera` só em `translation` e nunca se for `pause`; `Consultar` só aparece com `consult` e fora de `pause`, e chama com o texto da linha; a origem aparece para `mic` e para linha com `speaker`, não para `system` sem `speaker`; vazio mostra `Ainda não há falas confirmadas.`; depois de um `scroll` longe do fim aparece `Ao vivo`, e o clique leva `scrollTop` ao fim e o botão some.
- **AC-028-05:** Dado `Assistente.svelte`, então a escuta e a pausa renderizam `AssistantTranscript` com `lines`, `s.partial`, `s.target` e `consult` só quando `(s.can_suggest || s.project) && s.phase === 'listening'`; `latest` vem de `latestSystem` e, para as linhas `[{at: 5, kind: 'system', text: 'x'}, {at: 9, kind: 'mic', text: 'y'}, {at: 7, kind: 'system', text: 'z'}]`, vale `'z'`; as notas continuam da mais nova para a mais antiga.
- **AC-028-06:** Dado `docs/MODO-ASSISTENTE.md`, então ele descreve a leitura ao vivo: no indicador, a frase anterior, a atual e o original em uma linha; na janela, ordem cronológica com a frase em andamento no fim, a chave Tradução / Original e o botão Ao vivo. `docs/CONTRATOS.md` cita `earlier` e `earlier_translation` se já descreve os campos de `assistant_status`.

## Edge cases

- Estado vazio: sem fala, o indicador mostra `Aguardando fala…` e a janela `Ainda não há falas confirmadas.`
- Limites/overflow: frase mais longa que as linhas de `.agora` mostra o fim; `before` longo é cortado com reticências; a lista da janela nunca cresce além da altura definida.
- Erro/indisponibilidade: com `translation_error`, o indicador volta ao original e avisa na faixa de baixo; a janela segue mostrando o original das linhas sem tradução.
- Troca de idioma no meio da escuta: linhas com tradução em outro idioma continuam com a tradução que têm; o `lang` de cada uma vem de `line.translation.lang`.

## Fora de escopo

- Traduzir a frase em andamento enquanto é falada, resposta em fluxo e a tradução provisória na última linha da janela (próxima spec).
- Propostas B e C; tamanhos P/M/G e histórico longo no indicador; a tela de revisão; `AssistantReview`.
- `transcribe.rs`, `instant.rs`, o Whisper e o ditado.

## Tasks

- [x] **TASK-028-01** Testes do estado em `crates/prosa/src/assistant/mod.rs` e `translate.rs` (AC-028-01).
- [x] **TASK-028-02** Implementar `earlier` e `earlier_translation` em `Status`, `Session::status` e `translate.rs`; `ASSISTANT_SIZE`; os tipos em `ui/src/lib/assistente.svelte.ts` e o estado falso em `ui/src/lib/mock.ts`.
- [x] **TASK-028-03** `ui/src/lib/legenda.ts` com `rolo` e `ui/src/lib/legenda.test.ts` (AC-028-02); `latestSystem` em `ui/src/lib/assistant.ts` com teste (AC-028-05).
- [x] **TASK-028-04** `ui/src/Escuta.svelte` com as três faixas e `ui/src/Escuta.test.ts` (AC-028-03).
- [x] **TASK-028-05** `ui/src/components/AssistantTranscript.svelte` e `AssistantTranscript.test.ts` (AC-028-04); usar em `ui/src/pages/Assistente.svelte` e remover de lá o CSS que ficar sem uso (AC-028-05).
- [x] **TASK-028-06** Textos `Original` e `Ao vivo` em `ui/src/textos/en.json` e `es.json`; `ui/scripts/fluxos.mjs` onde conferir a transcrição ou o indicador; `docs/MODO-ASSISTENTE.md` e `docs/CONTRATOS.md` (AC-028-06).
- [x] **TASK-028-07** `ui/scripts/leitura.mjs`, nos moldes de `ui/scripts/vozes.mjs` (Chromium pelo `playwright-core`, pacote em memória, sem Tauri): monta só `AssistantTranscript` com `src/estilo.css` (sem `Escuta.svelte` no mesmo pacote, porque o estilo global de `body` dele vaza) e prova os três trechos do AC-028-04 que pedem evento de DOM: o clique em `Original` troca principal e secundário e grava `localStorage['assistant.primary'] === 'original'`, e uma nova montagem começa em `original`; o clique em `Consultar` chama `consult` com o texto da linha; depois de rolar para longe do fim aparece `Ao vivo`, uma linha nova não rola a lista, e o clique leva ao fim (distância 0) e o botão some. Com um diretório como argumento, grava `janela-ao-vivo.png`, `janela-rolada.png` e `janela-original.png`. Termina imprimindo `leitura: ok`.
- [x] **TASK-028-08** `docs/INSTALACAO.md`, `docs/INSTALL.md` e `docs/INSTALACION.md` (os três guias ficam em sincronia, `CONTRIBUTING.md:22`): no parágrafo da tradução, trocar a frase "A segunda linha mostra o texto traduzido e o horário da fala de origem." pela descrição do indicador novo (a linha grande mostra a tradução mais recente, a de cima a anterior e a de baixo o original).
- [x] **TASK-028-09** Endurecer as provas apontadas na verificação (rodada 1): em `ui/src/lib/legenda.test.ts` e `ui/src/Escuta.test.ts`, o estado de erro usa um `translation_error` diferente do texto esperado (por exemplo `'HTTP 500: quota'`) e continua exigindo `Tradução indisponível`; em `ui/src/Escuta.test.ts`, a tradução do estado falso tem `lang` diferente do `target` e as faixas continuam exigindo o `lang` do `target`; em `translate.rs`, o caso das linhas 0, 2 e 4 do AC-028-01.

## Validação

Seam: testes de unidade em `crates/prosa/src/assistant/mod.rs` e `translate.rs`; testes de componente em `ui/src/Escuta.test.ts`, `ui/src/components/AssistantTranscript.test.ts` e `ui/src/lib/legenda.test.ts`. Os três trechos do AC-028-04 que pedem evento de DOM são provados no Chromium por `ui/scripts/leitura.mjs`. Sem rede e sem recursos mutáveis. Da raiz, nesta ordem:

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
git diff --stat beta-027 -- crates/prosa-local/src crates/prosa-core/src crates/prosa/src/pipeline.rs crates/prosa/src/assistant/instant.rs crates/prosa/src/assistant/transcribe.rs Cargo.toml Cargo.lock   # sem saída
```

`beta-027` é a tag local do commit de partida (o da spec 027).

**Orçamento:** 2 rodadas do gate caro. Estourou → `ESCALAR`, não insista. Depois da escalação de 29/12/2026, o planejador concedeu uma terceira rodada para as TASK-028-07 e 08.

## Execução

| AC | Veredito | Prova |
|---|---|---|
| AC-028-01 | pass | crates/prosa/src/assistant/mod.rs:871; crates/prosa/src/assistant/translate.rs:254, :309 |
| AC-028-02 | pass | ui/src/lib/legenda.test.ts:13-56 |
| AC-028-03 | pass | ui/src/Escuta.test.ts:41-97, :102; crates/prosa/src/panels.rs:1249 |
| AC-028-04 | pass | ui/src/components/AssistantTranscript.test.ts:73-167; ui/scripts/leitura.mjs:86-98, :105-108, :112-135 |
| AC-028-05 | pass | ui/src/pages/Assistente.svelte:208, :579; ui/src/lib/assistant.test.ts:111-112; ui/src/components/AssistantTranscript.test.ts:187-221 |
| AC-028-06 | pass | docs/MODO-ASSISTENTE.md:24-32 |

| Data | Evento/decisão |
|---|---|
| 2026-12-29 | Despacho: base beta-027 |
| 2026-12-29 | TASK-028-01 feita. Prova: `assistant::tests::status_carries_the_line_spoken_before_the_caption` (`mod.rs`) e `assistant::translate::tests::status_carries_the_translation_before_the_current_one` (`translate.rs`); vistos falhando antes do código (`left: "" right: "b"`, `left: None right: Some("Olá")`). |
| 2026-12-29 | TASK-028-02 feita. Prova: os dois testes acima e `panels::tests::the_assistant_panel_fits_the_pill_and_the_three_caption_rows`; `grep -n "ASSISTANT_SIZE: " crates/prosa/src/panels.rs` → `384:const ASSISTANT_SIZE: (i32, i32) = (680, 164);`. Tipos em `ui/src/lib/assistente.svelte.ts`. |
| 2026-12-29 | Desvio (TASK-028-02): `ui/src/lib/mock.ts` não tem estado do Assistente (só `take_assistant`; `Assistant.watch` não passa pelo mock fora do Tauri). Nada a alterar; o arquivo ficou intocado. |
| 2026-12-29 | Decisão (TASK-028-02): o teste de `ASSISTANT_SIZE` ficou em `panels.rs`, onde a constante é privada, e não nos dois arquivos citados no seam. O `146` literal do teste `dragging_follows_the_pointer…` não foi mexido. |
| 2026-12-29 | TASK-028-03 feita. Prova: `ui/src/lib/legenda.test.ts` (9 testes, AC-028-02) e `usa a última fala do sistema pelo horário, em qualquer ordem` em `ui/src/lib/assistant.test.ts` (AC-028-05). |
| 2026-12-29 | TASK-028-04 feita. Prova: `ui/src/Escuta.test.ts` (8 testes, render de servidor com a sessão falsa por `vi.mock`; os `118px` conferidos no fonte por `?raw`). |
| 2026-12-29 | Decisão (TASK-028-04): sem tradução mas com aviso na faixa de baixo (`Traduzindo…` ou `Tradução indisponível`), `.agora` fica em duas linhas (classe `duas`). Três linhas mais o aviso somam 123px e a área útil de `.legenda` tem 106px; a terceira linha sairia cortada ao meio. Sem `.original`, valem as três linhas. |
| 2026-12-29 | Decisão (TASK-028-04): `.antes` fica sempre no DOM, vazia quando `before` é vazio, para a faixa do meio não mudar de lugar. |
| 2026-12-29 | TASK-028-05: componente, uso na página e remoção de `.traducao` de `Assistente.svelte` feitos. Prova parcial em `ui/src/components/AssistantTranscript.test.ts` (15 testes, render de servidor): ordem, `andamento`, chave, `espera`, origem, `Consultar` presente ou ausente, vazio, `remembered`/`remember` com `assistant.primary`, `atEnd` (24px) e a página `Assistente.svelte` com a sessão falsa (AC-028-05). Dez mutações do código foram pegas por estes testes. |
| 2026-12-29 | ESCALAR (TASK-028-05, AC-028-04): `ui/` não tem ambiente de DOM no vitest (sem jsdom nem happy-dom; os testes de componente do projeto usam `svelte/server`). Três trechos do AC não têm teste permanente: o clique na chave trocar o destaque e gravar; o clique em `Consultar` chamar `consult(line.text)`; o `scroll` longe do fim mostrar `Ao vivo` e o clique levar `scrollTop` ao fim e sumir com o botão. Prová-los pede `package.json` e `package-lock.json` (fora dos arquivos da spec) ou outra forma de prova. A task ficou desmarcada. |
| 2026-12-29 | Conferência avulsa, fora do repositório (`/tmp/prosa-028/olhar.mjs`, Chromium do Playwright, componentes montados em memória): os três trechos acima se comportam como a spec pede; `.legenda` mede 118px, `.agora` 20px/26px com 52px (tradução) e 78px (sem), `.original` 13px/17px mostrando o fim. Saída: `conferência avulsa: ok`. Não é prova permanente. |
| 2026-12-29 | Decisão (TASK-028-05): o rótulo de origem fica em uma linha (`.65rem`, reticências, `title` com o nome inteiro) e avança sobre o espaço entre as colunas; em `2.75rem`, "Microfone" quebrava em duas linhas. |
| 2026-12-29 | Decisão (TASK-028-05): a primeira fala da lista não tem `border-top`; a mensagem de lista vazia fica dentro da lista, que mantém a altura. |
| 2026-12-29 | TASK-028-06 feita. Prova: `lib/texto.test.ts` (`en` e `es`: nada falta, nada sobra) com `Original` e `Ao vivo`; `grep -n "## Leitura ao vivo" docs/MODO-ASSISTENTE.md` → `24:## Leitura ao vivo`. |
| 2026-12-29 | Desvio (TASK-028-06): `ui/scripts/fluxos.mjs` não confere a transcrição nem o indicador do Assistente, e `docs/CONTRATOS.md` não descreve os campos de `assistant_status`. Os dois ficaram intocados. |
| 2026-12-29 | Validação, rodada 1: `npm --prefix ui run check` saiu com 1 (`0 ERRORS 2 WARNINGS`: `{@const}` obsoleto em modo runes, em `Escuta.svelte` e `AssistantTranscript.svelte`); os outros sete comandos saíram com 0. Corrigido com `{const … = $derived(…)}`. |
| 2026-12-29 | Validação, rodada 2, na ordem: check `COMPLETED 333 FILES 0 ERRORS 0 WARNINGS`, exit 0 · test `Test Files 14 passed (14)`, `Tests 106 passed \| 1 skipped (107)`, exit 0 · build `✓ built in 572ms`, exit 0 · fluxos 112 linhas `ok`, nenhuma `FALHA`, exit 0 · fmt sem saída, exit 0 · clippy `Finished`, exit 0 · cargo test quatro linhas `test result: ok.` (223, 2, 1 e 0 testes), exit 0 · git diff sem saída, exit 0. Orçamento do gate caro usado: 2 de 2. |
| 2026-12-29 | ESCALAR: ui/ não tem DOM no vitest; três trechos do AC-028-04 (clique na chave, clique em Consultar, rolagem e Ao vivo) sem prova permanente. Decisão do planejador: prova por navegador em ui/scripts/leitura.mjs, nos moldes de vozes.mjs (TASK-028-07), parágrafo de docs/INSTALACAO.md (TASK-028-08) e uma rodada extra do gate |
| 2026-12-29 | TASK-028-07 feita. Prova: `node ui/scripts/leitura.mjs` → `leitura: ok`, exit 0. Monta só `AssistantTranscript` com `src/estilo.css` no Chromium e confere: rolagem longe do fim mostra `Ao vivo ↓`, a fala nova não move `scrollTop`, o clique leva a distância ao fim a 0 e o botão some; `Consultar` chama `consult` com o original da fala, com a tradução em destaque; o clique em `Original` troca principal e secundário e grava `assistant.primary = original`, e a montagem seguinte começa em `original`. Seis quebras propositais do componente fizeram o script falhar (não gravar, não ler a escolha, consultar com o texto em destaque, rolar sem acompanhar, não ouvir o `scroll`, clique em `Ao vivo` sem efeito). |
| 2026-12-29 | Decisão (TASK-028-07): a página do script é um endereço de mentira (`http://prosa.test/`) respondido pelo próprio Playwright, sem servidor nem rede, porque `about:blank` não tem `localStorage`. |
| 2026-12-29 | TASK-028-05 marcada: os três trechos do AC-028-04 que pediam evento de DOM estão provados por `ui/scripts/leitura.mjs`; o resto, por `AssistantTranscript.test.ts`. O clique em `Ao vivo` passou a só retomar o acompanhamento; quem rola é o mesmo efeito das falas novas (a rolagem repetida no clique era redundante, vista nas quebras propositais). |
| 2026-12-29 | TASK-028-08 feita. Prova: `grep -n "linha grande" docs/INSTALACAO.md` → linha 269, "No indicador, a linha grande mostra a tradução mais recente, a de cima mostra a anterior e a de baixo mostra o original."; a frase antiga não aparece mais (`grep -c "A segunda linha mostra" docs/INSTALACAO.md` → 0). |
| 2026-12-29 | Validação, rodada 3, na ordem: check `COMPLETED 333 FILES 0 ERRORS 0 WARNINGS`, exit 0 · test `Test Files 14 passed (14)`, `Tests 106 passed \| 1 skipped (107)`, exit 0 · build `✓ built in 567ms`, exit 0 · fluxos 112 linhas `ok`, nenhuma `FALHA`, exit 0 · leitura última linha `leitura: ok`, exit 0 · fmt sem saída, exit 0 · clippy `Finished`, exit 0 · cargo test quatro linhas `test result: ok.` (223, 2, 1 e 0 testes), exit 0 · git diff sem saída, exit 0. Orçamento do gate caro usado: 3 de 3. |
| 2026-12-29 | `node ui/scripts/leitura.mjs /tmp/prosa-028/janela` → `leitura: ok`, exit 0; gravou `janela-ao-vivo.png`, `janela-rolada.png` e `janela-original.png` nessa pasta. |
| 2026-12-29 | Verificação, rodada 1: reprovada. TASK-028-08 reaberta para os três guias e TASK-028-09 criada pelo planejador. |
| 2026-12-29 | TASK-028-08 feita nos três guias. Prova: `grep -n "large line" docs/INSTALL.md` → linha 248 ("On the indicator, the large line shows the most recent translation, the line above shows the previous one and the line below shows the original."); `grep -n "línea grande" docs/INSTALACION.md` → linha 248 ("En el indicador, la línea grande muestra la traducción más reciente, la de arriba muestra la anterior y la de abajo muestra el original."); `docs/INSTALACAO.md:269` já tinha a frase. As frases antigas somem: `grep -c "second line includes" docs/INSTALL.md` → 0 e `grep -c "La segunda línea muestra" docs/INSTALACION.md` → 0. |
| 2026-12-29 | TASK-028-09, erro diferente do aviso: o estado de erro passou a `translation_error: 'HTTP 500: quota'` em `ui/src/lib/legenda.test.ts` e `ui/src/Escuta.test.ts`, que seguem exigindo `Tradução indisponível` (o do indicador também exige que `HTTP 500` não apareça). Mutação: `t('Tradução indisponível')` → `s.translation_error` em `ui/src/lib/legenda.ts:15`. Testes mortos: `com erro volta ao original e mostra o aviso fixo, nunca o diagnóstico do provedor` (`legenda.test.ts`) e `avisa na faixa de baixo quando a tradução falha` (`Escuta.test.ts`), `Tests 2 failed \| 15 passed (17)`. Mutação desfeita; `17 passed`. |
| 2026-12-29 | TASK-028-09, idioma da faixa: as traduções do estado falso de `ui/src/Escuta.test.ts` passaram a `lang: 'es'`, com `target: 'pt-BR'`; as faixas seguem exigindo `lang="pt-BR"` e o corpo não pode conter `lang="es"`. Mutação: `s.target` → `s.translation?.lang` em `ui/src/Escuta.svelte:56`. Teste morto: `com tradução mostra a anterior, a atual e o original, as duas primeiras no idioma de destino`, `Tests 1 failed \| 16 passed (17)`. Mutação desfeita; `17 passed`. |
| 2026-12-29 | TASK-028-09, linhas 0, 2 e 4: `status_carries_the_translation_before_the_current_one` (`translate.rs`) ganhou o caso com traduções em 0, 2 e 4 e `translator.last == 4`, sem rascunho, em que a anterior é a da linha 2. Mutação: `.next_back()` → `.next()` em `crates/prosa/src/assistant/translate.rs:116`. Teste morto: esse mesmo, `left: Some("Olá") right: Some("Tchau")`. Mutação desfeita; `test result: ok. 1 passed`. |
| 2026-12-29 | Validação, rodada 4 (extra, concedida depois da reprovação), na ordem: check `COMPLETED 333 FILES 0 ERRORS 0 WARNINGS`, exit 0 · test `Test Files 14 passed (14)`, `Tests 106 passed \| 1 skipped (107)`, exit 0 · build `✓ built in 532ms`, exit 0 · fluxos 112 linhas `ok`, nenhuma `FALHA`, exit 0 · leitura última linha `leitura: ok`, exit 0 · fmt sem saída, exit 0 · clippy `Finished`, exit 0 · cargo test quatro linhas `test result: ok.` (223, 2, 1 e 0 testes), exit 0 · git diff sem saída, exit 0. |
| 2026-12-29 | Verify rodada 1: APROVADO |
