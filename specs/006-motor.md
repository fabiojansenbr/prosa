---
status: done
depends: [002]
---

# 006 — Calibração, perfis e memória do motor local

Etapas 2.5, 2.6 e 2.8. As mudanças são opcionais. Preservar os padrões e nunca selecionar um modelo menos preciso sem ação da pessoa.

## Critérios de aceite

- **AC-006-01:** Por solicitação, comparar o tempo aquecido de modelos locais disponíveis na CPU e em aparelhos disponíveis com contagens distintas de threads. Não baixar arquivos nem enviar áudio. Distinguir fallback de GPU. Recomendar a menor duração medida com escolha manual e cancelamento. Não interromper um ditado em andamento.
- **AC-006-02:** Perfis Rápido, Equilibrado e Máxima precisão ajustam os orçamentos de processamento e releitura. Manter Equilibrado compatível, respeitar cancelamento e preservar o modo de releitura do histórico.
- **AC-006-03:** O modo opcional de memória considera uso recente e disponibilidade de memória sem exceder o limite manual. Zero continua significando nunca liberar por ociosidade. Sem dados do sistema, não supor pressão de memória.
- **AC-006-04:** Preferências antigas abrem com os padrões. Trocas de parâmetros relevantes não reaproveitam um motor incompatível. Interface, ajuda e traduções refletem os controles e suas limitações.

## Tasks

- [x] **TASK-006-01** Configuração e carregamento em `crates/prosa-core/src/config.rs`, `crates/prosa-core/src/local.rs`, `crates/prosa-core/src/local/calibration.rs` e catálogos Rust.
- [x] **TASK-006-02** Orçamentos e tempo de residência em `crates/prosa-local/src/engine.rs`, `crates/prosa-local/src/lib.rs`, `crates/prosa-local/src/memory.rs`, `crates/prosa-local/src/decode.rs` e manifestos se necessário.
- [x] **TASK-006-03** Comandos e permissões na janela principal em `crates/prosa/src/commands.rs`, `crates/prosa/src/main.rs`, `crates/prosa/build.rs`, `crates/prosa/capabilities/principal.json`, permissões geradas e interface nos componentes de Modelos, api, mock, traduções e fluxos.
- [x] **TASK-006-04** Rodar aquecimento e teste de voz com modelo local, verificar fluxo e documentar em `docs/evidencias/006-motor.md` e guias de instalação.

## Validação

Até duas rodadas completas com saída zero. Comparar o perfil padrão na mesma CPU da entrega 002.

```sh
cargo test --locked --workspace
cargo test --locked -p prosa-local --lib
npm --prefix ui run check
npm --prefix ui run fluxos
```

## Execução

| AC | Veredito | Prova |
|---|---|---|
| AC-006-01 | pass | Calibração real em CPU e Metal, duas contagens de threads, exclusão durante ditado, descarte de fallback e aplicação manual confirmados. |
| AC-006-02 | pass | Três perfis, orçamentos distintos, 210 transcrições sem diferenças no Equilibrado e releitura integral preservada. Mutação reproduzida duas vezes em cópias temporárias. Retornar texto ao cancelar fez o teste falhar em engine.rs:1009, que ex |
| AC-006-03 | pass | Testes confirmam uso recente, pressão simulada, teto manual, zero e ausência de dados do sistema. |
| AC-006-04 | pass | Configurações antigas, invalidação do motor, 88 fluxos e 24 telas em três idiomas aprovados. |

| Data | Evento/decisão |
|---|---|
| 2026-12-28 | Despacho: base 4b1c99e |
| 2026-12-28 | `cargo test --locked --workspace` retornou 0. `test result: ok. 163 passed; 0 failed; 11 ignored (prosa-core). Execução serial com RUST_TEST_THREADS=1`. |
| 2026-12-28 | `cargo test --locked -p prosa-local --lib` retornou 0. `test result: ok. 49 passed; 0 failed`. |
| 2026-12-28 | `npm --prefix ui run check` retornou 0. `svelte-check found 0 errors and 0 warnings`. |
| 2026-12-28 | `npm --prefix ui run fluxos` retornou 0. `88/88. ok    diagnóstico em pt: medições da sessão e limpeza`. |
| 2026-12-28 | [Provas e limites](../docs/evidencias/006-motor.md). |
| 2026-12-28 | Verify rodada 1: REPROVADO — 1 findings |
| 2026-12-28 | Correção da prova. `cargo test --locked --release -p prosa-local --lib profiles_keep_speech -- --ignored --test-threads=1` aprovou a interrupção observada do próprio ditado nos três perfis com emissor ainda aberto, depois a nova leitura e a repetição. |
| 2026-12-28 | Verify rodada 2: APROVADO |
