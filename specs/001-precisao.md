---
status: done
depends: []
---

# 001 — Precisão do ditado

## Contexto

Primeira entrega da [fase 1](../docs/PRD-evolucao-do-prosa.md). O app já detecta correções e oferece desfazer, mas descarta a grafia anterior. O Whisper recebe até 140 tokens do dicionário. A revisão depende das instruções dadas à IA.

## Critérios de aceite

- **AC-001-01:** Dada a mesma correção em dois ditados no app A, quando o banco reabrir, então a grafia corrigida precede termos globais mais novos em A e o par só é elegível em A. Uma observação ou dois destinos de grafia concorrentes não permitem substituição. Editar ou excluir o termo elimina seus vínculos.
- **AC-001-02:** Dado um termo também presente no assunto local autorizado, quando houver muitos termos, então ele tem prioridade sobre termos globais sem relação. Ao vivo, no WAV e ao repetir, o app usa o contexto do destino sem incluir seu título ou as grafias erradas na lista enviada. Sem aprendizado ou com retenção Nunca não usa nem registra pares.
- **AC-001-03:** Dado um ditado revisado, quando a revisão trocar um nome do dicionário presente, alterar AB-0017, inverter 12/03 ou trocar R$ 10,50 por R$ 1050, então usar o texto original higienizado. Aceitar pontuação legítima. Não alterar o bruto, o modo literal, o limite sem IA, Perguntar ou Traduzir.
- **AC-001-04:** Dado um trecho de pelo menos 1,2 s com log de probabilidade abaixo de −2,53 em um token alfanumérico após a abertura e sem outra tentativa, quando a estimativa couber em até 150 ms e na paciência disponível, então a releitura local pode usar uma janela maior para esse trecho. Com alta confiança ou orçamento insuficiente, esse motivo não gera outra leitura. Preservar cancelamento, detecção de silêncio e leitura manual.
- **AC-001-05:** Dado um par inequívoco elegível e a grafia ouvida como palavra inteira, quando o ditado passar por revisão, então usar a correção no texto de trabalho e manter o bruto. Em contexto conflitante ou dentro de outra palavra não substituir.

## Limites e casos especiais

Se o foco demorar mais de 80 ms, usar o dicionário global no fluxo ao vivo e manter a mesma ordem no filtro de eco. Sem histórico, evitar criar vínculos novos. Não gravar títulos ou frases nos vínculos. Não criar novas chamadas de rede. Aferição populacional das metas e interfaces novas ficam fora desta entrega.

## Tasks

- [x] **TASK-001-01** Escrever casos positivos e negativos para os critérios antes de implementar cada caminho.
- [x] **TASK-001-02** Persistir correções e classificar termos em `crates/prosa-core/src/store.rs` e, se necessário, `crates/prosa-core/src/store/corrections.rs`. Usar bancos temporários.
- [x] **TASK-001-03** Conferir revisões em `crates/prosa-core/src/text.rs` com `crates/prosa-core/src/text/protection.rs` e `crates/prosa-core/src/text/spelling.rs`.
- [x] **TASK-001-04** Ajustar a decisão de releitura em `crates/prosa-local/src/decode.rs` e testar o orçamento e a incerteza.
- [x] **TASK-001-05** Integrar o aprendizado, a ordem dos termos, a substituição e a revisão em `crates/prosa/src/app.rs`, `crates/prosa/src/engine.rs`, `crates/prosa/src/pipeline.rs` e `crates/prosa-core/src/stt.rs`. Documentar contratos em `docs/CONTRATOS.md` e ajustar os guias `docs/INSTALACAO.md`, `docs/INSTALL.md`, `docs/INSTALACION.md` e a explicação em `ui/src/pages/Dicionario.svelte`, `ui/src/textos/en.json` e `ui/src/textos/es.json`.
- [x] **TASK-001-06** Conferir a integração com as suítes do projeto e uma amostra de áudio local. Registrar medições em `docs/evidencias/001-precisao.md`.

## Validação

Usar os testes de Store, texto, decodificação e pipeline, com SQLite temporário e sem serviços externos. Todos os comandos devem encerrar em 0. Espera-se `test result: ok` nas suítes Rust e nenhuma diferença de formatação.

```sh
cargo fmt --all -- --check
cargo test --locked --workspace
```

Até duas rodadas completas de verificação. Registrar correções e evidências por critério.

## Execução

| AC | Veredito | Prova |
|---|---|---|
| AC-001-01 | pass | SQLite reaberto confirmou prioridade e elegibilidade por aplicativo. Observação única, conflitos, edição e exclusão passaram nos testes. |
| AC-001-02 | pass | Com 122 termos, quatro mutações independentes no fluxo ao vivo, WAV, Repetir e filtro de eco fizeram o teste falhar. Passaram os casos de foco tardio, privacidade e voz real. |
| AC-001-03 | pass | A revisão preservou o bruto e rejeitou alterações de nome, código, data e valor. Pontuação, modo literal, limite sem IA, Perguntar e Traduzir passaram. |
| AC-001-04 | pass | Excluir 1,20 s ou incluir −2,53 fez o teste falhar em cada mutação. Passaram os testes de orçamento, silêncio, cancelamento e releitura manual. |
| AC-001-05 | pass | Restaurar a busca por substring fez falhar “Alen fez o balanço”. A versão corrigida mantém “Alen e Alan”, respeita palavras inteiras e preserva o bruto. |

| Data | Evento/decisão |
|---|---|
| 2026-12-28 | Despacho: base 4b1c99e |
| 2026-12-28 | Os testes de armazenamento usam bancos temporários. O caso de e-mail falhou antes da restrição e passou depois. A suíte de nomes cobre grafias compostas e NFC. |
| 2026-12-28 | `cargo fmt --all -- --check` terminou em 0, sem diferenças. `cargo test --locked --workspace` terminou em 0 com 341 aprovações, nenhuma falha e 31 testes ignorados na execução padrão. |
| 2026-12-28 | `cargo clippy --locked --workspace --all-targets -- -D warnings` terminou em 0. Interface com Node 24, 49 testes aprovados, 1 condicional ignorado, 77 fluxos aprovados e compilação sem erros. |
| 2026-12-28 | `contextual_dictionary_with_live_audio_and_history_replay`, `what_the_microphone_hears_reaches_the_model_even_if_it_opens_late` e `dictionary_does_not_change_the_detected_language` passaram com Whisper small-q8_0 na CPU. |
| 2026-12-28 | Verify rodada 1: REPROVADO — 4 findings |
| 2026-12-28 | Corrigido o caso “Alen fez o balanço”. O teste falhou com a implementação anterior e passou com a comparação por termo. Adicionados casos para os limites de 1,2 s e −2,53. |
| 2026-12-28 | Os testes do fluxo real de vocabulário passaram com 122 termos, inclusive foco tardio e filtro de eco. O teste com áudio voltou a passar conferindo o texto bruto ao vivo, no WAV e ao repetir. |
| 2026-12-28 | [Medições locais](../docs/evidencias/001-precisao.md) com Small e Base, quatro frases originais e quatro com ruído. Mesmas transcrições nos 16 pares. Migração SQL de 3.000 palavras sem perda de registros nem erros de integridade. |
| 2026-12-28 | Segunda rodada com `cargo fmt --all -- --check`, `cargo test --locked --workspace` e Clippy com avisos tratados como erros, todos com saída 0. Foram 344 testes aprovados incluindo o exemplo compilado, 0 falhas e 31 ignorados por padrão. Outros 20 passaram individualmente nas verificações extras. Os 14 do modelo passaram nas duas execuções de produção. |
| 2026-12-28 | Compilação de `prosa` concluída com sucesso. As 32 transcrições da conferência em modo de produção preservaram o resultado dos 16 pares. |
| 2026-12-28 | Verify rodada 2: APROVADO |
