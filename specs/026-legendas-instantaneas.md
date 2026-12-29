---
status: done
depends: []
---

# 026 — Legendas instantâneas no Assistente (tinyasr, experimental)

## Contexto

O [estudo do tinyasr](../estudos/tinyasr/LEIAME.md) mediu, no caminho ao vivo do Assistente, o primeiro texto em 0,9 s contra 1,9 s do Whisper e frases inteiras em vez de cortes de janela. Esta spec entrega uma opção marcável, desligada por padrão, que troca **só o texto ao vivo** do Assistente pelo tinyasr. O Whisper continua sendo o padrão, continua exigido para iniciar e continua fazendo a releitura. A versão do aplicativo passa a `0.4.1-beta`.

Premissas (decisões com padrão defensável, não confirmadas pelo Fábio):

| # | Premissa |
|---|---|
| P1 | A opção fica em Assistente › Opções avançadas, ao lado de "Whisper do Assistente", lembrada em `localStorage` como o modelo e o aparelho. |
| P2 | Idioma do tinyasr: o de "Idioma falado"; em Automático, o primeiro de "Idiomas que você fala" que o modelo cobre. O modelo cobre `pt`, `en`, `es` e `it`. |
| P3 | Um modelo local do Whisper instalado continua obrigatório para iniciar a escuta. |
| P4 | "Nomes e termos esperados" não vão para o tinyasr (no estudo não mudaram nenhuma frase). |
| P5 | Sessão do tinyasr: feixe 4, uma thread, `low_cpu: false`, relógio real em `Options::clock`. |
| P6 | Dependência git fixada no commit Apache-2.0; modelos do Hugging Face em revisão fixa, guardados comprimidos na pasta dos modelos e descomprimidos em memória ao abrir. |

Definições fixas:

- Dependência, em `crates/prosa/Cargo.toml`: `tinyasr = { git = "https://github.com/dkaraush/tinyasr", rev = "c2e03f26442ab2e4b9e14c3919a85eede2f86d84" }` e `flate2 = "1"`.
- Arquivos do modelo, como `prosa_local::model::Model` (campos `memory` e `card` em 0, `licence: "Apache-2.0"` e `"MIT"`), fora de `MODELS`:

| id | file | size | sha256 |
|---|---|---:|---|
| `tinyasr-en-es-it-pt` | `tinyasr-en-es-it-pt.tzf.gz` | 32201841 | `7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20` |
| `tinyasr-silero-vad` | `tinyasr-silero_vad.onnx.gz` | 1936861 | `4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13` |

  URL: `https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/` + `en-es-it-pt.tzf.gz` ou `silero_vad.onnx.gz`. Soma dos tamanhos: `34138702`.
- API do tinyasr usada: `Models::load(Files { asr, vad })` com os bytes descomprimidos; `Session::new(&models, lang, Options)`; `push(&[f32]) -> Vec<Event>`; `finish() -> Vec<Event>`. `Event::Commit(Vec<Word>)` é definitivo, `Event::Partial { open, tail }` substitui a prévia, `Replace` e `Eou` são ignorados. `Word { text, start, end, join }`: tempos em segundos desde o começo da sessão; `join` = sem espaço antes.
- Reuso obrigatório: `prosa_local::download` e `prosa_local::download::verify` para baixar e conferir; `commands::Download` e `local_download_cancel` para a trava e o cancelamento; `Session::preview_caption`, `clear_draft`, `question::detect`, `speaker::features` e `translate::enqueue` para publicar, pelo mesmo código que o Whisper usa hoje.
- Textos novos, em português (fonte) com `t!`/`t()` e tradução em `en` e `es`:
  - `Legendas instantâneas (experimental)`
  - `O texto aparece enquanto a pessoa fala, com um modelo de 34 MB no processador. A releitura continua com o Whisper.`
  - `Baixe o modelo das legendas instantâneas nas opções avançadas.`
  - `As legendas instantâneas funcionam em português, inglês, espanhol e italiano. Escolha um deles em Idioma falado.`
  - `Não foi possível abrir o modelo das legendas instantâneas. Baixe-o de novo nas opções avançadas.`

## Histórias de usuário

- **US1** — Como quem usa o Assistente, quero marcar "Legendas instantâneas" e ver o texto ao vivo vindo do tinyasr, para avaliar se ele é mais rápido e legível que o do Whisper.

## Critérios de aceite

- **AC-026-01:** [US1] Dado um módulo novo `crates/prosa/src/assistant/instant.rs` com a pista do tinyasr, quando ela recebe os eventos de uma sessão depois de 48000 amostras entregues (3000 ms), então: `Commit` com as palavras `("Olá", 1.0–1.4)` e `("mundo.", 1.5–2.5)` vira um texto definitivo `"Olá mundo."` com `ago_ms == 2000` e, com as vozes ligadas, 24000 amostras de áudio (de 1,0 s a 2,5 s); `Partial { open: [("Bom", 2.6–2.8)], tail: [("dia", 2.8–2.9, join: true)] }` vira um texto provisório `"Bomdia"` com `ago_ms == 400` e sem áudio; `Partial` vazio, `Replace` e `Eou` não produzem nada. Sem as vozes ligadas a pista não guarda áudio. O áudio guardado nunca passa de 60 s.
- **AC-026-02:** [US1] Dado o Assistente com `speech.instant == true`, quando blocos de áudio passam pela fila de `transcribe::work`, então cada pista (sistema e microfone) é lida por uma pista do tinyasr no lugar de `Window` + `recognize`, o filtro de eco e `Block::MicOff` continuam no mesmo ponto do laço, e o texto é publicado pelo mesmo código do caminho do Whisper (prévia em `view.partial`, linha em `content.lines` com `kind` `system` ou `mic`, voz, pergunta e tradução). `content.recognition` é `"tinyasr · <idioma>"` e `content.device` é `"cpu"`. A assinatura de `drain` e os testes que já existem em `transcribe.rs` não mudam; um teste novo com pista falsa prova que `MicOff` fecha só a pista do microfone e que o fim da fila fecha as duas.
- **AC-026-03:** [US1] Dado `speech.instant == true` ao iniciar ou retomar: sem os dois arquivos instalados, a ação falha com `Baixe o modelo das legendas instantâneas nas opções avançadas.` e a fase não muda; com idioma `fr`, falha com `As legendas instantâneas funcionam em português, inglês, espanhol e italiano. Escolha um deles em Idioma falado.`; com idioma vazio e idiomas do ditado `["fr", "pt-BR"]`, o idioma é `pt`; com idioma vazio e nenhum idioma coberto, falha com a segunda mensagem; `es-419` vira `es`. Com `instant` ausente ou `false` nada disso é conferido e `Speech` desserializa como hoje.
- **AC-026-04:** [US1] Dado o modelo ausente, quando o comando `instant_download` roda, então os dois arquivos são baixados e conferidos na pasta dos modelos, o evento `download` leva `id: "tinyasr"`, `total: 34138702` e `done` somando os dois arquivos, `local_download_cancel` interrompe, e `local_status` passa a devolver `instant: { installed: true, size: 34138702, partial: 0 }`. Se o modelo não abre ao iniciar a escuta, os dois arquivos passam por `verify` e a escuta termina com `Não foi possível abrir o modelo das legendas instantâneas. Baixe-o de novo nas opções avançadas.`
- **AC-026-05:** [US1] Dado Assistente › Opções avançadas, então existe a caixa `Legendas instantâneas (experimental)` com a frase de ajuda, desmarcada por padrão e lembrada em `localStorage` na chave `assistant.instant` (`'1'` ou ausente); marcada sem o modelo, aparece o botão `Baixar · <bytes(size)>` que chama `instant_download` com a barra de progresso e o Cancelar que já existem; marcada, a linha de resumo mostra `tinyasr · Processador`; `speech.instant` vai no `start`; na revisão, uma sessão com `recognition` começando por `tinyasr` mostra `Transcrição · tinyasr · Processador`.
- **AC-026-06:** Dado o repositório, então a versão é `0.4.1-beta` em `Cargo.toml`, `crates/prosa-local/Cargo.toml`, `ui/package.json`, `ui/package-lock.json` e `Cargo.lock`; `LICENCAS-DE-TERCEIROS.txt` lista `tinyasr 0.1.0 · Apache-2.0` e está em dia; e `docs/MODO-ASSISTENTE.md` ganha, logo depois de `## Antes da escuta`, a seção `## Legendas instantâneas (experimental)` dizendo onde ligar, os quatro idiomas, que o modelo de 34 MB vem de `huggingface.co/TelegramMessenger/TinyASR` (Apache-2.0; Silero VAD, MIT), que roda nesta máquina no processador e que a releitura continua com o Whisper.

## Edge cases

- Estado vazio: silêncio não gera prévia nem linha.
- Limites/overflow: frase mais longa que 60 s entrega à voz só o áudio que restou guardado; palavra com tempo antes do começo guardado usa o que existe.
- Erro/indisponibilidade: download cancelado deixa `.part` e a opção continua pedindo o download; arquivo com soma errada é apagado por `verify`.
- Pausa e retomada: cada retomada abre o modelo e duas sessões novas; a pausa fecha as abertas e publica o que faltava.

## Fora de escopo

- Ditado, releitura (`refine`) e qualquer outro uso do Whisper.
- Detecção automática de idioma com `tinylid`, dicionário no tinyasr e confiança por palavra.
- Apagar o modelo pela tela de Modelos, modo econômico e escolha de threads.
- READMEs, guias de instalação e nomes de pacote com a versão nova; `packaging/`.

## Tasks

- [x] **TASK-026-01** Dependências `tinyasr` e `flate2` em `crates/prosa`; versão `0.4.1-beta` nos cinco arquivos do AC-026-06 (inclui atualizar `Cargo.lock` e `ui/package-lock.json`).
- [x] **TASK-026-02** Testes de `instant.rs`: conversão de eventos (AC-026-01), escolha de idioma e erros (AC-026-03), catálogo dos dois arquivos (tamanho, soma de 64 dígitos, URL com a revisão).
- [x] **TASK-026-03** Implementar `instant.rs`: catálogo, `installed`, `partial`, `language`, abrir o modelo (gunzip em memória) e a pista.
- [x] **TASK-026-04** Teste com pista falsa no laço de `transcribe.rs` (AC-026-02).
- [x] **TASK-026-05** Tornar o laço genérico sobre a pista sem mudar `drain`; separar a publicação do reconhecimento em `work`; ligar o tinyasr quando `speech.instant`; `recognition` e `device`.
- [x] **TASK-026-06** `Speech.instant`, conferência ao iniciar em `mod.rs` e erro de abertura com `verify`.
- [x] **TASK-026-07** Comando `instant_download` (registrado em `main.rs` e `build.rs`), campo `instant` em `LocalStatus`; dois testes `#[ignore]` em `instant.rs` guiados por `PROSA_TINYASR_DIR`: `baixa_o_modelo` (baixa os dois arquivos para a pasta) e `ouve_uma_fala` (abre o modelo da pasta, passa `crates/prosa-local/tests/audio/fala4.wav` em blocos de 800 amostras pela pista e exige, sem pontuação e em minúsculas, `tráfego é pesado no centro da cidade` no texto definitivo e ao menos uma prévia antes dele).
- [x] **TASK-026-08** Interface: tipo `Speech`, `api.ts`, `mock.ts`, `motor.svelte.ts` (`downloadInstant`), `AssistantSpeech.svelte`, `Assistente.svelte`; teste `ui/src/components/AssistantSpeech.test.ts` (AC-026-05); catálogos `en` e `es` do Rust e da interface.
- [x] **TASK-026-09** Rodar `scripts/licencas` para regravar `LICENCAS-DE-TERCEIROS.txt`; seção em `docs/MODO-ASSISTENTE.md`.
- [x] **TASK-026-10** Permitir `instant_download` à janela principal em `crates/prosa/capabilities/principal.json` (`allow-instant-download`, junto de `allow-local-download`), manter o arquivo gerado `crates/prosa/permissions/autogenerated/instant_download.toml`, acrescentar o comando e o campo `instant` de `local_status` em `docs/CONTRATOS.md` e dar o campo `instant` aos `local_status` simulados de `ui/scripts/fluxos.mjs`.

## Validação

Seam: testes de unidade em `crates/prosa/src/assistant/instant.rs` e `transcribe.rs`, e `ui/src/components/AssistantSpeech.test.ts`. Recursos: rede (Hugging Face) e a pasta `$PROSA_TINYASR_DIR` só nos dois testes `#[ignore]`. Rodar da raiz, nesta ordem:

```
export PATH=$HOME/.cargo/bin:$PATH
npm --prefix ui run check          # exit 0, "COMPLETED ... 0 ERRORS 0 WARNINGS"
npm --prefix ui test               # exit 0, linha "Test Files" sem "failed"
npm --prefix ui run build          # exit 0, "✓ built in"
cargo fmt --all --check            # exit 0, sem saída
cargo clippy --locked -p prosa --all-targets -- -D warnings   # exit 0, "Finished"
cargo test --locked -p prosa -p prosa-i18n   # exit 0, toda linha "test result: ok."
export PROSA_TINYASR_DIR=$(mktemp -d)
cargo test --locked -p prosa instant::tests::baixa_o_modelo -- --ignored   # "test result: ok. 1 passed"
cargo test --locked -p prosa instant::tests::ouve_uma_fala -- --ignored --nocapture   # "test result: ok. 1 passed"
scripts/licencas --conferir        # exit 0
grep -c 'allow-instant-download' crates/prosa/capabilities/principal.json   # 1
git diff --stat beta-base -- crates/prosa-local/src crates/prosa-core/src crates/prosa/src/pipeline.rs   # sem saída
```

`beta-base` é a tag local do commit de partida. O AC-026-06 se prova pela saída de `grep -n '0.4.1-beta' Cargo.toml crates/prosa-local/Cargo.toml ui/package.json` e de `grep -n 'tinyasr 0.1.0' LICENCAS-DE-TERCEIROS.txt` colada em Execução.

**Orçamento:** 2 rodadas do gate caro. Estourou → `ESCALAR`, não insista.

## Execução

<!-- Preenchido durante Execute/Verify. Prova = teste, arquivo ou saída de comando. -->
| AC | Veredito | Prova |
|---|---|---|
| AC-026-01 | pass | instant::tests::eventos_viram_legendas_no_relogio_das_amostras_entregues, sem_as_vozes_a_pista_nao_guarda_audio, o_audio_guardado_nunca_passa_de_um_minuto |
| AC-026-02 | pass | transcribe::tests::the_end_of_the_queue_closes_a_microphone_reader_that_was_never_muted (mutação reproduzida na rodada 2), muting_closes_only_the_microphone_reader_and_the_end_closes_both, instant::tests::ouve_uma_fala |
| AC-026-03 | pass | iniciar_exige_os_dois_arquivos_e_um_idioma_coberto, o_idioma_vem_do_falado_ou_do_primeiro_do_ditado_que_o_modelo_cobre, instant_captions_are_checked_only_when_asked |
| AC-026-04 | pass | baixa_o_modelo (rede), o_estado_soma_os_dois_arquivos_e_o_que_ja_chegou, cancelar_interrompe_antes_de_pedir_qualquer_arquivo, modelo_que_nao_abre_passa_pela_conferencia_e_some |
| AC-026-05 | pass | ui/src/components/AssistantSpeech.test.ts, 10 de 10 |
| AC-026-06 | pass | grep de 0.4.1-beta nos cinco arquivos, LICENCAS-DE-TERCEIROS.txt:446, scripts/licencas --conferir exit 0, docs/MODO-ASSISTENTE.md:14 |

| Data | Evento/decisão |
|---|---|
| 2026-12-29 | Despacho: base beta-base |
| 2026-12-29 | TASK-026-01: `cargo metadata` regravou `Cargo.lock` (`Adding tinyasr v0.1.0 (...#c2e03f26)`, cinco pacotes em `0.4.1-beta`); `ui/package-lock.json` linhas 3 e 9 editadas à mão; grep abaixo |
| 2026-12-29 | TASK-026-02 e 03: 9 testes de `instant::tests` no `cargo test --locked -p prosa -p prosa-i18n` (`test result: ok. 213 passed; 0 failed; 5 ignored`, exit 0) |
| 2026-12-29 | TASK-026-04 e 05: `transcribe::tests::muting_closes_only_the_microphone_reader_and_the_end_closes_both` ok; `drain` delega a `run<R: Reader>` com as duas `Window`; `work` separa `publish` |
| 2026-12-29 | TASK-026-06: `transcribe::tests::instant_captions_are_checked_only_when_asked` ok; `instant::tests::modelo_que_nao_abre_passa_pela_conferencia_e_some` ok |
| 2026-12-29 | TASK-026-07: `baixa_o_modelo` → `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 217 filtered out; finished in 3.41s`, exit 0; `ouve_uma_fala` → cinco prévias, depois `linha há 3050 ms: O tráfego é pesado no centro da cidade.`, `test result: ok. 1 passed`, exit 0 |
| 2026-12-29 | TASK-026-08: `npm --prefix ui test` → `Test Files  11 passed (11)`, `Tests  73 passed \| 1 skipped (74)`, exit 0; `npm --prefix ui run check` → `COMPLETED 328 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS`, exit 0; `npm --prefix ui run build` → `✓ built in 730ms`, exit 0 |
| 2026-12-29 | TASK-026-09: `scripts/licencas` → `584 componentes, 289 textos, 922 KB`; `scripts/licencas --conferir` exit 0, sem saída |
| 2026-12-29 | Gate, rodada 1 de 2, na ordem da spec: `cargo fmt --all --check` exit 0 sem saída; `cargo clippy --locked -p prosa --all-targets -- -D warnings` → `Finished`, exit 0; `cargo test --locked -p prosa -p prosa-i18n` → 4 linhas `test result: ok.` (213, 2, 1 e 0 testes), exit 0; `git diff --stat beta-base -- crates/prosa-local/src crates/prosa-core/src crates/prosa/src/pipeline.rs` sem saída |
| 2026-12-29 | Desvio: `Cargo.toml` ganhou `[profile.dev.package.tinyasr] opt-level = 3`. Sem isso `ouve_uma_fala` falha no perfil de teste (duas vezes, fora do gate): o tinyasr sem otimização leva de 2 a 5 s por releitura de uma fala de 4,6 s e a linha definitiva chega sem prévia antes |
| 2026-12-29 | Desvio: `prosa_local::download::verify` não é um caminho público (o módulo `download` é privado); usado `prosa_local::verify`, a mesma função |
| 2026-12-29 | Arquivo gerado: o `tauri-build` criou `crates/prosa/permissions/autogenerated/instant_download.toml` ao compilar com o comando novo em `build.rs`; não editado à mão |
| 2026-12-29 | ESCALAR: `crates/prosa/capabilities/principal.json` não tem `allow-instant-download` e nenhuma task o nomeia (as specs 003 e 006 nomeavam). Não foi tocado. Sem a linha, o Tauri nega `instant_download` à janela principal e o botão Baixar falha no aplicativo |
| 2026-12-29 | Decisão: a conferência das legendas instantâneas roda em `control` depois da exigência do Whisper; primeiro os arquivos, depois o idioma. `Speech::apply` não olha para `instant`, então a releitura (`refine`) não muda |
| 2026-12-29 | Decisão: `content.device = "cpu"` é gravado ao iniciar, junto com `recognition`, e não na primeira fala |
| 2026-12-29 | Decisão: a pista do tinyasr ignora `fast` e `partial` de `captions`; as prévias saem da mesma passagem do texto definitivo |
| 2026-12-29 | Decisão: só a pista do sistema guarda áudio para as vozes; a do microfone é criada sem vozes, como no caminho do Whisper |
| 2026-12-29 | Decisão: `AssistantSpeech` ganhou a propriedade `live`, passada só por `Assistente.svelte`. Na releitura (`AssistantReview.svelte`, não nomeado e não tocado) a caixa não aparece |
| 2026-12-29 | Decisão: `remember`, `remembered` e `transcriptionLabel` saem do `<script module>` de `AssistantSpeech.svelte`, para o teste alcançar `localStorage` e o texto da revisão |
| 2026-12-29 | Decisão: `commands::partial` virou `pub(crate)` e `Progress` subiu para o módulo, para o reuso; `instant_download` confere o espaço por arquivo com `check_space`; `motor.download` e `downloadInstant` dividem `#transfer` |
| 2026-12-29 | Não nomeados e não tocados: `docs/CONTRATOS.md` (lista os comandos e campos de `local_status`) e `ui/scripts/fluxos.mjs` (os `local_status` simulados não têm `instant`; a interface trata a falta) |
| 2026-12-29 | ESCALAR: faltou nomear crates/prosa/capabilities/principal.json (allow-instant-download) e docs/CONTRATOS.md; aceito, TASK-026-10 acrescentada |
| 2026-12-29 | TASK-026-10: `grep -c 'allow-instant-download' crates/prosa/capabilities/principal.json` → `1`, exit 0; `instant_download.toml` gerado mantido; `docs/CONTRATOS.md` com `instant` em `local_status` e o comando `instant_download`; 4 `local_status` de `ui/scripts/fluxos.mjs` com `instant` |
| 2026-12-29 | Rodada parcial pedida pelo coordenador depois da TASK-026-10: `npm --prefix ui run check` → `COMPLETED 328 FILES 0 ERRORS 0 WARNINGS 0 FILES_WITH_PROBLEMS`, exit 0; `node ui/scripts/fluxos.mjs` → 112 linhas `ok`, 0 `FALHA`, 0 `de novo`, exit 0; `cargo clippy --locked -p prosa --all-targets -- -D warnings` → `Finished`, exit 0; `cargo test --locked -p prosa -p prosa-i18n` → 4 linhas `test result: ok.` (213 passed, 5 ignored; 2; 1; 0), exit 0; `git diff --stat beta-base -- crates/prosa-local/src crates/prosa-core/src crates/prosa/src/pipeline.rs` sem saída. Não repetidos nesta rodada: `npm --prefix ui test`, `npm --prefix ui run build`, `cargo fmt --all --check`, os dois testes `--ignored` e `scripts/licencas --conferir` |
| 2026-12-29 | Rodada 2 (Verify: prova fraca no AC-026-02): teste novo `transcribe::tests::the_end_of_the_queue_closes_a_microphone_reader_that_was_never_muted`, fila sem `MicOff`, exige `("sistema fim", 150, false)` e `("microfone fim", 100, true)` com e sem reunião; testes antigos e código de produção sem edição |
| 2026-12-29 | Par mutação → teste morto, em cópia temporária fora da árvore (rsync para o scratchpad, alvo próprio, apagada depois): laço final de `run` com `.enumerate().take(1)`; saída no bloco "Mutante" abaixo, exit 101. O teste `muting_closes_only_...` segue verde com a mutação |
| 2026-12-29 | Gate da rodada 2 na árvore real: `cargo fmt --all --check` exit 0 sem saída; `cargo clippy --locked -p prosa --all-targets -- -D warnings` → `Finished`, exit 0; `cargo test --locked -p prosa -p prosa-i18n` → 4 linhas `test result: ok.` (214 passed, 5 ignored; 2; 1; 0), exit 0 |
| 2026-12-29 | Verify rodada 1: APROVADO |

```
$ grep -n '0.4.1-beta' Cargo.toml crates/prosa-local/Cargo.toml ui/package.json
Cargo.toml:7:version = "0.4.1-beta"
crates/prosa-local/Cargo.toml:3:version = "0.4.1-beta"
ui/package.json:4:  "version": "0.4.1-beta",
$ grep -n 'tinyasr 0.1.0' LICENCAS-DE-TERCEIROS.txt | cut -c1-70
446:tinyasr 0.1.0 · Apache-2.0 · https://github.com/dkaraush/tinyasr
4794:cpal 0.18.2, embed_plist 1.2.2, rustls-platform-verifier 0.7.1, s
$ grep -n '0.4.1-beta' ui/package-lock.json
3:  "version": "0.4.1-beta",
9:      "version": "0.4.1-beta",
$ grep -c 'version = "0.4.1-beta"' Cargo.lock
5
```

Mutante (`for (track, reader) in readers.iter_mut().enumerate().take(1)` na linha 238 de `transcribe.rs`, só na cópia):

```
$ cargo test --locked -p prosa -- the_end_of_the_queue muting_closes_only
running 2 tests
test assistant::transcribe::tests::the_end_of_the_queue_closes_a_microphone_reader_that_was_never_muted ... FAILED
test assistant::transcribe::tests::muting_closes_only_the_microphone_reader_and_the_end_closes_both ... ok

thread 'assistant::transcribe::tests::the_end_of_the_queue_closes_a_microphone_reader_that_was_never_muted' (121249856) panicked at crates/prosa/src/assistant/transcribe.rs:796:13:
assertion `left == right` failed: reunião: false
  left: [("sistema fim", 150, false)]
 right: [("sistema fim", 150, false), ("microfone fim", 100, true)]

test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 217 filtered out; finished in 0.01s
exit 101
```
