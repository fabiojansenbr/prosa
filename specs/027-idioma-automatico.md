---
status: done
depends: [026]
---

# 027 — Idioma automático nas legendas instantâneas

## Contexto

No teste do Fábio no Omarchy (29/12/2026), com "Idioma falado" em Automático as legendas instantâneas só reconheceram português: a [026](026-legendas-instantaneas.md) escolhia o primeiro dos idiomas do ditado, sem ouvir o áudio. Esta spec faz o Automático ouvir: cada pista detecta o idioma nos primeiros segundos de fala com o `tinylid` (no [estudo](../estudos/tinyasr/LEIAME.md), 99% de acerto com 5 s) e só então abre a sessão do tinyasr. Substitui a premissa P2 da 026.

Definições fixas:

- Terceiro arquivo em `instant::FILES`, como os outros dois: id `tinyasr-tinylid`, file `tinyasr-tinylid.bin.gz`, size `3877996`, licence `Apache-2.0`, sha256 `40237963d6012b31ac8a62a3efe887f0a1a1a07ed6dd99bf0b3e48b739029876`, URL da mesma revisão terminando em `models/tinylid.bin.gz`. `SIZE` passa a `38016698`.
- API: `tinyasr::lid::Model::from_bytes(&[u8])` (bytes descomprimidos), `set_vad(&[u8])` com o mesmo Silero já baixado, `speech_ranges(&[f32]) -> Option<Vec<(usize, usize)>>` (faixas de fala em amostras) e `detect(&[f32], &[&str]) -> Option<(String, f32)>` (idioma mais provável entre os candidatos e a probabilidade).
- Candidatos: `["pt", "en", "es", "it"]`, sempre os quatro.
- Regra de decisão, por pista: com o áudio guardado desde o começo da escuta (no máximo 30 s, os mais recentes), tentar a cada 16000 amostras novas; decidir quando a fala somar 2 s ou mais e a probabilidade for 0,90 ou mais, ou quando a fala somar 5 s ou mais com qualquer probabilidade. Ao decidir, abrir a sessão nesse idioma e entregar a ela todo o áudio guardado de uma vez. Depois disso a pista não detecta de novo até a próxima escuta ou retomada.
- Textos (pt fonte, `en` e `es` traduzidos); a frase de ajuda da caixa passa a ser: `O texto aparece enquanto a pessoa fala, com um modelo de 38 MB no processador. Em Automático, o idioma é reconhecido nos primeiros segundos de fala. A releitura continua com o Whisper.` As três mensagens de erro da 026 não mudam.

## Critérios de aceite

- **AC-027-01:** Dado o catálogo, então `FILES` tem os três arquivos com os valores acima, `SIZE == 38016698`, e com só os dois primeiros no disco `status` devolve `installed: false` e `partial: 34138702`; `download` baixa o que falta e o progresso soma os três; a interface mostra `Baixar · <bytes(size)>` e a frase de ajuda nova.
- **AC-027-02:** Dado uma pista em Automático com um detector falso injetado, quando o áudio chega em blocos, então: nada é entregue à sessão nem publicado antes da decisão; o detector é consultado no máximo uma vez a cada 16000 amostras novas; com 2 s de fala e probabilidade 0,90 decide, com 2 s e 0,89 não decide, com 5 s e 0,10 decide; ao decidir, a sessão é aberta no idioma devolvido e recebe todas as amostras guardadas em uma entrega; o áudio guardado nunca passa de 480000 amostras; `close` antes da decisão decide com o que houver se o detector devolver um idioma, e não publica nada se devolver `None`. Com idioma explícito não há espera nem consulta ao detector, e o arquivo do `tinylid` não é aberto.
- **AC-027-03:** Dado `speech.instant == true` e os três arquivos instalados: idioma vazio inicia em Automático, sem olhar os idiomas do ditado, e `content.recognition` é `"tinyasr · auto"`; `pt-BR` inicia em `pt` com `"tinyasr · pt"`; `fr` falha com a mensagem de idiomas da 026; faltando qualquer um dos três arquivos, falha com a mensagem de baixar o modelo.
- **AC-027-04:** Dado o modelo real em `$PROSA_TINYASR_DIR`, quando `crates/prosa-local/tests/audio/fala4.wav` passa em blocos de 800 amostras por uma pista em Automático e a pista é fechada, então o idioma decidido é `pt` e o texto definitivo contém, sem pontuação e em minúsculas, `tráfego é pesado no centro da cidade`; e, se `$PROSA_TINYASR_EN_WAV` aponta um WAV de 16 kHz mono em inglês, o idioma decidido para ele é `en`.
- **AC-027-05:** Dado `docs/MODO-ASSISTENTE.md`, então a seção das legendas instantâneas diz que em Automático cada pista reconhece o idioma nos primeiros segundos de fala, entre os quatro, uma vez por escuta, e que pausar e retomar reconhece de novo; e diz 38 MB.

## Edge cases

- Estado vazio: silêncio não decide nem publica; o áudio guardado rola nos últimos 30 s.
- Limites/overflow: se a decisão vier depois de mais de 30 s de áudio, a sessão recebe só os 30 s guardados.
- Erro/indisponibilidade: `tinylid` que não abre segue a regra da 026 (conferir os arquivos e a mensagem de não abrir).
- Pistas independentes: sistema em inglês e microfone em português abrem sessões em idiomas diferentes.

## Fora de escopo

- Trocar de idioma no meio de uma escuta sem pausar; mostrar na interface o idioma detectado.
- Tradução, indicador e telas do Assistente; Whisper, ditado e releitura.

## Tasks

- [x] **TASK-027-01** Testes em `instant.rs`: catálogo e estado (AC-027-01), regra de decisão com detector falso (AC-027-02), início (AC-027-03, ajustando os testes da 026 que fixavam a premissa P2 e os 34 MB; registre cada ajuste em Execução).
- [x] **TASK-027-02** Implementar: terceiro arquivo, abrir o `tinylid` só em Automático, a espera com detecção por pista em `instant.rs`, `ready`/`instant_language` sem os idiomas do ditado, `recognition` `"tinyasr · auto"`, e os chamadores em `transcribe.rs` e `mod.rs`.
- [x] **TASK-027-03** Teste `#[ignore]` `instant::tests::detecta_o_idioma` (AC-027-04); `baixa_o_modelo` passa a conferir os três arquivos.
- [x] **TASK-027-04** Interface e textos: frase de ajuda em `AssistantSpeech.svelte`, catálogos `en`/`es` do Rust e da interface, `mock.ts`, `AssistantSpeech.test.ts`, `ui/scripts/fluxos.mjs` e `docs/CONTRATOS.md` onde citarem 34 MB ou `34138702`; seção em `docs/MODO-ASSISTENTE.md` (AC-027-05).

## Validação

Seam: testes de unidade em `crates/prosa/src/assistant/instant.rs` e `ui/src/components/AssistantSpeech.test.ts`. Recursos: rede e `$PROSA_TINYASR_DIR` só nos testes `#[ignore]`. Da raiz, nesta ordem:

```
export PATH=$HOME/.cargo/bin:$PATH
npm --prefix ui run check          # exit 0, "COMPLETED ... 0 ERRORS 0 WARNINGS"
npm --prefix ui test               # exit 0, linha "Test Files" sem "failed"
npm --prefix ui run build          # exit 0, "✓ built in"
node ui/scripts/fluxos.mjs         # exit 0, nenhuma linha "FALHA"
cargo fmt --all --check            # exit 0, sem saída
cargo clippy --locked -p prosa --all-targets -- -D warnings   # exit 0, "Finished"
cargo test --locked -p prosa -p prosa-i18n   # exit 0, toda linha "test result: ok."
export PROSA_TINYASR_DIR=$(mktemp -d)
cargo test --locked -p prosa instant::tests::baixa_o_modelo -- --ignored   # "test result: ok. 1 passed"
export PROSA_TINYASR_EN_WAV=/private/tmp/claude-501/-Users-ec2-user--t3-scratch-2026-12-24-goal-quero-que-voce-veja-9a7ebb35-prosa/3992d8a8-ac7a-4946-83ff-b74e4672ab2e/scratchpad/audios/en/1003119935936341070.wav
cargo test --locked -p prosa instant::tests::detecta_o_idioma -- --ignored --nocapture   # "test result: ok. 1 passed"
cargo test --locked -p prosa instant::tests::ouve_uma_fala -- --ignored   # "test result: ok. 1 passed"
scripts/licencas --conferir        # exit 0
git diff --stat beta-026 -- crates/prosa-local/src crates/prosa-core/src crates/prosa/src/pipeline.rs Cargo.toml Cargo.lock   # sem saída
```

`beta-026` é a tag local do commit de partida (44e5d9f).

**Orçamento:** 2 rodadas do gate caro. Estourou → `ESCALAR`, não insista.

## Execução

| AC | Veredito | Prova |
|---|---|---|
| AC-027-01 | pass | crates/prosa/src/assistant/instant.rs:583, :762, :991; ui/src/components/AssistantSpeech.test.ts:36,48 |
| AC-027-02 | pass | crates/prosa/src/assistant/instant.rs:770, :801, :820, :841, :862, :909, :1064 |
| AC-027-03 | pass | crates/prosa/src/assistant/transcribe.rs:832-837; crates/prosa/src/assistant/instant.rs:723 |
| AC-027-04 | pass | crates/prosa/src/assistant/instant.rs:1032 (fala4.wav → pt aos 3,0 s; inglês → en aos 6,0 s) |
| AC-027-05 | pass | docs/MODO-ASSISTENTE.md:19-20 |

| Data | Evento/decisão |
|---|---|
| 2026-12-29 | Despacho: base beta-026 |
| 2026-12-29 | TASK-027-01: testes escritos antes do código; `cargo test --locked -p prosa instant::tests --no-run` falhou na compilação (15 erros: faltavam `AUTO`, `Detector`, `Stream`, `Open` e os parâmetros de `Track`), exit 101. Depois da TASK-027-02: `cargo test --locked -p prosa instant` → `test result: ok. 16 passed; 0 failed; 3 ignored`, exit 0 |
| 2026-12-29 | Ajuste em teste da 026: `o_catalogo_aponta_para_a_revisao_fixa_e_soma_34_mb` virou `..._soma_38_mb`: `SIZE` 34138702 → 38016698 e entraram as conferências do `tinylid` e de `description(AUTO)`; nenhuma conferência saiu |
| 2026-12-29 | Ajuste em teste da 026 (premissa P2): `o_idioma_vem_do_falado_ou_do_primeiro_do_ditado_que_o_modelo_cobre` virou `o_idioma_vem_do_falado_e_vazio_e_automatico`: saíram os casos que escolhiam ou recusavam pelo ditado (`("", [fr, pt-BR])` → `pt`; `("", [fr, de])` e `("", [])` → erro), entrou `language("")` → `auto`; os casos de idioma explícito e de região ficaram |
| 2026-12-29 | Ajuste em teste da 026 (premissa P2): `iniciar_exige_os_dois_arquivos_e_um_idioma_coberto` virou `iniciar_exige_os_tres_arquivos_e_um_idioma_coberto`: `ready(dir, "", [fr, pt-BR])` → `pt` e `ready(dir, "", [fr])` → erro deram lugar a `ready(dir, "")` → `auto`; entrou a falta de cada um dos três arquivos |
| 2026-12-29 | Ajuste em teste da 026: `o_estado_soma_os_dois_arquivos_e_o_que_ja_chegou` virou `o_estado_soma_os_tres_arquivos_e_o_que_ja_chegou`: `size` 38016698; com os dois primeiros o estado esperado passou de `(true, 0)` para `(false, 34138702)` |
| 2026-12-29 | Ajuste em teste da 026: `modelo_que_nao_abre_passa_pela_conferencia_e_some` chama `open(dir, lang)` nos dois modos; com idioma explícito o `tinylid` danificado fica, em Automático some |
| 2026-12-29 | Ajuste em teste da 026: `transcribe::tests::instant_captions_are_checked_only_when_asked` perdeu o argumento do ditado e ganhou os casos com os três arquivos; o auxiliar `list` de `instant::tests` saiu por falta de uso |
| 2026-12-29 | Ajuste em teste da 026: `ouve_uma_fala` abre uma cópia do modelo com o `tinylid` danificado (`open(tmp, "pt")`) e exige que ele continue lá; o resto do corpo não mudou |
| 2026-12-29 | Decisão: Automático é o idioma `instant::AUTO` (`"auto"`), devolvido por `language("")`; `instant_language` segue `Option<&'static str>` e `mod.rs` só perdeu `dictation` (o `take` de `cfg.stt.languages` da 026 saiu; `Speech::apply` já limpa a lista) |
| 2026-12-29 | Decisão: `open(dir, lang)` devolve `instant::Models` (reconhecedor e, só em Automático, o `tinylid` com o Silero); se não abrir, confere só os arquivos que usou (dois com idioma explícito, três em Automático) |
| 2026-12-29 | Decisão: `Track<'m, S, D>` é genérica sobre a sessão (`Stream`) e o detector (`Detector`), com o tinyasr e o `tinylid` como padrão; os testes injetam os dois por `Track::with`. As traits são `pub` porque o Clippy recusa limite privado em tipo público |
| 2026-12-29 | Decisão: a cada 16000 amostras novas a pista mede a fala (`speech_ranges`) e só chama `detect` com 2 s ou mais; ao fechar antes da decisão chama `detect` direto no que guardou |
| 2026-12-29 | Decisão: em Automático `Track::new` recusa (mensagem de não abrir) um pacote que não cubra os quatro candidatos, porque depois da decisão `Reader::read` não tem como devolver erro; sessão que ainda assim não abrir deixa a pista sem texto |
| 2026-12-29 | Decisão: o relógio da sessão conta desde a criação da pista, como na 026; a fita (`Tape`) só ouve o que a sessão recebe, então os horários valem para o áudio entregue de uma vez |
| 2026-12-29 | Além do pedido na TASK-027-03: `baixa_o_modelo` apaga o `tinylid` e baixa de novo ("baixa o que falta" do AC-027-01); `detecta_o_idioma` termina com o edge do `tinylid` que não abre (cópia com ele danificado → mensagem de não abrir, `[true, true, false]`) |
| 2026-12-29 | TASK-027-04: teste primeiro: `npm --prefix ui test` com a frase nova só no teste → `Test Files  1 failed \| 10 passed (11)`; depois da frase em `AssistantSpeech.svelte` e nos catálogos → `Test Files  11 passed (11)`, `Tests  73 passed \| 1 skipped (74)` |
| 2026-12-29 | Catálogos `en`/`es` do Rust sem edição: as três mensagens da 026 não mudaram e não há texto novo em `t!` |
| 2026-12-29 | Não nomeados e não tocados: os comentários "dois arquivos" em `crates/prosa/src/commands.rs:654`, `ui/src/lib/api.ts:214` e `ui/src/lib/motor.svelte.ts:75` ficaram desatualizados; `instant_download` já percorre `FILES` e cobre os três |
| 2026-12-29 | Gate, rodada 1 de 2, na ordem da spec, todos exit 0: `npm --prefix ui run check` → `COMPLETED 328 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS`; `npm --prefix ui test` → `Test Files  11 passed (11)`, `Tests  73 passed \| 1 skipped (74)`; `npm --prefix ui run build` → `✓ built in 524ms`; `node ui/scripts/fluxos.mjs` → 0 linhas `FALHA`; `cargo fmt --all --check` sem saída; `cargo clippy --locked -p prosa --all-targets -- -D warnings` → `Finished`; `cargo test --locked -p prosa -p prosa-i18n` → 4 linhas `test result: ok.` (220 passed, 6 ignored; 2; 1; 0) |
| 2026-12-29 | Gate, continuação, `PROSA_TINYASR_DIR=$(mktemp -d)`: `baixa_o_modelo` → `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 225 filtered out; finished in 4.35s`, exit 0; `detecta_o_idioma` → bloco abaixo, exit 0; `ouve_uma_fala` → `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 225 filtered out; finished in 2.05s`, exit 0; `scripts/licencas --conferir` exit 0 sem saída; `git diff --stat beta-026 -- crates/prosa-local/src crates/prosa-core/src crates/prosa/src/pipeline.rs Cargo.toml Cargo.lock` sem saída |
| 2026-12-29 | Verify rodada 1: APROVADO |

```
$ cargo test --locked -p prosa instant::tests::detecta_o_idioma -- --ignored --nocapture
running 1 test
fala4.wav: ["pt"] aos 3.0 s
  linha há 3050 ms: O tráfego é pesado no centro da cidade.
inglês: ["en"] aos 6.0 s
  linha há 4920 ms: However, due to the slow communication channels.
  linha há 4810 ms: Styles in the West could lag behind by twenty-five to 30 years.
test assistant::instant::tests::detecta_o_idioma ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 225 filtered out; finished in 7.52s
exit 0
```
