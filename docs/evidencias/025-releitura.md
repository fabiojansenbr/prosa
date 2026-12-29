# 5.5 · Releitura seletiva de códigos na R6

[Plano](../PRD-evolucao-do-prosa.md) · [Ensaio original da R5](025-codigos.md) · [Resultados da R6](025-releitura.json) · [Transcrições da R6](../../crates/prosa-core/tests/codigos-sinteticos-r6.jsonl)

## Quando o motor relê

A primeira leitura às vezes transforma “código 0603” em “código 0603. Código 0603.”.
Quem dita também pode repetir o código de propósito. Por isso, o [motor local](../../crates/prosa-local/src/decode.rs)
consulta o áudio antes de reduzir o número de ocorrências.

- O trecho precisa conter apenas a palavra “código” seguida de quatro a seis
  algarismos, com a mesma sequência aparecendo pelo menos duas vezes. Pontos
  e vírgulas ao fim dos números são aceitos. Trocas de dígitos, sinais, quebras
  de linha ou outras palavras impedem essa tentativa.
- No Preciso, se não houver texto anterior no contexto e a estimativa de tempo
  couber no perfil, a segunda leitura usa a janela completa, sem as dicas
  do dicionário nem a transcrição provisória. Isso ocupa o lugar da tentativa
  opcional com janela maior. A operação continua sujeita a cancelamento.
- A nova leitura só substitui a anterior se reconhecer o mesmo idioma e os
  mesmos dígitos, inclusive os zeros iniciais, com menos ocorrências e pelo
  menos uma. Uma segunda leitura suspeita ou classificada como silêncio
  mantém a primeira. A opção manual **Repetir** continua disponível.

## Arquivos inteiros

Os dois ensaios usam o mesmo modelo Preciso (Whisper Large V3 Turbo Q8_0)
em Metal no Apple M2, idioma português, sem dicas nem **Repetir** manual.
Avaliamos o texto bruto antes da revisão e da colagem. Os áudios são
sintéticos. Não extrapole os resultados para voz real, contas, datas ou preços.

| Mesmos áudios nas duas versões | R5 | R6 |
| --- | ---: | ---: |
| Códigos iniciados por zero | 478/500 | 492/500 |
| Outros códigos | 460/500 | 468/500 |
| Total no formato esperado | 938/1.000 | 960/1.000 |

A R6 corrigiu as 22 duplicações. Os outros 978 textos ficaram idênticos.
O ganho de 2,2 pontos percentuais ainda deixa a medição 35 acertos abaixo
da meta de 995. Restaram 16 sequências de dígitos divergentes, 10 respostas
em outro formato, oito perdas de um dígito repetido e seis listas de dígitos.
As categorias seguem o [mesmo critério da R5](025-codigos.md).

Em outro conjunto com 137 áudios, as duas versões produziram os mesmos
137 textos, inclusive 21 respostas vazias. Isso mede a estabilidade das
saídas. Não significa que as 137 respostas estavam corretas.

## Repetições de propósito e códigos diferentes

Para cada um dos 22 códigos duplicados na R5, lemos o áudio original e um
controle com duas cópias do áudio separadas por 160 ms de silêncio. A R6
acertou 22/22 originais e 22/22 controles. A R5 havia acertado 0/22 e 6/22
respectivamente. Esses casos foram escolhidos após observar o erro. Os 22
originais também estão no lote de mil e não contam como amostras novas.

Os [64 controles independentes](025-controles-codigos.json) usam 32 outros
códigos com quatro, cinco ou seis algarismos. Cada arquivo foi sintetizado
em uma única fala. Aqui contamos os grupos de algarismos na ordem, grafia
e quantidade esperadas, inclusive zeros. Esse critério ignora as palavras
e difere do usado no lote de mil.

| Conteúdo | R5 | R6 |
| --- | ---: | ---: |
| Código único | 16/16 | 16/16 |
| Mesmo código duas vezes | 6/16 | 14/16 |
| Dois códigos diferentes | 13/16 | 13/16 |
| Código repetido dentro de uma frase | 16/16 | 16/16 |
| Total | 51/64 | 59/64 |

Nas oito repetições rápidas, o número de acertos subiu de zero para seis.
Nenhuma repetição falada virou uma ocorrência única nesse conjunto.
Dois casos rápidos ainda erraram os dígitos. Em outros três, o último de
dois códigos diferentes apareceu mais de uma vez. Os 48 textos fora do grupo
“Mesmo código duas vezes” ficaram idênticos. Dentro desse grupo, quatro
saídas mudaram somente em caixa ou pontuação. Ao exigir também todas as
palavras, ignorando caixa e pontuação, os acertos passaram de 47 para 55.

## Ditado simulado em tempo real

O exemplo [medir](../../crates/prosa-local/examples/medir.rs) removeu o
silêncio final e alimentou o motor em blocos de 20 ms no perfil Equilibrado.
Depois da fala, simulou 150 ms de espera. O relógio da tabela começa ao
pedir o fim e para na resposta do motor. Nenhum editor, microfone ou atalho
participou. Usamos os mesmos 22 pares, divididos em duas metades de 11.
Rodamos R5 e R6 na primeira metade e invertemos a ordem na segunda, sem
outros lotes de transcrição em Metal. Havia compilações concorrentes.
A referência exige “código” e a sequência exata uma ou duas vezes, ignorando
caixa e pontuação. O p95 usa o posto 21 de 22 em cada grupo.

| Ocorrências reais | Versão | Acertos | Mediana | p95 |
| --- | --- | ---: | ---: | ---: |
| Uma | R5 | 15/22 | 181 ms | 720 ms |
| Uma | R6 | 22/22 | 697 ms | 1.398 ms |
| Duas | R5 | 8/22 | 207 ms | 767 ms |
| Duas | R6 | 20/22 | 1.483 ms | 1.519 ms |

A R6 corrigiu 19 casos sem perder um acerto anterior. Nos dois erros,
`0906` e `0003` saíram três vezes em vez de duas. A releitura completa
aumentou a espera nos casos selecionados. Esses tempos não estimam o
custo em frases comuns. O tamanho da janela e o trabalho adiantado
durante a fala também podem mudar o texto em relação à leitura do WAV inteiro.

O limite do perfil usa o tempo **estimado** antes de iniciar o trabalho extra.
Ele não interrompe uma leitura já iniciada. Sob carga alta, o motor pode
pular a conferência. Em um teste preliminar concorrente, `0603` saiu duas
vezes quando dito uma e três quando dito duas. Esse teste de configuração
ficou fora da tabela. Nas 44 medições da R6, os dois casos de `0603` passaram.

## Omarchy com RTX 5070 Laptop

Testamos o [exemplo de avaliação](../../crates/prosa-local/examples/avaliar.rs)
com Vulkan, o mesmo modelo Preciso e 39 trechos de fala em português. O
dispositivo confirmado foi a RTX, sem troca para CPU. A lista de textos
foi idêntica em cinco execuções. Em cada uma, 20 de 39 frases saíram exatas,
com 41 erros em 152 palavras e duas respostas vazias (36 e 38). Esses áudios
não exercitam a duplicação de códigos. O teste mede o motor com arquivos
inteiros, sem microfone e sem colagem.

Antes da correção de encerramento, os cinco processos emitiram todas as linhas, mas os lotes 1, 4 e 5 encerraram
com SIGSEGV. Contamos somente dois lotes como execuções bem-sucedidas.
Um avaliador adaptado já tinha apresentado falhas semelhantes com e sem a
mudança de códigos. O teste com o exemplo oficial foi compilado com Cargo em
modo de produção. Não usamos os tempos desse teste para validar o p95.
Os [tempos até o editor](025-wayland.md) continuam sendo os da R4.

O arquivo de dependências do ensaio no Omarchy difere dos fontes empacotados nas entradas de
`libc` do aplicativo e na origem de `pulseaudio`. Elas não fazem parte da
compilação do exemplo de `prosa-local`.

| Item | SHA-256 |
| --- | --- |
| `examples/avaliar.rs` | `763237dc29e799b5e9b52abe5e221dd1ecab31d7f719644ca58aa2065e7685c8` |
| `Cargo.lock` do ensaio | `e5ba571760a90e167f129776a8f72f1f40c050ca2622daa190901cb65a0bbf48` |
| Avaliador antes da correção | `4bb518d65e56aee1f420c7892daa24aa1e064cb4cf87888bebffb033b56c5622` |
| 39 textos na ordem do lote, JSON compacto em UTF-8 | `6d8d21fb466fe4f45b0c24d8cfc5be5956bbeba3b7c5a47066cc2b55d343f157` |

### Correção do encerramento

A pilha capturada na falha mostrou que a thread do motor já havia terminado.
Uma thread do driver ainda trabalhava enquanto a principal desmontava as
bibliotecas NVIDIA. O tipo de memória e o buffer de transferência retinham
o dispositivo Vulkan. No Linux, a [ponte](../../crates/prosa-local/native/shim.cpp)
agora impede novas operações e aguarda a liberação dos modelos. Se não há
operações pendentes, a [rotina do Vulkan](../../crates/prosa-local/vendor/whisper.cpp/ggml/src/ggml-vulkan/ggml-vulkan.cpp)
confere os consumidores restantes, aguarda a fila e desfaz as referências
ao dispositivo. Isso só ocorre no encerramento do processo. A espera na
fila não tem prazo próprio e um travamento do driver ainda pode afetar o app.

No mesmo Omarchy, o avaliador corrigido encerrou normalmente em **12 de 12
processos**, com 39 resultados por execução. Os 468 textos, inclusive os
vazios, corresponderam aos dos lotes anteriores. O SHA-256 do novo avaliador
é `14610bfa85942f1b8c467b5db80c9165a1df23257589ad74ad86e5b93115c875`.
Também passaram os dois testes de encerramento com o Small, tanto na RTX
quanto na Intel integrada. Um pede saída em diferentes momentos do uso do
motor. O outro mantém o emissor de áudio ativo. A suíte padrão do motor no
Omarchy aprovou 56 testes e ignorou 19. A amostra não exclui outras falhas
intermitentes.

Para testar outros lotes, use a [verificação de saída](../../scripts/ensaio-saida-vulkan.py).
Ela encerra com erro se o processo falhar depois de imprimir o último texto,
se o tempo se esgotar, se arquivos faltarem ou mudarem de ordem ou se houver
diferenças de dispositivo ou de texto entre as rodadas. O resultado impresso
inclui o número da rodada, a quantidade de arquivos, a placa e o hash dos textos.

```sh
cargo build --locked --release -p prosa-local --example avaliar
python3 -B scripts/ensaio-saida-vulkan.py --rodadas 12 \
  target/release/examples/avaliar "$modelo" "$pasta"/*.wav
```

Em dez processos adicionais, carregamos o Small em CPU, fechamos o motor,
abrimos em Vulkan na RTX e transcrevemos um WAV. Cinco retornos normais
preservaram o código 0. Cinco pedidos explícitos de saída com o motor ativo
preservaram o código 37. Os dez textos foram idênticos e não houve troca para CPU.

O verificador autônomo repetiu outros três lotes completos na RTX com
código de saída 0 e o mesmo hash dos textos. Ao todo, 15 processos corrigidos
de 39 arquivos encerraram normalmente. Em testes isolados com um avaliador
simulado, o verificador aceitou a referência e recusou sete situações de erro,
inclusive saída 139 depois da última linha.

## Pacotes e regressões

- No Mac, 58 testes da biblioteca local e 15 de integração com modelo
  passaram. Usamos o Small Q8_0 nas provas que exigem o modelo. O teste
  de download pela internet ficou fora da execução offline. Os quatro
  testes do exemplo de avaliação também passaram.
- O [filtro de revisão numérica](../../crates/prosa-core/tests/precisao_numerica.rs)
  aceitou os textos intactos e rejeitou as alterações nos mil registros de
  cada versão, em Leve e Completa. São alterações controladas no texto
  transcrito, sem chamada externa de IA.
- Os pacotes de desenvolvimento Mac para Apple Silicon e Intel passaram
  na troca e reversão com um perfil sintético. O teste Intel usou Rosetta.
  Os DMGs, as assinaturas locais e os arquivos extraídos foram conferidos.
  O código de encerramento do Linux foi integrado depois dessa compilação.
  Vulkan estava desativado e o pré-processamento da ponte em C++ foi idêntico
  antes e depois nas duas arquiteturas.
- No [ensaio dos pacotes Arch](025-pacotes-r6.json), passaram 526 testes
  no ARM e 525 no x86_64 emulado. As duas configurações ignoraram 56
  testes cada. No x86_64 ficou de fora `linux::tests::missing_programs_are_named`
  pela [limitação da emulação](024-arch-local.md). Conferimos nos objetos
  nativos a definição da função de encerramento Vulkan e a chamada na ponte.
- O primeiro ensaio de instalação ARM não tinha duas dependências no cache.
  Após conferir os arquivos e completar o cache, a instalação passou. No
  x86_64, o ciclo local de instalação, atualização, recusas e reversão passou.
  No ARM passaram também 11 testes de sessão, cinco controles de teclado e
  colagem e dois testes com Zenity, incluindo bloqueio de campo de senha.
- Os pacotes concluíram 43 de 43 casos com áudio virtual. Foram 12 com
  PipeWire no ARM, 19 com PipeWire no x86_64 e 12 com PulseAudio no x86_64.
  Nas três interrupções induzidas, a captura foi retomada e a colagem
  correspondeu ao texto entregue. Esses casos verificam o fluxo de entrega.
  A precisão das palavras é medida nos ensaios de reconhecimento.
- O hash `sha256_fontes_compilacao` identifica a cópia usada pelos builds
  Linux antes de incluir os relatórios, novos testes e scripts de verificação.
  O arquivo de fontes do ZIP contém também esses itens. A verificação final
  compara os arquivos de produção individualmente.

## Como conferir

Na raiz do projeto, execute os testes de registros e do filtro de revisão.

```sh
python3 -B scripts/avaliar-codigos.py teste
cargo test --locked -p prosa-core --test precisao_numerica
```

Para transcrever os mil arquivos, use o [roteiro de síntese](025-codigos.md#reprodução)
com o código da R6. O arquivo de evidência registra hashes do modelo,
avaliador, lista dos hashes individuais dos WAVs e lista de textos na ordem do
manifesto. Para os controles adicionais, o JSON registra, por arquivo, a fala
por extenso, a voz e o ritmo do comando `say`. Use PCM de 16 bits, mono, a
16 kHz e o mesmo avaliador sem dicas. A versão das vozes pode alterar os WAVs.

Para medir o fluxo, use os 22 códigos da lista de [referências](025-repetir.json).
Copie apenas os dados PCM de cada WAV para um arquivo WAV de cabeçalho simples
de 44 bytes. Para cada par, crie outro WAV com o mesmo PCM, 2.560 amostras
zeradas e o PCM outra vez. Execute na ordem dos códigos, alternando o original
e seu controle. O exemplo aceita mais de um arquivo antes das opções.

```sh
cargo build --locked --release -p prosa-local --example medir
target/release/examples/medir "$modelo" "$original" "$controle" \
  --idioma pt --aparelho 'metal:Apple M2' --soltar 150 --json medidas.jsonl
```
