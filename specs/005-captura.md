---
status: done
depends: [002]
---

# 005 — Última sílaba e análise de áudio

Etapa 2.4. A espera atual de 150 ms é uma proteção ao soltar o atalho. Conservar a margem se os dados forem insuficientes ou se a frase ainda estiver terminando.

## Critérios de aceite

- **AC-005-01:** Reduzir a espera só se os blocos chegam regularmente e o final já está silencioso. Com fala, atraso, ruído ou dados insuficientes, preservar a proteção de 150 ms. Não descontar duas vezes a latência do dispositivo.
- **AC-005-02:** Em reprodução de blocos temporizados e de fala real, preservar a última sílaba e amostras tardias. Registrar quais plataformas tiveram teste físico e deixar o restante pendente.
- **AC-005-03:** O cálculo de ganho com reforço reutiliza a detecção de fala. Manter ganho, silêncio, corte e áudio idênticos à versão anterior.

## Tasks

- [x] **TASK-005-01** Testar e adaptar a espera em `crates/prosa/src/capture.rs` e `crates/prosa/src/engine.rs`.
- [x] **TASK-005-02** Verificar paridade e eliminar a medição duplicada em `crates/prosa-core/src/audio.rs` e `crates/prosa/src/pipeline.rs`.
- [x] **TASK-005-03** Registrar testes em `docs/evidencias/005-captura.md` e `docs/CONTRATOS.md`.

## Validação

Até duas rodadas completas, com saída zero.

```sh
cargo test --locked -p prosa --bin prosa capture::
cargo test --locked -p prosa-core --lib audio::
```

## Execução

| AC | Veredito | Prova |
|---|---|---|
| AC-005-01 | pass | Esperas de 50 e 100 ms em silêncio regular. Margem de 150 ms preservada ou restaurada nos casos adversos, com compensação única da latência. Dois testes falharam antes da implementação e passaram depois. |
| AC-005-02 | pass | Reprodução real preservou integralmente 64.000 e 62.400 amostras, sem perdas. Testes físicos pendentes nas três plataformas estão documentados. |
| AC-005-03 | pass | Detecção única no pipeline e paridade de ganho, silêncio, corte e WAV nos dez testes de áudio. |

| Data | Evento/decisão |
|---|---|
| 2026-12-28 | Despacho: base 4b1c99e |
| 2026-12-28 | `cargo test --locked -p prosa --bin prosa capture::` retornou 0. `test result: ok. 18 passed; 0 failed; 1 ignored`. |
| 2026-12-28 | `cargo test --locked -p prosa-core --lib audio::` retornou 0. `test result: ok. 10 passed; 0 failed`. |
| 2026-12-28 | [Provas e limites](../docs/evidencias/005-captura.md). |
| 2026-12-28 | A revisão apontou a quantização do WAV. Adicionada comparação direta de PCM e repetido `cargo test --locked -p prosa-core --lib audio::` com 10 testes aprovados. |
| 2026-12-28 | Verify rodada 1: APROVADO |
