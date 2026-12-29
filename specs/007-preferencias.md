---
status: done
depends: [002]
---

# 007 — Revisão opcional e adaptação à fala

Etapas 2.7 e 2.9. Ambas as opções começam desligadas. As medições de voz ficam somente na sessão.

## Critérios de aceite

- **AC-007-01:** Somente com opção ativa, uma frase simples já pontuada pode dispensar revisão leve. Não dispensar por este caminho nos modos completo, Perguntar e Traduzir ou com regra, estilo, correção elegível, números, indício de autocorreção ou formatação. Não treinar estilo com um texto dispensado. Preservar o modo literal e o limite curto anterior.
- **AC-007-02:** A adaptação usa pausas observadas, ritmo e ganho de ditados bem-sucedidos do microfone selecionado. Sem fala suficiente ou perfil, manter padrões. Distinguir dois microfones, limpar ao desativar ou redefinir, rejeitar atualizações atrasadas. Nunca reter áudio ou frases no perfil. Com reforço desligado, não amplificar.
- **AC-007-03:** Controles e redefinição funcionam na interface nos três idiomas. Identificar os microfones físicos e sistemas que ainda precisam de teste.

## Tasks

- [x] **TASK-007-01** Adicionar configuração em `crates/prosa-core/src/config.rs` e verificar decisão de revisão em `crates/prosa-core/src/text.rs` e `crates/prosa/src/pipeline.rs`.
- [x] **TASK-007-02** Testar e integrar `crates/prosa/src/voice.rs` com app, engine, pipeline, comandos, permissões e configuração da interface.
- [x] **TASK-007-03** Testar em Estilo e Ajustes, simulação, traduções e fluxos da UI. Registrar o ensaio em `docs/evidencias/007-preferencias.md` e guias de instalação.

## Validação

Até duas rodadas completas, com saída zero.

```sh
cargo test --locked -p prosa --bin prosa
npm --prefix ui run check
npm --prefix ui run fluxos
```

## Execução

| AC | Veredito | Prova |
|---|---|---|
| AC-007-01 | pass | REVIEW_CUES reconhece “coloque” e “caixa”. O teste ready_sentence_skips_only_an_opted_in_light_review exige revisão para “Coloque todo o texto em caixa alta.” e preserva a dispensa para frases simples. Log com 106 aprovações, zero falhas e  |
| AC-007-02 | pass | Aprovação anterior preservada, com mutações de pausa e isolamento de microfone verificadas. |
| AC-007-03 | pass | Aprovação anterior preservada, com controles nos três idiomas e 24 telas verificadas. Testes físicos pendentes documentados. |

| Data | Evento/decisão |
|---|---|
| 2026-12-28 | Despacho: base 4b1c99e |
| 2026-12-28 | `cargo test --locked -p prosa --bin prosa` retornou 0. `test result: ok. 104 passed; 0 failed; 3 ignored`. |
| 2026-12-28 | `npm --prefix ui run check` retornou 0. `svelte-check found 0 errors and 0 warnings`. |
| 2026-12-28 | `npm --prefix ui run fluxos` retornou 0. `88/88. ok    diagnóstico em pt: medições da sessão e limpeza`. |
| 2026-12-28 | [Provas e limites](../docs/evidencias/007-preferencias.md). |
| 2026-12-28 | Verify rodada 1: REPROVADO — 3 findings |
| 2026-12-28 | Segunda rodada. Corrigidos números falados e comandos de formatação, isolamento de pausas, ganho e margem de entrada substituta. `cargo test --locked -p prosa --bin prosa` retornou 0 com 106 aprovações e três testes opcionais. |
| 2026-12-28 | Verify rodada 2: REPROVADO — 1 findings |
| 2026-12-28 | ESCALAR: O caso adicional de caixa alta revelou uma lacuna após duas revisões. Corrigir o filtro e conferir a decisão de revisão especificamente, sem repetir os ensaios de hardware e da interface. |
| 2026-12-28 | Decisão após escalonamento. Corrigir a causa encontrada e conferir somente a decisão de formatação com exemplos afirmativos e negativos no teste existente. Preservar a revisão de voz e interface já realizada. |
| 2026-12-28 | Verify rodada 3: APROVADO |
