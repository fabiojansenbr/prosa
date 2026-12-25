# Ditado com o Whisper dentro do Prosa

25/12/2026, Arch Linux ARM aarch64 em Docker, Sway sem tela, PipeWire 1.6.12,
base-q8_0 em português, CPU. A VM é compartilhada. O contêiner tinha 4 CPUs e
7 GiB. O build usou três tarefas, prioridade 15, perfil release sem LTO,
opt-level 1 no Rust e Release no whisper.cpp. Sem GPU e sem rede durante o teste.

Para repetir, veja [o roteiro](../../../scripts/e2e-linux/README.md).
Os arquivos resultados.jsonl preservam as tentativas, inclusive erros do roteiro.
A carga é a média da VM em 1, 5 e 15 minutos, arredondada. Para os ditados
longos e de memória, ficam a contagem de caracteres e a comparação com o
histórico em vez do texto. O nome do áudio e o PID foram omitidos.

## 0961135

| Fala | WER foot | Soltar até colar | WER GTK 4 | Soltar até colar |
| --- | ---: | ---: | ---: | ---: |
| 2,42 s | 66,7% | 1178 ms | 66,7% | 1321 ms |
| 9,60 s | 20,0% | 669 ms | 20,0% | 623 ms |
| 28,68 s | 16,7% | 1518 ms | 20,0% | 580 ms |
| 119,52 s | 11,6% | 482 ms | 12,1% | 629 ms |

O texto chegou aos dois destinos e coincidiu com o histórico nos oito casos.
Durante as duas falas mais longas, a thread prosa-whisper consumiu 50,46 s
e 52,77 s de CPU antes de soltar. Com live_text ligado, a faixa não mostrou
parciais. Neste commit a interface não escutava o evento partial.

### Corte no fim da fala

Mesma gravação cv82, mesmo destino, mesmo processo. Soltando 120 ms após o
paplay, veio “Não.” e o WAV do histórico tinha 0,452 s. Esperando mais 2,2 s,
veio “Não seja bobo.” e o WAV tinha 1,48 s. O Prosa corta silêncio nas pontas
do WAV salvo. A comparação é entre os dois arquivos salvos pelo app.
Nos dois casos pactl informou node.latency=96000/48000 e fragsize de 768000
bytes, dois segundos de float32 estéreo. O código de captura aceita o tamanho
de bloco padrão e o pipeline espera 150 ms ao encerrar. A hipótese é que a
captura termine antes da entrega do último bloco. O teste cauda falhou.

### Outros casos

- O primeiro ditado colou em 2336 ms mesmo com a abertura retida até depois
  do comando de soltar. Também sofreu o corte.
- Cancelar gravando e processando não colou. O histórico registrou Cancelado.
  Silêncio digital avisou que não chegou som. Ruído avisou que não ouviu fala.
- Dois ditados seguidos chegaram. O segundo atalho de outro modo não encerrou
  a gravação. O som foi silenciado e voltou. A área de transferência voltou.
- Sem modelo e com um arquivo de zeros do mesmo tamanho, o app continuou
  aberto. Nos dois casos pediu para configurar o modelo. Não diferenciou dano.
- Sem placa, com e sem o carregador Vulkan, o ditado colou.
- A revisão local colou “Correção local confirmada.”. Com HTTP 503, não colou
  e guardou o bruto. A busca e Repetir funcionaram no item 57.
- Nenhuma queda em 12 reinicializações, seis com a abertura retida.
- RSS do Prosa em KiB após 1, 10, 20 e 30 ditados curtos no mesmo processo
  foi 466904, 482296, 492412 e 498604. A série não prova vazamento.

### Repetições do roteiro

A primeira leitura da área de transferência foi antes do prazo de 1 s de
restauração. A repetição esperou a restauração e passou. A busca falhou três
vezes na automação do clique e no reconhecimento das palavras. Foi preciso um
ponteiro virtual e selecionar o nome do app na lista. No item 56, o botão
Repetir chegou a ser acionado, mas o trecho curto cortado voltou como “Não
ouvi nenhuma fala”. A repetição seguinte usou o clipe de 9,60 s e uma pausa
extra de 2,2 s antes de soltar, para testar o histórico com fala inteira.

## a03b460

Repetição com outro perfil, os mesmos destinos e a mesma sessão de áudio.

| Fala | WER foot | Soltar até colar | WER GTK 4 | Soltar até colar |
| --- | ---: | ---: | ---: | ---: |
| 2,42 s | 66,7% | 927 ms | 66,7% | 950 ms |
| 9,60 s | 20,0% | 483 ms | 20,0% | 467 ms |
| 28,68 s | 18,3% | 527 ms | 18,3% | 513 ms |
| 119,52 s | 12,6% | 465 ms | 12,6% | 444 ms |

As oito colagens coincidiram com o histórico. Na primeira gravação, com a
abertura retida, foram 2404 ms até colar. A prévia apareceu na faixa.
O OCR das capturas durante a fala de 28,68 s reconheceu cinco palavras da
referência. A conferência foi feita nas imagens salvas nas duas rodadas.
Nas falas de 119,52 s a thread do Whisper usou 46,33 s e 46,63 s de CPU.

O corte se repetiu. Mesma indicação de blocos de 2 s, mesmos 0,452 s contra
1,48 s de WAV, mesma troca de “Não.” por “Não seja bobo.” com a pausa.
A restauração e o histórico passaram direto. O item 24 foi guardado com o
bruto depois do HTTP 503 e atualizado ao clicar em Repetir. O modelo
danificado agora pede outro download. Foram 12 reinicializações sem queda,
seis com a abertura retida.

A série de memória chegou a 30 colagens. O RSS do processo após 1, 10, 20
e 30 ditados foi 537452, 551828, 555928 e 570136 KiB. Sem carregador Vulkan
o texto também chegou ao foot.

## Limites das medições

Pela última tentativa de cada caso, passaram 26 de 28 no 0961135 e 27 de
28 no a03b460. A carga média de um minuto da VM variou de 1,56 a 14,52 e
de 0,40 a 3,49, respectivamente. Não dá para atribuir diferenças de tempo
ao código. O teste não cobriu GPU, pressão física de teclas, Hyprland ou
empacotamento. A execução inicial foi montada em etapas. O segundo build
reutilizou o cache do primeiro. A sessão final do roteiro foi aberta à parte
para conferir a fonte padrão, as janelas e uma colagem de controle no GTK.

Em ambas as versões o WebKit registrou “Failed to apply scheduling attributes”
com “Operation not permitted” no contêiner. O GTK também registrou
“gtk_widget_get_scale_factor: assertion 'GTK_IS_WIDGET (widget)' failed”
na abertura ou saída (28 registros na primeira rodada com repetições e 16 na
segunda). Não houve queda associada. A origem do aviso do GTK ficou em aberto.

## Terceira rodada, em `63c4833`

Mesmo roteiro, modelo e ambiente, depois da correção do fim da fala. Passaram 28 de 28 casos.

- O PipeWire passou a informar blocos de 50 ms (`2400/48000`), e não mais de 2 s.
- No caso `cauda`, o WAV salvo tem 1,48 s com e sem a pausa extra, e os dois colam "Não seja bobo."
- Nos ditados curtos, o tempo entre pedir para parar e o texto colado foi de cerca de 0,93 s para
  cerca de 0,27 s, com carga média de 1 minuto entre 0,8 e 2,5. São tempos indicativos.
- Continuam sem teste: placa de vídeo, Hyprland, teclado físico, microfone real e os pacotes finais.

## Quarta rodada, em `7295d1e`

Mesmo roteiro, modelo e ambiente, com o motor corrigido, o relógio novo da captura e os consertos de
duas revisões independentes. Passaram 28 de 28 casos. É a versão entregue para o teste no Omarchy.

| Fala | WER foot | Parar até colar | WER GTK 4 | Parar até colar |
| --- | ---: | ---: | ---: | ---: |
| 2,42 s | 0% | 271 ms | 0% | 258 ms |
| 9,60 s | 40,0% | 317 ms | 26,7% | 299 ms |
| 28,68 s | 13,3% | 305 ms | 13,3% | 319 ms |
| 119,52 s | 12,6% | 337 ms | 13,5% | 360 ms |

- Primeiro ditado, com o modelo ainda abrindo: 944 ms.
- Trinta ditados curtos seguidos: de 245 a 319 ms. No fim, o processo ocupava 551416 KiB.
- O modelo é o Leve, o que mais erra, e uma leitura por áudio não mede precisão.
- Continuam sem teste: placa de vídeo, Hyprland com o motor novo, teclado físico, microfone real e o
  pacote final instalado.
