# 5.5 · Da parada do ditado à escrita no editor

[Metas](025-metas.md) · [Medições individuais](025-latencia.json) · [Reprodução](../../scripts/e2e-linux/README.md#latência-até-a-colagem)

**29/12/2026.** O Preciso na RTX entregou 114 de 117 ditados nas duas séries. O p95 geral caiu de 328,35 ms na [R2](#preciso-na-rtx-até-o-editor) para 269,02 ms na [R4](025-wayland.md#omarchy-com-rtx).

**28 e 29/12/2026, CPU.** O Small entregou mais frases que o Base na sessão virtual e teve metade dos erros de palavra nos casos comparáveis. A meta de p95 até 300 ms para concluir o ditado ficou fora de alcance nos dois ensaios. O teste compara dois modelos da mesma compilação. Para comparar versões, consulte o [ensaio 1.6](002-avaliacao.md).

## Resultados sob carga

| Medida | Base Q8_0 | Small Q8_0 |
| --- | ---: | ---: |
| Tentativas planejadas | 117 | 117 |
| Entregas idênticas ao histórico | 85 | 108 |
| Entregas em até 300 ms | 10 | 9 |
| Sem texto reconhecido | 30 | 9 |
| Tempo esgotado na colagem | 1 | 0 |
| Falha de foco antes de iniciar | 1 | 0 |
| Mediana contando as falhas no fim | 1.245,5 ms | 809,0 ms |
| p95 de todas as tentativas | Sem entrega no posto 112 | Sem entrega no posto 112 |
| p95 apenas das colagens concluídas | 3.245,0 ms | 3.187,7 ms |

O p95 usa o posto 112 em 117 tentativas. Uma tentativa falha ocupa uma posição depois de todos os tempos válidos. Assim, um ditado sem resposta nunca melhora o indicador. O p95 das entregas concluídas é uma medida complementar, sujeita a viés de seleção. O resultado inclui o tempo da CLI, do compositor, do editor e da escrita do arquivo. A entrada é virtual. A placa do Omarchy também foi avaliada [só no motor](021-plataformas.md#cem-medições-na-rtx-do-omarchy) e [até o GTK](#preciso-na-rtx-até-o-editor).

## Precisão e falhas

Dos 117 pares, 81 tiveram entrega em ambos, 27 somente com Small, quatro somente com Base e cinco em nenhum. O pareamento segue o identificador do áudio e a ordem da tentativa. A colagem de uma frase com grafia incorreta conta como entrega se o texto for idêntico ao produzido pelo Prosa.

Nas **116 falas iniciadas por ambos**, o Base teve 278 erros em 452 palavras (61,50%) e o Small teve 139 em 452 (30,75%). As frases totalmente corretas passaram de 24 para 54. A contagem considera o texto bruto, inclusive quando a colagem falhou. Cada transcrição vazia conta como omissão de todas as palavras. O cálculo usa a [normalização e distância de edição do item 1.6](../../scripts/avaliar-precisao.py), ignorando pontuação e caixa, preservando acentos e distinguindo algarismos de números por extenso. A falha de foco do Base corresponde a uma frase de quatro palavras. Contando essa tentativa no total individual do Small, foram 143 erros em 456 palavras (31,36%).

Na primeira rodada, a inspeção do sinal nos 13 WAVs sem transcrição do Base mostrou quadros com voz. Oito dessas entradas também ficaram sem texto no ensaio offline anterior, com outro contexto. O Prosa pode descartar uma leitura pouco confiável. O histórico não distingue a causa interna de cada resposta vazia.

## Método e limites

- Usamos o [pacote local Arch ARM](024-pacotes.md#compilações-locais-em-desenvolvimento) instalado com pacman em contêiner descartável, sem rede, sem GPU e com quatro processadores virtuais. Sway, PipeWire, GTK e o aplicativo rodaram como usuário comum. A CLI e o aplicativo da pasta de teste apontavam para os arquivos instalados. A compilação ARM usa otimização 1 e não usa LTO.
- Após conferir os hashes, o [seletor](../../scripts/e2e-linux/latencia.py) manteve os 39 originais de até cinco segundos do corpus de 1.6. São 11 amostras humanas e 28 sintéticas. Nenhum áudio com ruído adicionado ou silêncio de controle entrou no lote. Houve um aquecimento por modelo fora da contagem. A mesma entrada GTK recebeu o texto em modo literal, com idioma português, sem revisão. Cada lote teve três passagens em ordem pseudoaleatória, com semente 42.
- O Base rodou primeiro. O aplicativo encerrou antes da troca para o Small e usamos um perfil novo. A compilação x86_64 usou outros quatro processadores virtuais da mesma máquina. A carga variou entre lotes. Durante parte do segundo ciclo do Base também houve preparação de imagem e controle no Arch emulado. Houve avisos de falta de buffers no PipeWire. O resultado caracteriza o comportamento sob carga. Não permite concluir que o Small seja mais rápido nem estimar o p95 do Omarchy.
- Os controles locais da medição verificaram o limite de cinco segundos, seleção de originais, rejeição de áudio duplicado e alterado, posições de percentil e falhas. A versão final do roteiro também verifica a quantidade de colagens e reprova p95 ausente ou acima da meta. Para as duas séries, recalculamos os indicadores a partir dos registros individuais, incluindo a falha de foco anterior ao áudio. O arquivo de resultados não contém transcrições, áudio nem dados do perfil.

## Ensaio no Omarchy x86_64

Em 29/12/2026 repetimos as 39 amostras três vezes por modelo em CPU
com quatro threads, sem carga de compilação no Omarchy. O aplicativo,
o editor GTK, Sway e PipeWire 1.6.12 rodaram em contêineres x86_64 nativos
sem rede, GPU ou microfone físico. As rodadas foram sequenciais. O
[pacote avaliado](021-interrupcao.md#controle-anterior-à-correção) é o
anterior ao tratamento da interrupção. O teste de latência não induziu
interrupções. Os [registros pareados](025-omarchy.json) guardam os
tempos em nanossegundos e a contagem de erros por tentativa.

| Medida | Base Q8_0 | Small Q8_0 |
| --- | ---: | ---: |
| Entregas em 117 tentativas | 87 | 109 |
| Entregas em até 300 ms | 56 | 37 |
| Sem fala reconhecida | 30 | 8 |
| Mediana de todas as tentativas | 301,37 ms | 311,91 ms |
| Mediana apenas das entregas | 287,98 ms | 310,90 ms |
| p95 apenas das entregas | 326,48 ms | 714,29 ms |
| Erros no texto bruto em 456 palavras | 286 (62,72%) | 131 (28,73%) |
| Frases sem erros após normalização | 27 | 57 |

Para ambos, o posto 112 cai entre as falhas. Os 38 WAVs sem reconhecimento
tinham sinal. No Base, as mesmas dez amostras ficaram vazias nas três
rodadas. No Small, quatro amostras concentraram as oito falhas.
Ter sinal no áudio não determina o motivo da ausência de texto.
O Small entregou mais frases e errou menos palavras. O Base concluiu mais
colagens dentro de 300 ms. A comparação separa os modelos na mesma
compilação e não mede ganho entre versões nem o uso da RTX.

## Controle de releitura de frases curtas

Para investigar as respostas vazias sem mudar o aplicativo, no Mac M2
comparamos uma leitura de cada WAV original com a releitura que usa a
janela completa do Whisper. Usamos o [avaliador](../../crates/prosa-local/examples/avaliar.rs)
em uma cópia temporária com `Engine::recognize`, alternando apenas o argumento
`full_window`. Mesmos 39 arquivos com SHA-256 verificado, 152 palavras,
CPU, português e sem dicas. Os controles de silêncio de 0,5, 2 e 5 s ficaram
vazios em todos os modos. As medianas incluem apenas transcrição do arquivo
inteiro depois do aquecimento.

| Modelo e leitura | Sem texto | Frases sem erros | Erros em palavras | Mediana |
| --- | ---: | ---: | ---: | ---: |
| Base normal | 9 | 10 | 87 | 53 ms |
| Base com janela completa | 5 | 13 | 86 | 247 ms |
| Small normal | 2 | 19 | 41 | 151 ms |
| Small com janela completa | 3 | 17 | 48 | 845 ms |

Em uma simulação que preserva a primeira leitura e tenta de novo apenas
quando ela fica vazia, o Base passou de 87 para 85 erros. Quatro frases
antes vazias passaram a ter texto, todas com erros. O Small continuou com
41 erros e duas frases vazias. Mantivemos a escolha manual de reler.
A [investigação das omissões](025-omissoes.md) localizou o descarte no
filtro de silêncio na CPU do Mac. A captura em tempo real do Omarchy
precisa de verificação própria.

## Repetição no Omarchy com a correção de captura

Na [segunda compilação](021-interrupcao.md) usamos a mesma imagem,
editor, entrada virtual, modelos, áudios, ordem, quatro threads e CPU.
O Small terminou depois do Base em cada rodada. Foram 234 tentativas
por compilação. Os registros [anteriores](025-omarchy.json) e [corrigidos](025-omarchy-r2.json)
incluem as falhas no cálculo e preservam a ordem das tentativas.

| Medida | Base anterior | Base corrigido | Small anterior | Small corrigido |
| --- | ---: | ---: | ---: | ---: |
| Entregas de 117 | 87 | 87 | 109 | 107 |
| Entregas em até 300 ms | 56 | 61 | 37 | 42 |
| Sem texto | 30 | 30 | 8 | 10 |
| Mediana geral em ms | 301,37 | 298,53 | 311,91 | 308,38 |
| p95 apenas das entregas em ms | 326,48 | 327,44 | 714,29 | 1.032,83 |
| Erros em 456 palavras | 286 | 283 | 131 | 142 |
| Taxa de erro por palavra | 62,72% | 62,06% | 28,73% | 31,14% |
| Frases sem erros | 27 | 27 | 57 | 53 |

Nenhuma série obteve as 112 entregas necessárias para medir o p95 geral.
As duas execuções corrigidas encerraram com código 1, conforme o critério
do roteiro. Os 40 áudios sem texto tinham sinal e o histórico indicou
ausência de fala. As mesmas dez gravações ficaram vazias nas três rodadas
do Base em ambas as compilações. No Small, isso ocorreu com `Joana-13`
e `cv9504`. Na compilação corrigida o Small também deixou de entregar
`cv9353` na primeira rodada e `Joana-11` na segunda, entregues no controle.

Nos pares em que ambos os pacotes entregaram, a variação mediana foi de
+0,41 ms para o Base e de −3,23 ms para o Small. Não houve interrupção
induzida aqui. O teste não permite atribuir as duas perdas do Small à
correção nem comprova melhora geral de velocidade ou de precisão.
A correção tem um efeito demonstrado no [teste específico de interrupção](021-interrupcao.md#omarchy-nativo).

## Preciso na RTX até o editor

Em 29/12/2026, o [pacote x86_64 corrigido da R2](021-interrupcao.md#omarchy-nativo)
entregou **114 de 117** ditados no GTK. O p95 geral de **328,35 ms** excedeu
o limite em 28,35 ms. Foram 72 entregas dentro de 300 ms e seriam necessárias
112. Entre as 72, **39** tiveram também zero erros no texto bruto.

| Indicador | Preciso Q8_0 |
| --- | ---: |
| Entregas idênticas ao histórico | 114 de 117 |
| Até 300 ms nas rodadas 1, 2 e 3 | 24, 26 e 22 de 39 |
| Mediana geral | 295,85 ms |
| p95 geral, posto 112 | 328,35 ms |
| p95 só das entregas, posto 109 | 326,03 ms |
| Máximo entregue | 337,73 ms |
| Erros de palavra, incluindo omissões | 123 de 456 (26,97%) |
| Frases com zero erros de palavra | 63 de 117 |

### Condições e falhas

- Omarchy x86_64 com RTX 5070 Laptop e quatro threads. O log do Whisper
  confirmou Vulkan0 e 873,55 MB do modelo Large V3 Turbo Q8_0 na GPU.
  A RTX foi a única GPU visível no ambiente isolado. O Sway usou Pixman.
  Usamos Bubblewrap com PipeWire 1.6.12, teclado e entrada de áudio virtuais,
  sem rede externa nem acesso ao perfil, display ou microfone pessoais.
- Português, modo literal, sem dicas. O aquecimento de 1.981 ms ficou
  fora da série. Usamos os mesmos 39 originais, na mesma ordem das três
  rodadas de CPU. O teste retornou código 1. A série contém todas as falhas.
- A gravação pública `cv9353` ficou sem texto nas três rodadas. Cada captura
  tinha sinal e 1,90 s. O histórico registrou “Não ouvi nenhuma fala”.
  As seis palavras por tentativa somam 18 omissões. O log registrou dois
  avisos `whisper_encode: failed to eval`. Pela posição no log, eles parecem
  acompanhar duas entregas concluídas. As mensagens não identificam a
  tentativa. A causa das três omissões permanece em aberto.
- O [teste anterior de 100 transcrições](021-plataformas.md#cem-medições-na-rtx-do-omarchy)
  usou só duas frases e terminou no motor. A diferença entre os dois p95
  não estima quanto tempo a colagem consome.

### Chegada ao destino

A partir desta série, usamos o mesmo relógio monotônico antes de invocar
a CLI e na entrada de `Gtk.Entry::changed`. A marca precisa corresponder
ao SHA-256 de todo o conteúdo do campo. A leitura e a gravação do arquivo
de controle ocorrem após a marca. O evento mede a mudança do texto e não
garante que os pixels já tenham sido exibidos. As séries em CPU usaram
o horário de modificação do arquivo e outro ambiente de execução.

No Arch x86_64 emulado no Mac testamos também o caminho de erro com o
pacote real. Uma primeira colagem produziu uma marca válida. Na segunda
corrompemos a marca após a edição. O roteiro recusou o tempo e preservou
o texto bruto. Repetimos o par com o mesmo resultado. Esse ajuste no
registro de falhas foi feito depois de enviar os scripts ao Omarchy.
Na série RTX não houve falhas de marca.

Rodamos o [verificador](../../scripts/e2e-linux/verificar_omarchy.py)
no Omarchy contra o pacote, o manifesto e os três JSONL originais da
compilação corrigida. Os hashes, a ordem e as 351 tentativas conferiram,
incluindo o recálculo dos erros a partir do texto bruto. As medianas usam
o posto arredondado para cima. Considerando somente as 114 entregas da
RTX, a mediana é a 57ª observação, 292,06 ms. A mediana geral usa o
posto 59 de 117. O verificador também passou nos controles de perda,
duplicação, troca de ordem, alteração do texto e inconsistência de tempo.

### Precisão por tipo de gravação

Erros sobre o número de palavras ditadas, com as três passagens incluídas.
A contagem de erros por áudio do Preciso foi a mesma em todas as passagens.
Os 117 ditados representam 39 áudios distintos.

| Grupo | Base em CPU | Small em CPU | Preciso na RTX |
| --- | ---: | ---: | ---: |
| 11 falas humanas | 88/180 | 62/180 | 54/180 |
| 12 frases sintéticas com nomes | 114/156 | 24/156 | 27/156 |
| 8 frases sintéticas com termos técnicos | 66/78 | 47/78 | 39/78 |
| 8 respostas sintéticas curtas | 15/42 | 9/42 | 3/42 |
| Entregas em até 300 ms com zero erros no bruto | 22/117 | 22/117 | 39/117 |

O Preciso teve menos erros no conjunto. O Small teve três erros a menos
nas frases com nomes. A tabela mede frases inteiras, inclusive palavras
fora dos nomes e termos técnicos. Mudaram juntos modelo, dispositivo,
ambiente e relógio. Não é uma estimativa isolada de ganho por GPU ou de
melhora entre versões.

[Registros da RTX](025-omarchy-rtx.json) · [Registros da CPU](025-omarchy-r2.json) · [Como conferir](../../scripts/e2e-linux/README.md#conferir-a-série-do-omarchy)
