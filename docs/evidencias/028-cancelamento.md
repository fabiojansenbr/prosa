# R10 · Cancelamento do motor e última fala do microfone

29/12/2026 · [Plano](../PRD-evolucao-do-prosa.md) · [Matriz](021-plataformas.md) · [Rodada anterior](027-editores.md)

## Efeitos para quem usa o Prosa

- **Falha depois de um cancelamento** → o motor avisa o Prosa de que o cálculo falhou. A recuperação do dispositivo pode entrar em ação.
- **Preparação do áudio** → o motor calcula o espectrograma diretamente. O diagnóstico detalhado deixa de acusar uma interrupção nessa passagem.
- **Microfone desligado no meio da reunião** → o Assistente conclui a fala já recebida e mantém o áudio do sistema. Quem habilitou a gravação também tem o lote parcial encaminhado para o arquivo.
- **Bandeja no Linux** → o ensaio identifica quando um aviso de escala vem do ambiente gráfico. Não há alteração no ícone da bandeja.

## Como distinguimos a falha de um cancelamento

Na R9, a [ponte nativa](../../crates/prosa-local/native/shim.cpp) preparava um espectrograma com uma transcrição interrompida de propósito antes da codificação. Com o diagnóstico ligado, a biblioteca registrava `encoder_begin_callback returned false`. A codificação seguinte também podia parar quando mais áudio tornava inútil uma hipótese provisória. O log `whisper_encode: failed to eval` aparecia tanto em desistências quanto em falhas.

Encontramos um problema separado no [codificador](../../crates/prosa-local/vendor/whisper.cpp/src/whisper.cpp). A marca de cancelamento só era zerada depois de preparar os grafos de cálculo. Uma falha anterior a esse ponto podia herdar a marca da chamada precedente. Agora o motor limpa a marca antes da primeira alocação. Quando uma leitura deixa de ser necessária, a ponte devolve o código próprio de interrupção. Uma falha real continua emitindo diagnóstico.

Executamos o [mesmo teste de regressão](../../scripts/testes-motor/README.md) em cópias temporárias dos fontes da R9 e da R10. A injeção de falha de alocação existe só na cópia do teste. Em cada execução, um único modelo Small Q8_0 ficou aberto na CPU do Apple M2 durante as três chamadas.

| Passo | Consultas ao pedido de parada | R9 | R10 |
| --- | ---: | --- | --- |
| Cancelar a leitura | 1 | 1, interrompida | 1, interrompida |
| Simular falha antes de consultar o pedido | 0 | 1, classificação incorreta | −1, falha |
| Codificar normalmente | 5 | 0, concluída | 0, concluída |

Na R9 houve três mensagens de interrupção antes da codificação e duas mensagens de falha de cálculo. Na R10 houve apenas o diagnóstico da falha injetada. Isso demonstra que a falha **podia** ser confundida com um cancelamento. Não permite atribuir retroativamente cada aviso dos testes do Writer a uma causa específica.

No Mac, o [conjunto de testes com modelo](../../crates/prosa-local/tests/modelo.rs) passou em três verificações na CPU e duas com GPU automática, com o diagnóstico ligado. Cobrimos cancelamento seguido de novo ditado, encerramento com emissor de áudio aberto, igualdade entre arquivo e fluxo, retorno à CPU após falha simulada e nova tentativa de usar Metal.

## Texto antes e depois da mudança

No Apple M2, com o idioma português e a CPU, conferimos os hashes dos [105 áudios](002-avaliacao.md) e comparamos o texto integral de cada transcrição. Base e Small Q8_0 foram comparados separadamente com os respectivos controles.

| Vocabulário | Controle | Base sem mudanças | Small sem mudanças |
| --- | --- | ---: | ---: |
| Dez termos de [avaliação](../../scripts/avaliar-precisao.py) | Resultados guardados da 0.3.1 | 105/105 | 105/105 |
| Sem termos adicionais | Executável de avaliação anterior à alteração, sem revisão de origem confirmada | 105/105 | 105/105 |

São 420 comparações sobre os mesmos 105 áudios. Erros já presentes no controle também contam como texto idêntico. Os [resultados](028-cancelamento.json) incluem o SHA-256 de cada sequência de textos em UTF-8, com uma quebra de linha LF após cada texto.

## Última resposta ao desligar o microfone

Antes da correção, desligar o microfone interrompia a entrada. A janela de transcrição do microfone podia continuar aguardando mais áudio até uma pausa ou o fim da reunião. O controle com uma resposta de 250 ms reproduziu a espera indevida.

A [captura](../../crates/prosa/src/assistant/mod.rs) agora envia um marcador na ordem dos blocos aceitos pela fila de transcrição. Se a fila estiver cheia, a captura tenta enviar o marcador na rodada seguinte. A [transcrição](../../crates/prosa/src/assistant/transcribe.rs) conclui o áudio pendente do filtro de eco e fecha a janela do microfone. O canal do sistema continua na mesma janela. A gravação opcional encaminha o lote parcial do microfone uma vez. O ensaio de transcrição usa amostras sintéticas e verifica a entrega dos trechos ao reconhecedor. Ele não mede a exatidão das palavras reconhecidas nem o corte acústico.

- [x] Cinco blocos de 800 amostras a 16 kHz → o último trecho de 4.000 amostras ficou disponível antes do próximo bloco da saída.
- [x] Desligamento entre blocos da saída → o trecho de 8.000 amostras do sistema permaneceu inteiro. O microfone não voltou a aceitar áudio tardio.
- [x] Descarte com o marcador na fila → nenhuma fala foi confirmada.
- [x] Fila cheia → a captura voltou a tentar o envio assim que houve espaço. A fila recebeu o marcador uma única vez.
- [x] Referência 50 ms atrasada → as primeiras 4.000 amostras da resposta ficaram idênticas. Nas 800 seguintes, com apenas eco simulado de 5 ms de atraso, a amplitude absoluta ficou abaixo de 0,001. As 8.000 amostras da saída ficaram intactas.
- [ ] Repetir com dispositivos físicos, voz, eco de alto-falante e reprodução da gravação.

O microfone é fechado imediatamente. Antes de enviar o marcador, a captura reserva os mesmos 80 ms do filtro para que o áudio de referência do sistema chegue. O envio ocorre numa rodada da captura, que roda a cada 50 ms enquanto há tempo disponível. Se faltar espaço, o marcador ganha prioridade na próxima rodada. O teste com a referência atrasada falhou quando antecipamos o marcador de propósito.

Também executamos [a avaliação do filtro](../../scripts/eco/avaliar-eco.py) isoladamente nas duas revisões. Usamos os 20 arquivos de fala verificados pelo roteiro, nos recortes central e antecipado, com e sem `--reserva`. As saídas PCM coincidiram nos 1.400 casos. Conferimos também as linhas do CSV, excluindo apenas a coluna de duração `ns` e normalizando as quebras de linha para LF. Em 753 dos 760 casos sem eco, o filtro preservou o sinal original. As mesmas sete exceções ocorreram nas duas revisões. As [limitações da supressão de eco](017-eco.md) continuam relevantes.

## Aviso do GTK na sessão de teste

Em Sway virtual no Linux x86_64 emulado, observamos a pilha do aviso de `gtk_widget_get_scale_factor` em uma cópia de teste da R9. Os dois caminhos passaram por GTK 3 e pela biblioteca da bandeja Ayatana. Um processo mínimo sem Prosa que ativou e desativou a bandeja reproduziu os dois avisos sem observador D-Bus. Com observador, houve um registro e nenhum aviso de escala. O controle com apenas `Gtk.StatusIcon` reproduziu um aviso.

O [ensaio automatizado da bandeja](../../scripts/e2e-linux/README.md#registro-da-bandeja-no-wayland) compara as duas condições no pacote, sem abrir um modelo. Verifica que o pedido de registro veio do processo do aplicativo. Não exige que uma biblioteca futura continue emitindo o aviso sem observador. A mensagem de depreciação da Ayatana é independente. A exibição do ícone e o clique na sessão pessoal ainda não foram validados.

## Verificação dos pacotes de desenvolvimento

Os dois pacotes Arch foram compilados separadamente. A suíte do `makepkg` passou em 535 testes em **cada arquitetura**, sem falha e com 57 testes ignorados por padrão. Há casos em comum entre as suítes e os ensaios adicionais. Por isso, as contagens abaixo não devem ser somadas como se fossem testes independentes.

- **Omarchy x86_64**. Na CPU, a sequência cancelamento, falha simulada e retomada devolveu 1, −1 e 0. Em Vulkan, as duas verificações com modelo passaram nas quatro combinações de GPU e modelo. Usamos Intel integrada e RTX 5070 Laptop com Small e Turbo Q8_0. Os oito resultados cobrem cancelamento seguido de novo ditado e igualdade entre transcrição integral e em fluxo. Os testes do motor usaram os mesmos fontes nativos da compilação final. No aplicativo final, conferimos os cinco testes de término do microfone, incluindo a fila cheia e a referência atrasada.
- **Arch x86_64 emulado**. Conferimos a soma do pacote recebido, os metadados e as somas internas. Entre os arquivos instalados em `usr`, só o executável do aplicativo mudou em relação à R9. O [ciclo descartável](024-arch-local.md) passou em instalação limpa, atualização, recusas de troca entre versões iguais e reversão. A compilação local continua identificada como 0.3.1-1.
- **Arch ARM em máquina virtual**. Os 34 itens do pacote estavam presentes após a instalação. Passaram os 11 casos essenciais e a simulação de uma leitura interrompida por sinal. O perfil Base ainda escreveu “cicilha” para “Sicília” num controle de ditado. Os testes do motor em CPU com Small confirmaram retomada e igualdade entre arquivo e fluxo, sem os dois avisos do Whisper com o diagnóstico ativo.
- **Mac com chip Apple**. Passaram os 183 testes padrão do aplicativo e dois opcionais de CPU com Small. O teste que usa o cofre do sistema ficou de fora. No conjunto isolado da [janela e do filtro](017-eco.md), passaram todos os 28 testes, inclusive a simulação de duas horas. Os 14 casos do filtro também passaram em modo de depuração com Clippy.
- **Verificações estáticas**. Passaram a conferência de licenças, a formatação Rust, a verificação de espaços no diff, a sintaxe dos roteiros de sessão, o ShellCheck e 30 testes Python.
- **DMGs para Apple Silicon e Intel**. O [ensaio dos pacotes](024-pacotes.md) verificou as versões publicadas 0.3.0 e 0.3.1 e a restauração em diretórios temporários. Em seguida, instalou cada DMG local, comparou seu conteúdo com a compilação, abriu o executável para conferir a versão e restaurou a cópia anterior. Conferimos as duas arquiteturas, as assinaturas ad hoc, as imagens de disco e o conteúdo dos arquivos de troca manual. O Mac Intel foi testado via Rosetta no M2. Os pacotes locais não têm assinatura de distribuição nem notarização.

### Edição e captura no Omarchy

O pacote x86_64 passou em **31 de 31 casos** em sessões privadas do Sway com teclado e áudio virtuais. Conferimos as somas dos executáveis e dos registros, o histórico dos cinco comandos do Writer e o texto dos seis documentos FODT. As respostas locais não fizeram pedidos ao serviço de teste de IA.

| Grupo | Casos | Resultado observado |
| --- | ---: | --- |
| Bandeja | 2 | Dois avisos de escala sem observador, nenhum com o serviço ativo e um registro do aplicativo |
| Proteção | 4 | F8 e desfazer funcionaram no campo normal. As duas tentativas em senha não alteraram o campo. O controle detectou uma alteração voluntária. |
| Comandos | 7 | Edição, desfazer, mudança de seleção, janela e campo, atalho de terminal recusado e expansão em campo de texto |
| Essenciais | 11 | Ditado, foco, atalhos, cancelamento, silêncio, ruído, fim da fala, restauração e CPU sem placa |
| Interrupção | 1 | A captura retomou após uma interrupção simulada da leitura |
| Writer | 6 | A edição produziu “Vou amanhã”. Desfazer restaurou “Vou hoje”. A troca de seleção ou janela preservou o original. O atalho inseriu “Assinatura confirmada” e um Ctrl+Z restaurou “Vou hoje”. |

Com `PROSA_WHISPER_LOG=1`, o registro do Writer mostrou a abertura do motor, **zero** mensagens de `encoder_begin_callback` e **zero** mensagens de `failed to eval`. Os dois avisos de escala do GTK continuaram no Writer sem observador. A [rodada da R9](027-editores.md) documenta o controle anterior.

A validação por software não substitui o microfone físico, duas fontes reais no Mac com permissão de captura, eco em uma sala ou o ciclo nativo do aplicativo no Windows. A entrega inclui apenas o [diagnóstico de edição do Windows](021-editor-windows.md) compilado para x64. Ainda faltam as verificações em sessões de uso real e nos pacotes finais de distribuição. As [metas do piloto](025-metas.md) seguem abertas.
