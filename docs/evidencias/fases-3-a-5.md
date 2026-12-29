# Integração de produtividade, Assistente e estabilidade

[Checklist principal](../PRD-evolucao-do-prosa.md) · [Metas do piloto](025-metas.md) · [Notas em desenvolvimento](../novidades/em-desenvolvimento.md)

Rodadas de 28 e 29/12/2026 na árvore de desenvolvimento da 0.3.1, base `4b1c99e`. As evidências de cada item descrevem os aparelhos, amostras e restrições. Os testes usaram arquivos públicos, dados sintéticos e perfis descartáveis.

Na [R11](029-windows.md), compilamos o Prosa e o editor de teste para Windows x64. A colagem confere se a cópia ainda pertence ao Prosa ao enviar o atalho e ao devolver o conteúdo anterior. O [comparador de microfones](ensaio-microfones.md) sinaliza resultados inconclusivos e permite ouvir a simulação do ganho inicial.

Na [R10](028-cancelamento.md), o motor distingue uma falha no cálculo logo após um cancelamento. A fila do Assistente recebe o fim do microfone em ordem com os blocos de áudio. Assim pode concluir uma resposta antes do fim da reunião, sem fechar a janela do áudio do sistema.

Na [R9](026-primeiro-ditado.md), se uma fala aguarda o modelo na CPU, o Prosa pode dispensar até duas passagens de aquecimento. No Omarchy o motor com Small levou 4,14 s até o primeiro texto com fala aguardando e 5,41 s com o ciclo completo. O pacote passou em 19 casos no Omarchy e nos 29 casos concorrentes emulados. O ensaio de edição registra quanto tempo o aplicativo levou para voltar ao estado ocioso e indica quando não foi possível testar desfazer.

A [verificação de editores na R9](027-editores.md) confirmou a restauração do texto no Writer com um Ctrl+Z e no campo GTK 4 com dois. O atalho de texto foi recusado ao iniciar em senha e ao mudar para ela durante a fala. No Mac, o ensaio usou uma janela invisível. O diagnóstico de Windows aguarda execução nativa.

Na [R8](017-eco-r8.md), a otimização do filtro preservou o áudio da R6. Os testes de pacotes cobriram Mac e [Arch em ambiente isolado](025-pacotes-r8.json). A R7 experimental foi descartada após aumentar os erros do Small.

## Ditado e edição

- Digitar termos de uma área um a um dava trabalho → [12 pacotes opcionais](010-pacotes.md) mantêm as palavras pessoais e respeitam a correção aprendida em cada aplicativo.
- Ajustar uma transcrição exigia voltar ao teclado → [cinco ações de edição](011-edicao.md) operam na seleção. O resultado só é salvo após a colagem. Desfazer exige a mesma seleção de resultado, campo, posição e janela em até dois minutos.
- Repetir assinaturas e respostas tomava tempo → [atalhos locais](012-atalhos.md) expandem frases explícitas. Uma troca de campo ou um terminal identificado bloqueia a expansão. Quando o motor trocou “texto” por “testa”, as chamadas ao revisor simulado caíram de duas para zero após a correção.
- Uma palavra duvidosa se perdia na frase → [o histórico sinaliza incerteza](013-incertas.md) e oferece correção, aprendizado opcional e desfazer. O limiar experimental pode sinalizar palavras certas ou deixar passar erros.

## Assistente

- Uma pergunta podia usar termos diferentes dos documentos → a [busca local](014-busca.md) combina termos exatos e conceitos em três idiomas. A primeira fonte correta passou de 3 para 12 nas 12 consultas sintéticas com sinônimos.
- Uma resposta era difícil de conferir → [trechos literais por afirmação](015-fontes.md) ajudam a identificar fontes ausentes, inconsistentes ou divergentes. Uma citação por si só não confirma a interpretação do modelo.
- Uma notificação de outro programa podia entrar na sessão → [a seleção de aplicativo](016-captura-app.md) limita a fonte no macOS 13 ou superior. Linux e Windows ainda capturam a saída inteira.
- Duas pessoas podiam dizer a mesma coisa → [o filtro de eco](017-eco.md) compara os sinais de áudio. A pausa termina de processar os blocos já aceitos. Quando as vozes começam juntas, o filtro confirma o mesmo atraso em vários quadros antes de subtrair uma cópia fraca. A [verificação de editores na R9](027-editores.md) confirmou a restauração do texto no Writer com um Ctrl+Z e no campo GTK 4 com dois. O atalho de texto foi recusado ao iniciar em senha e ao mudar para ela durante a fala. No Mac, o ensaio usou uma janela invisível. O diagnóstico de Windows aguarda execução nativa.

Na [R8](017-eco-r8.md), cinco de 36 misturas ficaram abaixo de 6 dB de redução do erro em cada tamanho de bloco. O filtro isolado consumiu 73,3% menos tempo de CPU no Omarchy e 79,7% menos no M2, com o mesmo áudio da R6.
- Vozes podiam se confundir → [o agrupamento experimental](018-vozes.md) permite corrigir rótulos. A exportação aguarda a revisão, e legendas simultâneas permanecem visíveis.
- Decisões ficavam espalhadas entre reuniões → a [memória por projeto](019-memoria.md) relaciona a sessão atual a até quatro anteriores, com expiração e exclusão.
- Tarefas podiam perder o contexto → [ação, responsável e prazo](020-tarefas.md) remetem às falas. A exportação exige confirmação e salva um arquivo de calendário por tarefa. Não há envio automático.

## Validação

- [Plataformas](021-plataformas.md) e [pacotes](024-pacotes.md) → os ensaios distinguem hardware, simulação e compilação cruzada.
- [Estabilidade](022-estabilidade.md) → cenários de rede interrompida, cancelamento, carga, migração e falha de disco usam recursos locais temporários.
- [Interface](023-interface.md) → testes de teclado, estados de erro, temas e três idiomas verificam os fluxos de uso.
- [Metas](025-metas.md) → medições do motor e dos filtros ficam separadas dos resultados de ponta a ponta.

### Resultado conjunto

No macOS arm64, a execução final com Cargo terminou com **516 testes aprovados, zero falhas e 38 ignorados por padrão**, incluindo o teste de compilação da documentação. Na interface, **64 testes Vitest, 110 fluxos do Chromium e 798 verificações de tela** passaram. As verificações de tela incluem variações de idioma, tema e largura.

Entre os 38 casos optativos há testes que usam modelos, rede, assinaturas, áudio do sistema, cofre, carga prolongada, subprocessos auxiliares ou amostras de volume. Os testes de voz e carga executados separadamente estão identificados abaixo. Os totais do Cargo mantêm a classificação da execução padrão.

### Reprodução conjunta

Execute em um ambiente de desenvolvimento com as dependências instaladas. Para a verificação optativa do modelo, PROSA_TEST_MODEL deve apontar para o Small Q8_0.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --features prosa/cli -- -D warnings
cargo build --locked --workspace --features prosa/cli
RUST_TEST_THREADS=1 cargo test --no-fail-fast --locked --workspace --features prosa/cli
cargo test --locked -p prosa --features cli --bin prosa contextual_dictionary_with_live_audio_and_history_replay -- --ignored --test-threads=1
python3 scripts/estabilidade.py
git diff --check
```

### Verificações adicionais

- No Mac com Small Q8_0, os dois [testes opcionais de encerramento](021-plataformas.md) passaram em CPU e em seleção automática.
- No [Linux ARM](021-linux.md), passaram 514 testes da suíte padrão, 12 de sessão gráfica, 12 de ditado e 7 de comandos em rodadas separadas. Os testes de colagem verificam a entrega do texto produzido pelo motor. A precisão da transcrição é avaliada à parte. As contagens se sobrepõem.
- Uma interrupção de sistema podia encerrar a fala → a [correção de captura no Linux](021-interrupcao.md) retoma a espera na mesma thread. O [pacote x86_64](024-arch-local.md) passou por instalação, atualização e reversão. No Omarchy, passaram 19/19 casos com áudio e tela virtuais. Na emulação, os 11 casos essenciais passaram tanto no PipeWire quanto no PulseAudio na repetição final.
- No [ensaio de códigos da R6](025-releitura.md), o Preciso reconheceu 960 de 1.000 no formato esperado, ante [938 na R5](025-codigos.md). O filtro de revisão barrou as 1.000 alterações em cada nível. Ainda há erros de reconhecimento antes da revisão.
- A conferência de áudio no [Mac](016-captura-app.md) agora detecta vazamentos breves e rajadas. A [simulação de instalação do Windows](024-windows.md) recusa 43 alterações. Os testes reais com duas fontes e com Windows nativo continuam pendentes.
- O [ensaio de colagem sob carga](025-colagem.md) mediu 108 entregas do Small e 85 do Base em 117 tentativas por modelo no Linux ARM virtual. No [Omarchy nativo com o pacote corrigido](025-colagem.md#repetição-no-omarchy-com-a-correção-de-captura), o Small entregou 107 e o Base 87. O [Preciso na RTX](025-wayland.md#omarchy-com-rtx) atingiu a meta de latência na R4 em sessão isolada. Foram 114 entregas em até 300 ms, ante 72 na R2. As frases sem erro no prazo passaram de 39 para 63. A mesma gravação ficou sem texto nas três rodadas.
- A primeira execução durante a integração falhou no caso de pausa de 250 ms. Após o ajuste, a execução integrada preservou as 4.000 amostras e distinguiu pausa de descarte. A última simulação de atraso cobre seis defasagens da fila.
- Em outra rodada, o processo de teste de cancelamento de CLI expirou antes de produzir o arquivo de identificação do filho. Os quatro testes Unix passaram na repetição isolada e na nova execução dos 214 testes ativos do núcleo. Os prazos e as asserções permaneceram iguais.
- Os quatro testes optativos de áudio do aplicativo e de integração passaram em separado. O Small Q8_0 em CPU recebeu o WAV público em três momentos de abertura do motor e repetiu o histórico com vocabulário contextual. O teste de abertura também conferiu cancelamento e encerramento. O Base Q8_0 transcreveu a amostra do Assistente em janelas.
- A verificação de armazenamento exercitou as duas janelas de falha na exclusão, referências a um WAV compartilhado e a migração 4 → 8. Os [29 testes específicos](022-estabilidade.md) foram executados separadamente, com sobreposição em relação à suíte geral. As contagens não devem ser somadas.
- A compilação de desenvolvimento no Mac, o Clippy com avisos tratados como erros, a formatação, a verificação de espaços e a [compilação de produção da interface](023-interface.md) passaram. O teste do motor usou o avaliador recompilado em modo de produção. A [rodada de distribuição](024-pacotes.md) separa as versões publicadas dos pacotes locais em desenvolvimento. Os testes opcionais de encerramento em Vulkan estão na [matriz de plataformas](021-plataformas.md).
