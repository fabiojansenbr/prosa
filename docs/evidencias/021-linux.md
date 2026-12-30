# 5.1 · Linux em sessão gráfica virtual

[Matriz de plataformas](021-plataformas.md) · [Roteiro de teste](../../scripts/e2e-linux/README.md)

Em 28/12/2026, testamos o Prosa 0.3.1 com as alterações locais sobre
`4b1c99e`. A sessão descartável de Arch Linux ARM aarch64 usou Sway 1.12,
Wayland, GTK 4.24.2, AT-SPI 2.62.2, Zenity 4.2.2, foot 1.29 e PipeWire 1.6.12.
O teclado virtual foi o wtype 0.4. A entrada de som veio do monitor de uma
saída virtual. O terminal gravou os bytes recebidos em arquivo, sem executar
comandos. Os testes usaram um perfil novo em `/work/perfil`, sem rede externa
e sem dispositivos físicos.

## Reprodução

Na raiz do projeto, com a imagem `prosa-devbox` e o arquivo
`ggml-base-q8_0.bin` na pasta de modelos, execute

```sh
ETAPA=essencial scripts/e2e-linux/rodar /caminho/models crates/prosa-local/tests/audio
```

O roteiro usa [fala3.wav](../../crates/prosa-local/tests/audio/fala3.wav)
do Common Voice em português (CC0), além de silêncio e ruído gerados no
contêiner. Cada execução guarda as medições em `resultados.jsonl`.

Nesta rodada, copiamos as fontes e a interface já compilada para o contêiner,
conferimos os arquivos com SHA-256 e compilamos o aplicativo e a CLI com
Rust 1.100.1, quatro tarefas e as opções de otimização do
[roteiro Linux](../../scripts/e2e-linux/compilar.sh). O filtro
`crates/prosa/src/assistant/echo.rs` tinha SHA-256
`6981e36895512b3eeba569c5dc0eedaa82ba1e79197ba144af70dc1d0fd8f626`.

O primeiro build de teste com Vulkan e CLI levou 9 min 32 s. Estes
binários foram usados no ensaio de ditado e na primeira medição de comandos.

| Arquivo | SHA-256 |
| --- | --- |
| `prosa` | `7427a5ec7b3c3bdc78b74d6105a8538c03ceebe6498f78c78df42e4c3aebe26b` |
| `prosa-cli` | `780cab5ecababce610942a1831d1641e209e57a42154503bb10a066683fd181a` |

## Ditado com Base Q8_0

Durante a compilação paralela dos testes Rust, o aplicativo avisou sobre
lacunas de 0,2 a 0,7 s na captura virtual. O terminal demorou mais que os
250 ms fixos de espera do roteiro para escrever os 48 bytes recebidos.
Conferimos a igualdade dos bytes em disco e mudamos o teste para esperar
a escrita por até mais 2 s. A medição continua usando a hora de modificação
do arquivo. O teste exige o texto integral do histórico.

Repetimos em um perfil novo sem compilação concorrente. Entre o envio do
comando de parada e a escrita, medimos 268 ms no campo GTK e 321 ms no
terminal. Nas duas primeiras colagens, o Base escreveu “cicilha” em vez
de “Sicília”, um erro em nove palavras (11,1% de WER). A mesma entrada
gerou outras grafias em repetições. Estes tempos e transcrições descrevem
apenas este ambiente virtual e esta frase.

Passaram os 12 casos da etapa `essencial`, sem aviso de lacuna nessa
rodada. A tecla F8 iniciou e encerrou uma gravação pelo Sway. Ao trocar
de janela durante a fala, o histórico registrou a perda do foco e nenhum
dos dois destinos recebeu texto. Também passaram o segundo atalho durante
a fala, o cancelamento, o silêncio, o ruído, a restauração de áudio e da
área de transferência e a execução sem placa e sem o carregador Vulkan.
O WAV normal ficou com 3,62 s e o com 2,2 s de pausa adicional ficou
com 3,78 s. A diferença de 160 ms atende à tolerância de 250 ms do teste.

## Integração com o desktop

Passaram 12 testes de integração de `prosa-platform` que exigem ambiente
próprio. Entre eles estão a leitura de texto GTK, a recusa de leitura e
colagem em campos de senha do Zenity, a origem da seleção, a restauração
de múltiplos formatos da área de transferência, o cancelamento, as
mudanças de janela, a restauração de áudio por aplicativo e a atualização
de um tema simulado do Omarchy. As primeiras tentativas isoladas sob carga
tiveram dois erros de tempo ao consultar o Sway na abertura do terminal.
Os 12 casos passaram juntos no teste do pacote, em 19,60 s. Ficaram de
fora a inspeção manual do campo e o teste de modificadores no Hyprland.

## Comandos com Small Q8_0

Para reproduzir, use [os três WAVs sintéticos](../../scripts/e2e-linux/README.md#comandos-locais-e-edição)
com `ETAPA=comandos`. O aplicativo recebe o WAV em tempo real pelo
`PROSA_TEST_WAV`, enquanto a seleção, a mudança de foco e a entrega passam
pelos aplicativos reais da sessão virtual.

Os sete cenários passaram no binário final, com zero pedidos ao servidor
HTTP local. O campo GTK mudou de “Vou hoje” para “Vou amanhã” e voltou
a “Vou hoje” após selecionar o resultado e dizer o comando de desfazer.
Mudar a seleção, trocar de janela ou selecionar o mesmo texto em outro
campo bloqueou a edição. O atalho “assinatura” foi recusado no terminal
e inseriu “Assinatura confirmada” no GTK. Nas recusas, os campos e o
terminal ficaram intactos e o resultado do histórico ficou vazio.
Nas entregas, o resultado gravado coincidiu com o texto inserido.

No ensaio complementar pelo PipeWire, o motor transcreveu “Inserir meu
atalho de testa assinatura.”. Antes da correção, cada tentativa chegou
ao servidor HTTP local, uma no GTK e outra no terminal. Na recompilação
com `snippets.rs` de SHA-256
`b4689d15f056d4b3b99607622d67372c56a2233105742c8cd2ad15fb2f279d8b`,
a mesma grafia ficou como texto literal, sem expansão e com zero pedidos
ao servidor nos dois casos. Houve um aviso de lacuna de 0,4 s na repetição
com o terminal. O caso GTK não teve esse aviso. Nenhuma etapa usou
provedor externo.

## Encerramento e binários finais

Após as correções de comandos e encerramento do Whisper e do Vulkan,
recompilamos o aplicativo e a CLI. Conferimos o log de
`cargo build --locked --offline --release -j4 -p prosa --features cli -vv`.
O build recebeu `DEP_PROSA_WHISPER_WRAP_EXIT=1`. A linha de link de
`prosa` contém `-C link-arg=-Wl,--wrap=exit`. A de `prosa-cli` não
contém essa opção. O `nm` confirmou `__wrap_exit` e `ps_before_exit`
em `libprosa_whisper.a`.

| Arquivo final | SHA-256 |
| --- | --- |
| `prosa` | `562f5cccd61677e89edf57a2937a663e95d646de3ac281cbe9c402b2e83cb77b` |
| `prosa-cli` | `e10904ef15b23358521972af8efa43a34934ed675e3008b18f573d4d9d6dfc1f` |

Durante uma rodada intermediária, duas transcrições simultâneas em Small
e a recompilação excederam o tempo de espera pelo primeiro texto no teste
de encerramento (60 s) e pela resposta ao atalho no terminal (45 s).
O primeiro teste parou antes de chamar `shutdown`. Para medir o
encerramento, separamos esses ensaios e mantivemos os dois prazos.

```sh
cargo test --workspace --release --locked --offline --features prosa/cli --lib --bins --test modelo -- --test-threads=2
PROSA_TEST_MODEL=/models/ggml-small-q8_0.bin cargo test --workspace --release --locked --offline --features prosa/cli --lib --bins --test modelo shutdown_ -- --include-ignored --test-threads=1
```

Na suíte final passaram 514 testes, sem falhas. Dos 50 ignorados pelo
comando padrão, 15 pertencem à integração com modelos. O filtro
`shutdown_` executou duas vezes o teste unitário e o teste de integração
com o Small Q8_0. Ambos passaram nas duas rodadas. O teste de integração
levou 4,27 s e 6,26 s. Ele espera o primeiro texto, mantém aberto o
envio de áudio, encerra o grupo de motores e verifica a liberação do
modelo e o cancelamento das operações posteriores.

No binário final repetimos o ditado com Base Q8_0 sem placa exposta,
primeiro com o carregador Vulkan e depois removendo-o temporariamente
no contêiner. A abertura, a colagem e o encerramento com código zero
passaram nas duas condições. Medimos 262 e 259 ms até a escrita.
Os dois textos coincidiram com os respectivos registros do histórico,
mas tiveram quatro erros em nove palavras da referência (44,4% de WER).
Restauramos o carregador após o teste. O GTK registrou avisos de
`gtk_widget_get_scale_factor` ao abrir e fechar o Prosa oculto. Não
identificamos efeito nas entregas verificadas.

## Pacote x86_64 emulado

**Resultados da primeira compilação.** A [segunda compilação](021-interrupcao.md#resultado-após-a-correção)
corrigiu a interrupção abaixo e passou nos 11 casos essenciais com os dois
servidores de áudio. O ensaio também foi executado no Omarchy nativo.

Em 29/12/2026 instalamos o [pacote local](024-arch-local.md) com pacman em
contêineres Arch x86_64 sem rede, GPU ou microfone físico. A tradução de
instruções no Mac M2 usou Rosetta. O [roteiro do pacote](../../scripts/e2e-linux/README.md#exercitar-um-pacote-do-arch-x86_64)
conferiu os 34 caminhos, a CLI e a versão do aplicativo. O carregador Vulkan
permaneceu disponível. A etapa essencial tem 11 casos nesta variante.

| Etapa | Entrada | Resultado |
| --- | --- | --- |
| Comandos, Small Q8_0 | WAV direto, Sway e GTK | 7/7, saída zero |
| Essencial, Base Q8_0 | PipeWire, 6 CPUs virtuais | 6/11 |
| Essencial, Base Q8_0 | PulseAudio, 3 CPUs virtuais | 6/11 |

Os sete casos conferiram edição, desfazer, troca de seleção, janela e campo,
bloqueio no terminal e expansão no editor. Eles exercitam o reconhecimento
e a entrega, sem abrir a entrada virtual. A primeira execução teve erro no
encerramento do roteiro. A repetição completa retornou zero.

Nas duas rodadas essenciais, com duas threads no motor, passaram a escrita
no GTK, F8, segundo atalho, silêncio, ruído e execução sem GPU. Falharam o
segundo ditado no terminal, troca de janela, cancelamento, fim da fala e
restauração. Houve interrupções antes de soltar a tecla. No PipeWire o WAV
normal tinha 2,36 s contra 3,62 s com pausa, e uma escrita ocorreu 794 ms
antes de pedir a parada. A captura chegou a falhar antes de testar a operação
pretendida. Em outro controle, manter silêncio tocando na saída virtual
também não resolveu a falha (4/11).

O teste agora rejeita colagem anterior ao pedido de parada. Para aceitar um
cancelamento, exige captura ainda ativa e novo registro com o erro
`Cancelado`. Antes, a falta de texto podia dar um falso positivo. Os dois
roteiros de contêiner também falham se a cópia das evidências falhar ou
se o arquivo de resultados ficar vazio.

### Interrupção da espera de áudio

Em um programa mínimo sem Prosa, CPAL 0.18.2 com pulseaudio 0.3.2 perdeu a
conexão em seis de seis tentativas ao chamar o reprodutor após abrir o
fluxo sob emulação. O log do cliente indicou erro de entrada e saída e o
CPAL informou `StreamInvalidated` e `PulseAudio disconnected`. Na repetição
instrumentada, `epoll_wait` sem prazo retornou `EINTR` uma vez por tentativa.
Retomar a espera preservou sinal nas seis (66 a 67 blocos por gravação).

O [controle opcional](../../scripts/e2e-linux/eintr.c) da etapa
`diagnostico-eintr` registra e repete essa espera no processo em teste.
Não integra o pacote. A instrumentação pode afetar outras threads do
processo. O resultado não aprova a captura do pacote sem o controle.

As [seis rodadas registradas](021-arch.json) incluem dois controles no
PipeWire com seis CPUs virtuais e duas threads do motor. Passaram 11/11
na execução experimental e 11/11 na repetição com o roteiro entregue.
Os WAVs normal e com pausa duraram 3,78 e 3,78 s na primeira rodada,
3,62 e 3,78 s na segunda. A diferença ficou dentro do limite de 250 ms.
O roteiro registrou 178 interrupções em todo o processo na segunda rodada.
Esse total inclui esperas de outras partes do aplicativo. Em teste
separado, o controle preservou o erro de descritor inválido e a interrupção
da espera com prazo, retomando apenas a espera infinita interrompida.

No **Omarchy x86_64 nativo**, o programa de controle com as mesmas versões
das bibliotecas recebeu sinal em 20 de 20 aberturas sem a intervenção.
Usamos um PipeWire 1.6.12 privado, entrada estéreo float32 a 48 kHz,
dez aberturas de 1,3 s com reprodução contínua e dez com reprodução
iniciada após a abertura. O intervalo foi de 240 ms, mantendo o mesmo
Host em cada série. Não houve erro do CPAL ou reconexão. Esse teste
exercitou a biblioteca com fonte virtual. Duração e sequência diferem
do controle emulado. O [ensaio nativo posterior](021-interrupcao.md#omarchy-nativo) exerceu o aplicativo completo em sessão virtual.

## Limites

O Sway em modo virtual permite verificar a entrega em janelas de teste.
Este ensaio não mede os atalhos físicos e modificadores no Hyprland,
a integração com os aplicativos do usuário, a GPU no Omarchy ou o
[ensaio físico com microfones](ensaio-microfones.md). A comparação entre
dois WAVs salvos mede a duração preservada. A audição da última sílaba em
uma gravação com o microfone real permanece pendente.
