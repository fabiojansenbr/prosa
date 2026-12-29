# O que mudou no Prosa

[Checklist de evolução](../PRD-evolucao-do-prosa.md) · 28/12/2026 · Versão em desenvolvimento, sem publicação.

## Da causa ao efeito

- **1.6 · Precisão.** Faltava uma comparação repetível → dois modelos e duas versões processaram os mesmos áudios, com sotaques, ruído, nomes próximos, termos técnicos e silêncio. Em 210 pares, o texto foi idêntico entre as versões. Nas 24 gravações humanas originais, o Small teve 23,0% de erros por palavra e o Base, 41,8%. É uma diferença entre modelos nesta amostra.
- **2.1 · Tempo.** Era difícil saber onde o ditado demorava → o diagnóstico separa abertura, transcrição, revisão, colagem e espera total. Mostra a mediana e o p95, que ajuda a identificar as esperas mais longas.
- **2.2 · Recursos.** Faltava contexto para investigar lentidão ou correções frequentes → o painel mostra sinal, RAM, dispositivo efetivo, memória de vídeo dedicada quando conhecida e correções observadas. As medidas dos últimos 100 ditados colados ficam na sessão e podem ser apagadas.
- **2.3 · Dicionário.** Consultas e preparação de termos se repetiam → o Prosa reutiliza listas e tokens válidos. Com 3.000 termos, 100 leituras do dicionário passaram de 405 para 37 ms no ensaio local.
- **2.4 · Fim da fala.** Esperar sempre 150 ms prolongava ditados já terminados → silêncio e blocos regulares permitem encurtar a espera. Com a voz ainda presente ou instabilidade, a margem é preservada. O ganho reaproveita a análise de fala.
- **2.5 · Calibração.** Era preciso adivinhar qual configuração seria mais rápida → um teste local compara os modelos disponíveis, CPU, GPU e threads. A pessoa escolhe se aplica o resultado.
- **2.6 · Perfis.** Cada situação tolera um tempo de espera diferente → Rápido, Equilibrado e Máxima precisão ajustam o tempo dedicado a trechos incertos. Trocar o perfil não troca o modelo Whisper.
- **2.7 · Revisão.** Uma frase pronta podia passar por outra chamada de IA → uma opção permite pular a revisão leve em frases simples, mantendo a revisão quando detecta regras, estilo, correções, números ou formatação.
- **2.8 · Memória.** O modelo podia ocupar RAM durante longos intervalos → a liberação opcional considera uso recente e pressão de memória. Respeita o prazo manual e a opção Nunca.
- **2.9 · Voz.** Ritmo, pausas e volume variam entre entradas → um perfil opcional ajusta a espera e, com reforço ligado, o ganho. É possível redefinir os perfis. Se o microfone escolhido estiver ausente, a entrada substituta não herda os ajustes dele.

## Evidências por requisito

| Plano | Entrega | Critérios | Evidência |
| --- | --- | --- | --- |
| 1.1 a 1.5 | [Precisão](../../specs/001-precisao.md) | AC-001-01 a 05 | [Ditado e memória](001-precisao.md) |
| 1.6 | [Comparação](../../specs/002-avaliacao.md) | AC-002-01 a 03 | [420 transcrições](002-avaliacao.md) |
| 2.1 e 2.2 | [Diagnóstico](../../specs/003-diagnostico.md) | AC-003-01 a 03 | [Tempos e recursos](003-diagnostico.md) |
| 2.3 | [Reuso](../../specs/004-cache.md) | AC-004-01 a 03 | [Consultas e tokens](004-cache.md) |
| 2.4 | [Última sílaba](../../specs/005-captura.md) | AC-005-01 a 03 | [Blocos e amostras](005-captura.md) |
| 2.5, 2.6 e 2.8 | [Motor local](../../specs/006-motor.md) | AC-006-01 a 04 | [CPU, Metal, cancelamento e memória](006-motor.md) |
| 2.7 e 2.9 | [Revisão e voz](../../specs/007-preferencias.md) | AC-007-01 a 03 | [Preferências e limites](007-preferencias.md) |

## Validação em equipamento

Os dois ensaios abaixo permanecem abertos. O software passou por reprodução de arquivos reais e simulação das entradas. Os testes automáticos não demonstram a meta de espera até a colagem em aplicativos reais nem redução dos erros em relação à versão 0.3.1.

| Ensaio físico | macOS | Windows | Linux |
| --- | --- | --- | --- |
| 2.4 · Conferir a última sílaba ao soltar o atalho | Pendente | Pendente | Pendente |
| 2.9 · Alternar fone e microfone de mesa, testar pausas, ganho e redefinição | Pendente | Pendente | Pendente |

## Conferências complementares

- **Modelos e gravações.** Passaram os 14 testes opcionais de produção com Small, incluindo silêncio, troca de dispositivo, repetição e cancelamento. Também passaram abertura tardia, dicionário no fluxo ao vivo e no histórico, encerramento durante a carga e transcrição em janelas do Assistente. A simulação de duas horas verificou os limites da janela de áudio.
- **Interface.** Passaram 50 testes unitários, incluindo o de contraste com [24 temas do Omarchy](https://github.com/basecamp/omarchy/tree/6975405882b5fd164c356181597c01a80fd20bfa/themes), 88 fluxos Chromium e 36 verificações de tela e acessibilidade nos três idiomas. Os ensaios usaram uma ponte Tauri simulada. A checagem de tipos não apresentou erros ou avisos e a interface compilou.
- **Falhas simuladas.** Em cópias temporárias, os testes falharam ao trocar os tempos de colagem e total, devolver texto após cancelar, remover a proteção de números por extenso, anular a contribuição da pausa ou aceitar o microfone substituto como o escolhido. Na versão corrigida os mesmos testes passaram.
- **Materiais.** Os quatro testes do comparador Python e os três testes do leitor de áudio passaram. O pacote de escuta contém 52 gravações originais e 52 variantes com ruído. Verificamos os hashes e a integridade do ZIP. O controle de silêncio faz parte do teste de precisão e foi excluído do pacote de escuta.
- **Regressão.** A suíte Rust integrada em série passou com 375 aprovações e 35 casos ignorados por padrão. Dos ignorados, 24 foram exercitados à parte. Os demais incluem auxiliares de subprocessos, chamadas externas, download, cofre do sistema e controle da saída de som. A execução em paralelo apresentou duas falhas de prazo em testes de processos externos. As duas passaram isoladas e na suíte serial. Depois da correção final de formatação, passaram novamente os 106 testes do aplicativo e os 48 testes de texto habilitados, a formatação, o Clippy sem avisos e a compilação. A suíte completa de 375 foi executada antes desse último ajuste.

## Como conferir

Na preparação para os ensaios físicos, incluímos o [modelo Preciso](preciso.md). Em mais 105 pares o texto foi idêntico entre versões. Nas gravações humanas, ele teve 18,2% de erros por palavra nos originais e 24,8% com ruído. A execução usou Metal no Mac. O [roteiro dos itens 2.4 e 2.9](ensaio-microfones.md) separa os resultados simulados das verificações que ainda dependem dos microfones.

Use os comandos das especificações em cada linha da tabela. Execute a suíte em série com `RUST_TEST_THREADS=1 cargo test --locked --workspace`. Nos ensaios de voz use apenas arquivos de teste autorizados e os dois modelos descritos no relatório do item 1.6. Para incluir todos os temas na suíte da interface, defina `OMARCHY_THEMES` com a pasta de temas antes de executar `npm --prefix ui test`.


## Registro das entregas

Os 24 critérios das sete especificações de software foram aprovados. Três especificações passaram na primeira revisão. A última conferência da 007 tratou do caso de caixa alta após duas rodadas, com validação específica do filtro. O aceite do software não substitui os dois ensaios físicos do plano.

| Spec | Status | ACs pass/total | Tasks | Despachos | Rodadas | ESCALAR |
|---|---|---:|---:|---:|---:|---:|
| 001 | done | 5/5 | 6/6 | 1 | 2 | 0 |
| 002 | done | 3/3 | 3/3 | 1 | 1 | 0 |
| 003 | done | 3/3 | 4/4 | 1 | 2 | 0 |
| 004 | done | 3/3 | 3/3 | 1 | 1 | 0 |
| 005 | done | 3/3 | 3/3 | 1 | 1 | 0 |
| 006 | done | 4/4 | 4/4 | 1 | 2 | 0 |
| 007 | done | 3/3 | 3/3 | 1 | 3 | 1 |
