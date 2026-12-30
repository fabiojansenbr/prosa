# 5.1 · Interrupções durante o ditado no Linux

[Checklist](../PRD-evolucao-do-prosa.md) · [Ensaios iniciais](021-linux.md#interrupção-da-espera-de-áudio) · [Roteiro para repetir](../../scripts/e2e-linux/README.md#interrupções-na-captura)

## O que mudou

Na biblioteca `pulseaudio` 0.3.2, o cliente aguarda indefinidamente dados
ou comandos. Um sinal do sistema pode interromper a espera sem fechar o
socket. A implementação anterior propagava o erro até o fim da thread.
O CPAL informava desconexão e o Prosa podia terminar a captura antes de a
pessoa soltar o atalho.

A [cópia local da biblioteca](../../crates/vendor/pulseaudio/README.md)
repete a espera apenas quando ela retorna `ErrorKind::Interrupted`. Não
há alteração no tratamento de conexão perdida, prazo de abertura, leitura
ou escrita. A comparação com a revisão de origem encontrou uma única
mudança nos arquivos Rust, no [laço de espera](../../crates/vendor/pulseaudio/src/client/reactor.rs).
O manifesto do Cargo indica uma única instância dessa biblioteca no
caminho Prosa → CPAL 0.18.2 → pulseaudio 0.3.2 nos alvos Linux x86_64 e
aarch64. Ela não participa da árvore de dependências para Mac em Apple
Silicon e Intel nem para Windows x64. A licença MIT foi preservada.

## Como distinguir os testes

- **Essencial** exercita a captura normal, sem alterar a espera.
- **Regressão EINTR** devolve uma única interrupção com o fluxo ativo.
  Não repete nenhuma operação do aplicativo. Exige nova espera na mesma
  thread e no mesmo descritor, além do ditado entregue no GTK e registrado
  no histórico. A falta de uma interrupção também reprova a execução.
- **Diagnóstico EINTR** foi o controle experimental inicial. Ele próprio
  repetia esperas e por isso suas aprovações ficam fora do aceite da correção.

Os ensaios usam o pacote instalado com pacman em contêiner sem rede,
sem placa de vídeo e sem dispositivos físicos. O Prosa acessa uma entrada
virtual e um perfil descartável. O modelo é Base Q8_0 em CPU com duas
threads, salvo indicação em contrário. A fala é o [WAV público em português](../../crates/prosa-local/tests/audio/fala3.wav).
A coincidência entre entrega e histórico não mede a exatidão da frase.

## Controle anterior à correção

Em 29/12/2026, o pacote de desenvolvimento com SHA-256
`c6feede98488e2971faf063e27047c09c843fd288cec3ff63e058bf9d360a2ce`
recebeu uma interrupção em cada teste de regressão. Em todos os casos
houve **zero retomadas e nenhuma colagem**. A falha foi observada no
PipeWire e no PulseAudio sob emulação e no PipeWire do Omarchy nativo.

No Omarchy com PipeWire 1.6.12, o pacote anterior passou nos 11 casos
normais. As sete escritas medidas levaram 306, 300, 305, 512, 299, 283
e 303 ms entre o pedido de parada e a escrita, com mediana de 303 ms.
Os dois arquivos do teste de fim de fala tinham 3,62 e 3,76 s.
Quando o teste provocou a interrupção, o WAV ficou com apenas 800
amostras (50 ms) e o histórico indicou falta de sinal. Essa interrupção
foi provocada deliberadamente. A taxa de ocorrência natural no uso diário
permanece desconhecida.

## Resultado após a correção

A [segunda compilação para Arch x86_64](024-arch-local.md#segunda-compilação-de-29122026)
passou nos **19 casos no Omarchy nativo**. Os três processos de teste
terminaram com código zero. Os testes usam áudio virtual em uma sessão
privada do Sway. A GPU, os programas e os atalhos da sessão do usuário
ficaram fora do ensaio.

| Ambiente | Interrupção induzida | Essencial sem intervenção | Comandos com Small |
| --- | ---: | ---: | ---: |
| Omarchy nativo, PipeWire | 1/1 | 11/11 | 7/7 |
| Arch x86_64 emulado, PipeWire | 1/1 | 11/11 | 7/7 |
| Arch x86_64 emulado, PulseAudio | 1/1 | 11/11 na repetição | Não executado |
| Arch ARM, PipeWire | 1/1 | 11/11 | Não repetido |

Os [registros das sessões no Mac](021-interrupcao.json) incluem os dois
controles negativos, as rodadas intermediárias e os resultados finais.
No Linux ARM, a retomada no mesmo descritor e na mesma thread resultou
em colagem em 298 ms. As duas gravações do teste de fim da fala tinham
3,62 s cada.

### Omarchy nativo

No teste com interrupção, o mesmo processo, thread e descritor
(274, 365 e 35) registraram um erro induzido e uma retomada. A gravação
passou de 50 ms no controle para 3,76 s. O texto foi escrito no GTK em
285 ms após o pedido de parada. A colagem correspondeu ao histórico.

Na etapa essencial, os tempos das sete escritas foram 285, 255, 299, 493,
268, 291 e 306 ms, na mesma ordem do controle. Mediana de 291 ms. Cinco
entregas ficaram dentro de 300 ms. Os dois arquivos do teste de fim da
fala tinham 3,62 s. Os sete comandos verificaram edição, desfazer, expansão
e as recusas ao mudar de seleção, janela ou campo e ao usar o terminal.
O revisor de teste não recebeu solicitações.

O Base errou quatro de nove palavras em três das sete escritas e uma
palavra nas demais. A frase única e a amostra pequena não estabelecem uma
melhora de velocidade ou precisão. Avisos GTK de `gtk_widget_get_scale_factor`
apareceram nos logs sem invalidar as asserções do teste.

| Arquivo de resultados no Omarchy | SHA-256 |
| --- | --- |
| Regressão | `3798f12f1b3d1032ec72ae9bdd2cf419755274f49e4234cb2046937d8b5698b4` |
| Essencial | `a3cab48dae7407fce75c13b1431000ddc56cae32022088d16e6ef32e51d19019` |
| Comandos | `cd2c2dd4b085ab2251aca2120546012701d29f84a590da8c33a65010150cfc6b` |

### Silenciamento e restauração sob emulação

A primeira rodada após a correção passou em 11/11 com PipeWire e 10/11 com
PulseAudio. Neste último, o teste consultou o mudo depois de uma pausa fixa
de 230 ms. O aplicativo espera a abertura da captura e silencia em outra
thread. Na repetição, a consulta inicial concluiu em 348 ms com o tocador
ativo. A confirmação do mudo veio em 2.145 ms. O ditado e a restauração
do som e da área de transferência passaram. A espera pelo mudo não entra
na medida entre parar e colar.

No ensaio final, o tocador de fundo recebeu o mesmo pedido de latência de
40 ms da fala. O teste espera a confirmação do mudo por até dois segundos
após a consulta inicial, exige gravação ativa antes de reproduzir o WAV
e volta a conferir o som após o ditado. Os 11 casos passaram com os dois
servidores. Observamos o mudo em 529 ms no PipeWire e 1.207 ms no PulseAudio.
As durações com e sem pausa foram iguais em cada servidor (3,78 s e 3,64 s,
respectivamente). Os tempos são de observação no ambiente emulado e não
caracterizam a latência de um microfone físico.
