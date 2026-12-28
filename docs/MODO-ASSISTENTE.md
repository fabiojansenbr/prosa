# Modo Assistente do Prosa

O recurso está em teste na branch `feat/modo-assistente`. Veja [como usar](INSTALACAO.md#modo-assistente). O plano original, elaborado sobre `7ee7f8e`, continua abaixo como referência para os critérios de liberação.

## O que entrou nas cinco fases

1. O app abre a origem selecionada depois que o indicador responde. A bandeja e a página **Assistente** dão acesso aos controles. A sessão começa sempre por uma ação explícita no painel. O nível de áudio é mostrado durante a escuta.
2. O detector preserva o nível de ruído entre cortes. Em reuniões, espera até 1,6 segundo por uma continuação e divide a fala contínua ao atingir 12 segundos. Em aulas, o limite é de oito segundos. A janela descarta amostras processadas e a fila de inferência tem limite. Uma prévia a cada dois segundos é omitida se o motor ficar lento. Notas automáticas e resumo incremental usam a IA escolhida a cada cinco trechos e no encerramento.
3. Uma pasta por sessão, com prévia e confirmação, SQLite FTS5 em memória e até cinco trechos para consulta. Limites de 1.800 arquivos, 256 KiB por arquivo e 16 MiB no total. O índice reflete o conteúdo na confirmação. Refaça a seleção para atualizá-lo. Durante a escuta, o cartão apresenta a resposta. **Ver fontes** revela os trechos e as posições na cópia indexada. A validação dos números das fontes não garante que a interpretação do modelo esteja correta.
4. Reuniões permitem habilitar o microfone e a identificação de perguntas em português, inglês e espanhol. O modo automático procura uma construção interrogativa com assunto na fala final do sistema. Ignora confirmações como “né, gente?” e consulta apenas a última pergunta do trecho. A busca manual aceita palavras isoladas. O sistema e o microfone usam janelas separadas e um relógio comum. A supressão de frases idênticas próximas não substitui cancelamento de eco. Use fones. O atalho configurável abre a página ou pausa e retoma uma sessão existente.
5. Linux usa monitor via PulseAudio, inclusive PipeWire com compatibilidade PulseAudio. Windows usa WASAPI loopback por CPAL. No macOS, ScreenCaptureKit captura o som do sistema e exclui o próprio processo. O bloqueio depende dos sinais disponíveis em cada sistema. No Linux, o Prosa consulta Hyprland e logind. Se o ambiente não sinalizar bloqueio, pause antes de se afastar.

## Escolha de IA por sessão

A transcrição continua com o Whisper local. O Assistente seleciona o Ollama automaticamente apenas quando já está configurado com endereço local e o nome do modelo não contém `cloud`. Confira se o modelo realmente roda no computador. Nos outros casos começa sem IA de texto. Selecionar **Ollama local** nessa situação usa o modelo padrão do Prosa no servidor local padrão.

A outra opção usa a IA escolhida em **Modelos**. São compatíveis OpenAI, Anthropic, Gemini, Groq, OpenRouter, servidor próprio, Ollama, Claude Code e Codex. O Antigravity fica de fora porque não permite desativar a busca na web. As chaves continuam no cofre do Prosa. A escolha fica fixa até descartar a sessão, inclusive durante a revisão.

- A primeira autorização permite enviar falas transcritas, resumo anterior e perguntas ao provedor. Sem base selecionada, as sugestões usam as falas recentes.
- Com uma base selecionada, uma autorização separada permite incluir trechos relevantes e caminhos de arquivos nas consultas. Sem ela, os resumos continuam ativos e as perguntas fazem só uma busca local.
- Pode haver custos e retenção pelo provedor. Ao pausar, os pedidos anteriores podem já ter sido recebidos. Nenhum áudio é enviado ao modelo de texto.

**Validação realizada.** Testes Rust e Svelte, amostra de voz transcrita na CPU com o Whisper base-q8_0, duas horas de áudio sintético no teste de janelas e captura de um monitor virtual real no PipeWire em Linux ARM64. O fluxo no aplicativo macOS usou WAV de teste e uma API local simulando o Ollama. Os módulos de captura e de bloqueio do Windows passaram por verificação de tipos para x86_64. Restam a matriz de chamadas reais, o teste de permissões e hardware nativo em cada plataforma, a avaliação da qualidade com modelos de texto reais e as medições de latência do piloto.

**Testes adicionais.** Defina `PROSA_ASSISTANT_MODEL` com o caminho de um modelo local para o teste de fala. Para o teste de saída, crie um dispositivo virtual isolado chamado `prosa_qa` com monitor `prosa_qa.monitor` e disponibilize `paplay`. O teste reproduz somente a amostra de voz do projeto.

```sh
cargo test --locked -p prosa-core --test assistente -- --ignored
cargo test --locked -p prosa-local two_hours -- --ignored
cargo test --locked -p prosa monitor_captures -- --ignored
```

## Plano original

**Objetivo.** Acompanhar o áudio que a pessoa escolheu ouvir, registrar o que importa e sugerir uma resposta curta enquanto a pergunta ainda é relevante. A pessoa decide o que dizer, copiar ou salvar.

## Como seria usar

1. Abra **Assistente** na janela principal ou na bandeja. Escolha **Vídeo ou aula** ou **Reunião**. O Prosa sempre abre com a escuta desligada.
2. Confira a origem do áudio, o modelo de transcrição, o destino dos dados e, se quiser, a pasta do projeto. A prévia lista os arquivos incluídos e os ignorados. É possível começar sem base de conhecimento.
3. Clique em **Iniciar**. Uma cápsula visível sobre as janelas mostra “Ouvindo”, tempo, origem, estado do microfone e controles de pausa e encerramento. Clique nela para abrir o painel sem interromper a reunião. Recolher o painel mantém a cápsula.
4. **Pausar** fecha as capturas, descarta blocos pendentes e interrompe novos envios. A cápsula muda para “Pausado”. **Retomar** começa um novo trecho e marca a lacuna. **Encerrar** fecha as fontes imediatamente e oferece a revisão do material já capturado. **Descartar** cancela o processamento e limpa os dados temporários.
5. Revise o resumo e escolha o que exportar em Markdown. A transcrição completa é opcional. Sem exportação, a sessão é descartada ao sair da revisão, com aviso. Uma nova sessão sempre exige nova ativação.

| Perfil | Durante a escuta | Ao encerrar |
| --- | --- | --- |
| Vídeo ou aula | Som do sistema, legendas ao vivo, tópicos com horário e botão “Marcar trecho”. Sugestões automáticas desligadas. | Síntese por assunto, destaques e pontos para rever. Os tempos são da sessão, pois o Prosa não conhece a posição do player. |
| Reunião | Som do sistema, microfone opcional, transcrição, decisões, perguntas em aberto e sugestões consultando o projeto escolhido. | Decisões, tarefas, responsáveis e prazos apenas quando mencionados, com acesso à fala de origem. |

A captura da saída pode incluir outras abas, notificações e conversas. A escolha de um aplicativo ou de uma aba específica fica para uma etapa posterior. O Prosa não precisa entrar na chamada como participante. Lembrar a pessoa de avisar os participantes e obter as autorizações necessárias. O indicador local não avisa as outras pessoas.

**Sua voz.** Em geral a saída contém só o que você escuta. Para incluir suas falas, habilite o microfone separadamente. Silenciar o microfone dentro do Meet, Teams ou Discord pode deixar o microfone do Prosa ativo. Exibir esse aviso antes de habilitá-lo e oferecer um controle próprio na cápsula. Distinguir “Microfone” de “Sistema”, sem inventar identidades para os participantes.

## Exemplo de reunião sobre o Prosa

**Base selecionada** · pasta `prosa/`, com a documentação em português e o código relevante.

> **12:08 · Sistema** — Se o cliente estiver sem internet, ele consegue ditar e fazer perguntas?
>
> **Sugestão** — Sim, com os modelos já instalados. Usamos o Whisper local para o ditado e podemos usar o Ollama para responder às perguntas. Para o ditado literal, dá para desligar a revisão por IA.
>
> **Conferir** · [Primeiro ditado](../README.pt-BR.md#primeiro-ditado) · [Modelos](../README.pt-BR.md#modelos)

Se a pergunta for “Em que dia vamos lançar o assistente?” e a base não trouxer uma data, mostrar **“Não encontrei uma data confirmada no projeto”** e oferecer **Marcar como pendência**. Uma sugestão só entra nas decisões se alguém realmente disser e confirmar aquilo na reunião.

## Ordem de entrega

Fazer o primeiro piloto no Linux com Omarchy e PipeWire, onde há mais evidência de testes do próprio Prosa. Antecipar uma prova curta em cada outro sistema antes de fechar a interface de captura. A ordem é uma recomendação e pode mudar conforme a máquina de uso.

| Etapa | O que entregar | Como saber que funcionou |
| --- | --- | --- |
| 1. Ouvir e parar | Fonte de saída separada, teste explícito de nível, cápsula, pausa, retomada e encerramento. | Com fones e microfone desabilitado, o medidor acompanha um vídeo. Pausar libera a fonte. Perda de dispositivo ou indicador interrompe a escuta. |
| 2. Transcrever e anotar | Whisper local contínuo, texto provisório e confirmado, horários, marcações, notas ao vivo, resumo e exportação. | Acompanhar uma hora de aula, inclusive silêncio e retomada. Encontrar uma fala pelo horário e exportar notas sem salvar o áudio. |
| 3. Responder com o projeto | Seletor de pasta, busca local, botão “Sugerir resposta” para a última pergunta ou trecho selecionado, cartão com fontes. | Usar a pergunta sobre o Prosa acima, abrir as fontes corretas e reconhecer a ausência de uma data de lançamento. |
| 4. Acompanhar reuniões | Microfone opcional, sincronização das fontes, perguntas automáticas configuráveis, modo discreto e resumo de decisões. | Em chamada de teste, ouvir os dois lados sem duplicar frases. Uma pergunta gera no máximo um cartão. Desativar sugestões preserva a transcrição. |
| 5. Ampliar a cobertura | Finalizar Windows e macOS, validar permissões, rotas e mudanças de dispositivo. Avaliar captura por aplicativo e transcrição remota separadamente. | Publicar por plataforma a matriz de testes reais com navegador, clientes de chamada disponíveis, fones e alto-falantes. |

**Primeiro piloto útil para o projeto** · etapas 1 a 3. Permite acompanhar um vídeo ou o lado remoto de uma reunião e pedir uma resposta com um clique. A etapa 4 completa a experiência de sugestões espontâneas. Medir a qualidade do botão manual primeiro permite separar erros de busca dos erros de detecção de perguntas.

## Implementação proposta

### Uma sessão independente do ditado

- Criar `AssistantSession` em `prosa-core` e um coordenador no app Rust. Estados visíveis de preparação, escuta, pausa, finalização, revisão e erro. Um identificador de sessão e uma geração por retomada impedem que resultados atrasados reapareçam em outra conversa.
- A [sessão de ditado](../crates/prosa-core/src/session.rs) e o [motor do app](../crates/prosa/src/engine.rs) têm atalhos de curta duração, limite padrão de [15 minutos](../crates/prosa-core/src/config.rs) e opção de silenciar outros aplicativos. Preservar esses comportamentos no ditado. O assistente nunca silencia o áudio de origem, lê a seleção ativa ou cola texto. No piloto, exigir pausa para liberar o motor para ditado, pergunta, tradução ou teste de microfone. Não retomar automaticamente.
- Adaptar a [cápsula](../ui/src/Faixa.svelte) e o [cartão](../ui/src/Cartao.svelte) com estado próprio. Usar superfície distinta de `prosa-faixa` no Hyprland para preservar o Esc do ditado. Não tomar foco ao exibir sugestões. Adicionar comandos na bandeja e atalho configurável, com textos em português, inglês e espanhol. No modo discreto, mostrar apenas o estado e a quantidade de sugestões. Avisar que compartilhar a tela inteira pode expor o painel.
- Iniciar a captura só com indicador pronto. Ao bloquear a tela, suspender o computador, perder a fonte ou falhar a interface, fechar os fluxos e exigir retomada explícita. A bandeja oferece um segundo caminho para parar. Nunca trocar silenciosamente para outra saída ou para o microfone.

### Captura e transcrição contínuas

| Sistema | Caminho para a prova técnica | Verificação crítica |
| --- | --- | --- |
| Linux | Usar o [monitor da saída no PipeWire](https://docs.pipewire.org/group__pw__keys.html) ou o monitor exposto pela compatibilidade PulseAudio. A [lista de microfones atual](../crates/prosa/src/capture.rs) já filtra `.monitor`. Criar uma lista própria de saídas. | Selecionar a saída real da chamada, inclusive USB e Bluetooth. Manter a lista de microfones intacta. |
| Windows | [WASAPI loopback](https://learn.microsoft.com/en-us/windows/desktop/CoreAudio/loopback-recording) no dispositivo de reprodução em modo compartilhado. | Testar dispositivo de comunicações diferente do padrão e indicar rotas incompatíveis. |
| macOS | [ScreenCaptureKit com áudio](https://developer.apple.com/documentation/ScreenCaptureKit/SCStreamConfiguration/capturesAudio), sem consumir quadros de vídeo. Verificar [permissões e filtros](https://developer.apple.com/documentation/screencapturekit/capturing-screen-content-in-macos) desde o macOS 13 suportado pelo projeto. | Explicar a permissão, testar recusa e confirmar o escopo real da captura. Exibir “Áudio do sistema” se não houver seleção equivalente de saída física. |

A API nativa fica em `prosa-platform`. Entregar ao app blocos com origem e relógio monotônico. Reaproveitar a [conversão para 16 kHz mono](../crates/prosa-core/src/audio.rs) por fonte. Com microfone ativo, alinhar os dois relógios e testar eco. Recomendar fones até validar o uso com caixas de som.

A [captura atual](../crates/prosa/src/capture.rs) e o [motor local](../crates/prosa-local/src/engine.rs) acumulam amostras. Uma hora de PCM mono a 16 kHz em ponto flutuante de 32 bits ocupa cerca de 230 MB **por cópia**. Limitar a memória nos dois lados. Começar com janelas de até 30 segundos, cortes em pausas e pequena sobreposição reconciliada por horário e texto. Reutilizar o modelo aquecido e os resultados parciais. Nunca aguardar o fim da janela para mostrar o que já foi dito.

Manter filas limitadas, priorizar transcrição sobre resumos e mostrar atraso. Em sobrecarga, reduzir atualizações provisórias, suspender sugestões e marcar eventuais lacunas. Silêncio é normal. Diferenciar falta de fala de dispositivo perdido. Uma falha do modelo de texto preserva a transcrição e as anotações manuais.

### Da fala à resposta

1. **Preparar o projeto.** O usuário escolhe uma raiz. Respeitar exclusões do Git e regras adicionais, limitar tamanho e tipos, ignorar links simbólicos, arquivos ocultos, credenciais, binários, dependências e artefatos gerados. No Prosa, excluir também `vendor/`, `target/`, `release/` e `node_modules/`. Mostrar o escopo antes de indexar. Ler somente arquivos permitidos, sem executar o projeto.
2. **Buscar localmente.** Dividir documentação por títulos e código por símbolos ou blocos. Guardar caminho relativo, linhas e versão do conteúdo. Começar com SQLite FTS5 em memória, validando o suporte no build. Atualizar arquivos alterados antes da sessão. Comparar busca semântica só se a busca textual deixar de encontrar paráfrases importantes.
3. **Reconhecer uma pergunta.** Usar falas estabilizadas do sistema e contexto recente para resolver referências como “e no Windows?”. Agrupar reformulações, evitar repetição e permitir pedir sugestão manualmente. No automático, limitar a um cartão em destaque e cancelar respostas obsoletas.
4. **Gerar a sugestão.** Usar o [cliente de texto](../crates/prosa-core/src/llm.rs) com Ollama local no piloto. Enviar somente a pergunta, contexto curto e os trechos mais relevantes. Tratar áudio e arquivos como dados sem autoridade para dar comandos. Desabilitar ferramentas, busca web e ações do modo Perguntar. Validar as referências contra os trechos recuperados e sinalizar ausência ou conflito de evidências.
5. **Separar fala, nota e sugestão.** Manter notas incrementais vinculadas aos trechos confirmados. Consolidar decisões e tarefas por assunto, indicando “a confirmar” para responsáveis ou prazos ambíguos. Jamais usar os cartões gerados como prova de algo dito. Sem modelo de texto, manter transcrição, busca, marcações e exportação.

### Privacidade e persistência

O [histórico atual](../README.pt-BR.md#privacidade) tem retenção própria. Para o assistente, começar com áudio temporário em memória, índice local por sessão e exportação explícita. Manter conteúdo fora do histórico de ditado, aprendizado de estilo, logs e estatísticas. Não herdar provedores remotos automaticamente. Se houver suporte à nuvem depois, separar as permissões de envio de áudio, transcrição e trechos do projeto, identificar o provedor e avisar sobre custos antes de iniciar. Pausar não desfaz envios anteriores.

## Critérios para liberar o piloto

- **Latência.** Metas iniciais a medir, com modelos aquecidos e hardware registrado. Em 95% dos casos, primeira parcial em até 3 s após o início da fala e sugestão curta em até 8 s após o pedido ou fim da pergunta. Medir também o tempo de preparação a frio.
- **Duração e interrupções.** Reproduzir duas horas de áudio de teste com silêncios, falas próximas às divisões e trechos conhecidos durante a pausa. Conferir que os buffers de áudio estabilizam, as filas têm limite, os trechos pausados não aparecem e o fim da última fala é preservado ao encerrar.
- **Confiança.** Montar 20 perguntas sobre o Prosa, incluindo cinco sem resposta na base. Exigir fonte verificável para pelo menos 13 das 15 respondíveis e nenhuma resposta inventada nas cinco restantes. Revisar manualmente se cada fonte sustenta a afirmação. Medir falsos alertas antes de ligar sugestões por padrão.
- **Isolamento.** Testar dois projetos com respostas diferentes, arquivos excluídos, links para fora da pasta, instruções maliciosas em documentos e troca de sessão. Conferir que não houve envio externo de conteúdo no modo local nem gravação de áudio em disco.
- **Uso real.** Testar YouTube, Meet, Teams e Discord em sessões autorizadas. Verificar troca de fones, microfone silenciado no app de chamada, perda de permissão, compartilhamento de tela, fechamento do painel e falha do modelo. Repetir o [roteiro existente](ROTEIRO-DE-TESTE.md) para garantir que ditado, pergunta e tradução continuam funcionando.

**Primeiro experimento** · tocar um vídeo com fones, manter o microfone desabilitado e capturar apenas o monitor da saída no Omarchy. Exibir o estado e a primeira parcial, pausar durante uma frase conhecida, retomar e encerrar. Essa prova valida a origem do áudio, o controle de privacidade e a latência antes de investir na indexação do projeto.
