# 019 — Memória do projeto e decisões divergentes

[Critérios de aceite](../../specs/019-memoria.md) · 28/12/2026 · macOS 26.5.2 arm64, Rust 1.95.0, Node 24.19.0. Dados sintéticos, sem microfone, conta, modelo ou rede.

## Comportamento

Em **Conversa → Comparar com outras sessões**, a revisão atual participa da consulta. É possível marcar até quatro outras sessões do mesmo projeto. **Guardar seleção** registra no SQLite privado somente o projeto, o ID de cada sessão marcada e seu vencimento. A revisão não seleciona as sessões ao reabrir. **Marcar sessões da memória** recupera as marcações disponíveis. A consulta à IA ainda exige **Perguntar**, de acordo com o provedor autorizado na abertura.

O comando Tauri existente `assistant_library`, restrito à janela principal, recebe `memory` com o ID da revisão e uma ação (`inspect`, `save`, `forget` ou `compare`). O projeto vem da revisão no servidor. Guardar e inspecionar usam apenas metadados. A consulta valida a seleção inteira antes de ler as transcrições.

Cada vínculo vence no menor prazo entre a retenção da sessão e os 7, 30 ou 90 dias escolhidos. A interface aberta agenda uma atualização no vencimento. Com o aplicativo fechado, a limpeza física ocorre no próximo acesso que processa a retenção da biblioteca. A exclusão explícita apaga as linhas do projeto. Mudar uma sessão de projeto ou excluí-la remove seu vínculo. As sessões e as respostas já salvas, inclusive citações, têm retenção própria e permanecem após apagar a memória.

**Comparar decisões neste dispositivo** confronta as falas confirmadas das sessões escolhidas, incluindo a atual. Cada par mostra as duas transcrições, os títulos, datas e horários. O vínculo contém ID, índice e tempo de cada fala. O resultado é temporário. O detector procura aprovação e rejeição do mesmo objeto e mudanças em prazos, datas de entrega ou orçamentos rotulados em PT, EN e ES. Usa a última ocorrência por assunto na ordem da transcrição e mostra até 20 pares. Pode confundir assuntos com rótulos iguais e perder paráfrases. O usuário decide como interpretar os pares.

## Verificações focadas

- [Testes Rust da memória](../../crates/prosa/src/assistant/library/memory/tests.rs) cobrem a forma da mensagem Tauri, isolamento, IDs inválidos ou repetidos, limite, ausência de seleção automática, referência com transcrição ilegível, migração, falha de gravação forçada, reabertura, vencimento no milissegundo limite, remoção, mudança de projeto e falas nos três idiomas. A primeira compilação identificou uma leitura de contagem SQLite em `usize`. O teste passou a usar `i64`. No binário de testes recompilado com `cli`, o filtro `assistant::library:: --test-threads=1` passou com 9 testes, 0 falhas, 0 ignorados e 148 fora do filtro. Cinco dos nove testes são específicos desta entrega. A execução usou o binário atualizado da compilação compartilhada para evitar nova espera pelo bloqueio do Cargo.
- [Testes da interface](../../ui/src/lib/assistant-memory.test.ts), assistente e catálogos passaram em conjunto, com 14 testes na repetição após a revisão. A verificação Svelte focada em AssistantMemory, AssistantReview e nos arquivos TypeScript da memória terminou sem erros ou avisos.
- [Fluxo em Chromium 161.0.8219.4](../../ui/scripts/memoria.mjs) aprovado. O componente real de revisão com cinco sessões sintéticas e Tauri simulado bloqueou a quinta marcação, exibiu as duas falas, navegou à origem e reabriu sem marcações. A pergunta recebeu os quatro IDs só após ação explícita. Apagar a memória e avançar o relógio por sete dias removeram as marcações e preservaram as cinco opções. Em uma compilação temporária com restauração automática introduzida de propósito, a asserção após reabrir falhou com quatro marcações em vez de zero. A execução sem a mutação passou.

## Retenção de falas abertas na revisão

A revisão independente identificou que **Ver trecho** mantinha a fala completa na tela depois de a biblioteca recusar outra consulta. Reproduzi o problema no Chromium antes da correção. O teste encontrou uma fala quando esperava zero.

A [revisão](../../ui/src/components/AssistantReview.svelte) agora limpa o trecho antes de cada leitura e, em caso de recusa, descarta todas as falas abertas daquela sessão de origem. A [memória](../../ui/src/components/AssistantMemory.svelte) informa quando a lista de fontes muda, vence ou sai da tela. O texto só aparece se a tentativa ainda é a mais recente para aquela fala, a fonte está disponível e o prazo continua válido. A resposta já salva com a conversa mantém sua retenção própria.

O [teste de regressão](../../ui/scripts/memoria.mjs) passou após a correção com duas falas da mesma fonte, nova consulta recusada, exclusão e expiração da memória, saída e retorno à conversa, mudança de sessão com resposta atrasada e expiração da própria fonte. A atualização periódica do status da mesma revisão conservou a fala aberta. No vencimento da fonte, o controle ficou desabilitado. A ponte Tauri foi simulada e o relógio avançou por dois períodos de sete dias. A verificação Svelte focada passou sem avisos ou erros. Um teste de legendas simultâneas falhou durante a edição paralela do exportador e passou na repetição conjunta após essa edição.

## Reprodução

Na raiz do projeto, com as dependências e o Chromium de testes disponíveis.

```sh
CARGO_BUILD_JOBS=2 cargo test --offline --locked -p prosa --features cli --bin prosa assistant::library:: -- --test-threads=1
rustfmt --edition 2021 --check crates/prosa/src/assistant/library.rs
cd ui
npm test -- src/lib/assistant-memory.test.ts src/lib/texto.test.ts src/lib/assistant.test.ts
node scripts/memoria.mjs
```

## Checklist da entrega

- [x] Definir resultados observáveis, erros e limites.
- [x] Demonstrar a detecção de restauração automática indevida e repetir o teste.
- [x] Verificar migração e recuperação com dados temporários.
- [x] Completar a regressão, a análise estática e a compilação gerais na integração.
- [x] Exercitar a interface com dados sintéticos. O ensaio usa uma ponte simulada e não abre a janela nativa do Tauri. O fluxo não requer áudio.
- [x] Conferir a integração em revisão independente.
- [x] Documentar comportamento, traduções e limitações.

[Resultados da integração e verificações pendentes](fases-3-a-5.md)
