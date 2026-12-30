---
status: done
depends: [002]
---

# 004 — Reuso do dicionário

Etapa 2.3. Reduzir leituras do SQLite e tokenização repetida. O resultado depende do contexto e do modelo, e uma mudança de vocabulário precisa aparecer já no ditado seguinte.

## Critérios de aceite

- **AC-004-01:** Uma segunda consulta idêntica evita repetir a varredura das palavras. Trocar o título muda a prioridade sem guardar o título. Trocar de aplicativo, desativar vínculos, editar, excluir, importar, adicionar e confirmar outra ocorrência nunca devolvem dados obsoletos, mesmo com outra conexão SQLite.
- **AC-004-02:** Dicas idênticas no mesmo motor são tokenizadas uma vez. Mudança de texto, ordem ou motor exige novos tokens. O contexto da fala e os orçamentos do prompt são respeitados.
- **AC-004-03:** Comparar com a entrega 001 nos mesmos áudios e aferir a redução do trabalho repetido com dados temporários.

## Tasks

- [x] **TASK-004-01** Testar e implementar o cache por aplicativo em `crates/prosa-core/src/store.rs` e `crates/prosa-core/src/store/corrections.rs`.
- [x] **TASK-004-02** Testar e implementar o cache de tokens em `crates/prosa-local/src/decode.rs`.
- [x] **TASK-004-03** Verificar regressões e descrever o ensaio em `docs/evidencias/004-cache.md` e `docs/CONTRATOS.md`.

## Validação

Até duas rodadas completas com saída zero. Usar o corpus da entrega 002.

```sh
cargo test --locked -p prosa-core --lib store::
cargo test --locked -p prosa-local --lib
```

## Execução

| AC | Veredito | Prova |
|---|---|---|
| AC-004-01 | pass | Uma varredura para consultas repetidas, prioridade por título e invalidação comprovada após todas as operações, inclusive entre conexões SQLite. |
| AC-004-02 | pass | Contagem de tokenizações confirma reuso, troca de ordem, texto e motor. Preservados o contexto recente e os limites de 140 e 200 tokens. |
| AC-004-03 | pass | Zero diferenças nos 210 pares. Com 3.000 termos, 100 leituras passaram de 100 consultas para zero e de 405,41 para 37,20 ms. |

| Data | Evento/decisão |
|---|---|
| 2026-12-28 | Despacho: base 4b1c99e |
| 2026-12-28 | `cargo test --locked -p prosa-core --lib store::` retornou 0. `test result: ok. 34 passed; 0 failed; 1 ignored`. |
| 2026-12-28 | `cargo test --locked -p prosa-local --lib` retornou 0. `test result: ok. 49 passed; 0 failed; 3 ignored`. |
| 2026-12-28 | [Provas e limites](../docs/evidencias/004-cache.md). |
| 2026-12-28 | Verify rodada 1: APROVADO |
