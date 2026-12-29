# Ditado de ponta a ponta no Linux

Na raiz do repositório, com Docker e a imagem local `prosa-devbox` de
`packaging/devbox/Dockerfile`:

```sh
scripts/e2e-linux/rodar /caminho/models /caminho/data/clips
```

A primeira pasta contém `ggml-base-q8_0.bin`. A segunda contém
`manifest.tsv` (id, conjunto, duração, texto, separados por tabulação, sem
cabeçalho) e os WAV mono PCM de 16 bits a 16 kHz com os nomes da tabela
`clipes` de `teste.py`. As duas pastas entram só para leitura. O teste usa
falas inteiras de 2,42, 9,60 e 28,68 s e junta oito falas para 119,52 s.

## Ditado sem conjunto externo de clipes

Para rodar sem o conjunto externo de clipes, use o WAV público do repositório
com o mesmo modelo Base Q8_0.

```sh
ETAPA=essencial scripts/e2e-linux/rodar /caminho/models crates/prosa-local/tests/audio
```

Essa etapa confere a colagem no GTK e no terminal, o pressionamento e a
soltura de F8 pelo teclado virtual do Sway, a troca de janela durante a fala,
um segundo atalho, cancelamento, silêncio, ruído, fim da fala, restauração do
som e da área de transferência, execução sem placa e sem carregador Vulkan.
Os casos com F8 usam associações temporárias à CLI no compositor de teste.

## Comandos locais e edição

A etapa `comandos` usa `ggml-small-q8_0.bin` e três WAVs sintéticos.
Prepare uma pasta nova com áudio PCM de 16 bits, mono, a 16 kHz.

| Arquivo | Frase |
| --- | --- |
| `editar.wav` | Editar texto, substituir hoje por amanhã |
| `desfazer.wav` | Editar texto, desfazer |
| `atalho.wav` | Inserir meu atalho de texto assinatura |

O [ensaio de edição](../../docs/evidencias/011-edicao.md) descreve como
gerar essas frases com a voz Luciana no macOS. O reconhecimento da frase
exata faz parte do teste. Se houver falha, confira o texto bruto em
`resultados.jsonl` antes de diagnosticar a entrega.

```sh
ETAPA=comandos scripts/e2e-linux/rodar /caminho/models /caminho/frases
```

O aplicativo lê os WAVs em tempo real com `PROSA_TEST_WAV`. Dois campos GTK
com o mesmo texto e um terminal recebem o foco durante os testes. O roteiro
confere edição, desfazer, troca de seleção, janela ou campo, expansão de
atalho e sua recusa no terminal. O servidor local deve receber zero pedidos.
O histórico deve guardar o resultado apenas após a entrega. Essa etapa não
testa o microfone virtual nem repete o caso sem Vulkan da etapa essencial.

Para cada comando, `espera_comando` identifica o áudio e `apos_stop_ms`
mede do retorno de `stop` até observar `idle` ou encerrar a espera de 45 s.
A linha também informa `ultima_fase`, `primeira_tentativa` e `troca`.
A linha `selecao_gtk` informa o foco, o cursor e os limites da seleção em
cada campo de teste no início e no fim. A duração não mede a colagem.
O conteúdo do campo e o histórico são verificados em seguida.
Se editar falhar, o ensaio falha e registra desfazer com `executado=false`
e `dependencia=editar`. Os demais casos continuam independentes.
Veja a [comparação sob carga](../../docs/evidencias/026-primeiro-ditado.md).

## Latência até a colagem

Prepare o arquivo `casos.json` pelo [ensaio de precisão](../../docs/evidencias/002-avaliacao.md).
A seleção confere o SHA-256 dos WAVs e usa apenas as gravações originais de
até cinco segundos. Exclui silêncio de controle e cópias com ruído.

```sh
python3 -B -m unittest discover -s scripts/e2e-linux -p 'test_*.py'
python3 scripts/e2e-linux/latencia.py "$d/casos/casos.json" "$d/curtos"
ETAPA=latencia MODELO_LATENCIA=base scripts/e2e-linux/rodar /caminho/models "$d/curtos"
```

Para Small Q8_0, use `MODELO_LATENCIA=small`. Para Preciso Q8_0, use
`MODELO_LATENCIA=large-v3-turbo`. A escolha define o arquivo de modelo.
O contêiner padrão usa CPU. Selecionar o Preciso por si só não habilita a GPU.
A etapa faz um ditado de aquecimento fora da conta e embaralha a mesma
lista em três rodadas com semente 42. Usa o modo literal em português e uma entrada GTK.
Cada sucesso exige um novo registro de histórico e texto idêntico no destino.
A duração vai do instante anterior à chamada da CLI para parar até a entrada no
evento `Gtk.Entry::changed`, usando `time.monotonic_ns()` nos dois processos.
A marca inclui o SHA-256 do campo completo. O leitor confere o conteúdo e
recusa eventos de outra tentativa ou fora do intervalo. Se o evento for
inválido, preserva a transcrição no resultado e registra a falha na entrega.
O tempo até redesenhar a janela fica fora da medição. As séries antigas
sem a linha `relogio` usavam a última modificação do arquivo do campo.

No resumo, as falhas ficam depois dos tempos válidos. O p95 é a observação
de posto 95% do total, arredondando o posto para cima. Se essa posição for
uma falha, o p95 fica nulo. A execução devolve erro se alguma tentativa
falhar, houver menos de 100 entregas ou o p95 exceder 300 ms. O registro
de cada medição permanece em `resultados.jsonl`.

### Conferir a série do Omarchy

O verificador recalcula os percentis e a taxa de erros das 117 tentativas.
O código de saída indica a integridade da série. O campo `meta_300_ms`
indica se o p95 ficou dentro do limite, independentemente da verificação.
O campo `corretas_ate_300_ms` conta as entregas no prazo em que o texto
bruto também teve zero erros de palavra.

```sh
python3 -B scripts/e2e-linux/verificar_omarchy.py docs/evidencias/025-omarchy*.json
```

Com o pacote e os registros originais, também é possível conferir os hashes,
cada entrega, a ordem das tentativas, o texto bruto e o cálculo dos erros.
A opção `--jsonl` aceita um arquivo por modelo, usando os nomes de
`sha256_jsonl` na evidência. Sem o manifesto, os erros já contados são
somados diretamente. Uma falha anterior ao ditado sem histórico bruto impede
a auditoria da precisão dessa série. Mantenha o JSONL local, pois inclui texto.

```sh
python3 -B scripts/e2e-linux/verificar_omarchy.py docs/evidencias/025-omarchy-r2.json \
    --pacote "$pacote" --manifesto "$d/curtos/curtos.json" \
    --jsonl base="$base/resultados.jsonl" --jsonl small="$small/resultados.jsonl"
```

### Controles curtos no Mac

O [ensaio de omissões](../../docs/evidencias/025-omissoes.md) usa a voz
Luciana do sistema e 16 controles de silêncio, estalos e ruídos. O comando
gera os WAVs em uma pasta temporária, executa a transcrição sem dicas em
CPU e informa hashes, erros e identificadores dos casos vazios. Encerra
com código 1 se o motor produzir texto em algum controle sem fala.

```sh
cargo build --release --locked -p prosa-local --example avaliar
python3 -B scripts/e2e-linux/controles_curtos.py target/release/examples/avaliar \
    "$modelos/ggml-base-q8_0.bin" "$modelos/ggml-small-q8_0.bin"
```

## Exercitar um pacote do Arch x86_64

Para executar o **pacote já compilado** no lugar da compilação de teste,
prepare a imagem com rede e depois use apenas um pacote local de confiança.
Confira antes a soma na pasta do pacote. Os modos de validação são
`essencial`, `comandos`, `protecao`, `bandeja`, `latencia` e `regressao-eintr`. Nesta variante a etapa essencial
mantém o carregador Vulkan instalado.

```sh
docker build --platform linux/amd64 -t prosa-sway-x86:local - < scripts/e2e-linux/pacote.Dockerfile
ETAPA=essencial scripts/e2e-linux/pacote "$PACOTE_LOCAL" /caminho/models crates/prosa-local/tests/audio /tmp/resultado-novo
```

Se o host tiver processadores livres, a variável opcional `CPUS_TESTE`
seleciona índices de CPU do Docker, por exemplo `CPUS_TESTE=0-5`.
`THREADS_TESTE=2` limita o motor a duas threads. O padrão é automático.
O contêiner inicia sem rede e sem acesso aos dispositivos de som e vídeo.
O pacman instala o pacote dentro do contêiner. O Prosa e os programas
gráficos rodam como usuário comum. A etapa grava a soma do pacote, os
resultados e os registros antes de descartar o contêiner. A execução em
Apple Silicon usa emulação e não mede a velocidade de um PC com Omarchy.

O padrão é PipeWire. Para repetir com o servidor PulseAudio na mesma base,
use outra imagem e uma pasta nova.

```sh
docker build --platform linux/amd64 -t prosa-sway-pulse:local - < scripts/e2e-linux/pulseaudio.Dockerfile
IMAGEM=prosa-sway-pulse:local THREADS_TESTE=2 ETAPA=essencial scripts/e2e-linux/pacote "$PACOTE_LOCAL" /caminho/models crates/prosa-local/tests/audio /tmp/resultado-pulse
```

### Registro da bandeja no Wayland

```sh
ETAPA=bandeja scripts/e2e-linux/pacote "$PACOTE_LOCAL" . . /tmp/resultado-bandeja
```

Os dois pontos separados por espaço ocupam os argumentos das pastas de
modelos e clipes. Essa etapa não monta essas pastas. O Prosa abre oculto
com o modelo ausente em duas execuções consecutivas no mesmo Sway.
Na primeira, o barramento D-Bus privado fica sem o observador da bandeja.
O teste registra a contagem de avisos de `gtk_widget_get_scale_factor`
em `avisos_escala`. Zero ou mais avisos são aceitos nesse controle.

Na segunda, o teste simula `org.kde.StatusNotifierWatcher`. Exige que o
PID do próprio Prosa registre um item pela chamada `RegisterStatusNotifierItem`
e que nenhum aviso de escala apareça entre abrir e fechar. As duas execuções
precisam voltar ao estado ocioso e sair com sucesso. Os outros avisos ficam
em `prosa.log`. A exibição do ícone e os cliques no menu continuam sem
cobertura nesse cenário.

### Campo de senha e desfazer

Use o modelo Small Q8_0 e o arquivo sintético `atalho.wav` descrito em
[Comandos locais e edição](#comandos-locais-e-edição). A etapa só existe na
variante que instala o pacote na sessão descartável.

```sh
ETAPA=protecao THREADS_TESTE=2 scripts/e2e-linux/pacote "$PACOTE_LOCAL" /caminho/models /caminho/frases /tmp/resultado-protecao
```

O teclado virtual pressiona e solta F8. O controle positivo exige que a
expansão substitua o texto selecionado e que Ctrl+Z restaure acentos e emoji.
O mesmo áudio é repetido ao mudar para um campo de senha durante a fala
e ao iniciar nele. Cada recusa exige transcrição igual à do controle,
erro de destino e resultado vazio. A etapa confere também o terminal,
a área de transferência e a contagem de pedidos ao revisor de teste.

O campo protegido começa vazio. O ensaio observa o sinal `changed` sem
ler o conteúdo. No fim, digita um caractere de teste no campo para provar
que o detector de alterações funciona. O campo pode registrar a exclusão
e a inserção separadamente. O roteiro só aceita um segundo Ctrl+Z quando
o primeiro deixou o campo vazio. O registro `ctrl_z` indica quantas ações
foram necessárias. A cobertura se limita ao GTK 4 no
Sway e ao atalho de texto. O áudio vem de arquivo.

### Cópia concorrente no Wayland

Na sessão descartável de `sessao.sh`, com Sway virtual, `foot`, `zenity`,
`wl-clipboard`, `wtype`, `jq` e AT-SPI, compile o teste de plataforma com
`cargo test --locked -p prosa-platform --lib --no-run`. Guarde o caminho
absoluto do executável informado pelo Cargo em `binario`. Rode como
o usuário da sessão, dentro do contêiner de teste.

```sh
cd /work
set -a
source ambiente
export GTK_A11Y=atspi
"$binario" linux::tests::live::live_ --ignored --test-threads=1 \
  --skip live_waits_for_held_modifiers --skip live_prints_the_focused_field
python -B /src/scripts/e2e-linux/confirmar_colagem.py "$binario"
```

O caso `live_refuses_a_replaced_clipboard_before_paste` usa um processo
filho com uma cópia concorrente que começa pelo ditado. O terminal deve
receber somente o marcador do controle posterior. O segundo comando
simula respostas de `hyprctl` somente nos processos do teste e usa os
utilitários Wayland reais na sessão privada. Exercita a espera por
modificadores, a alternativa via `wtype`, o erro de leitura e o tempo
esgotado. A verificação física da tecla e o diagnóstico manual de foco
ficam fora da execução automática.

### Interrupções na captura

Para testar o comportamento da [biblioteca de áudio](../../crates/vendor/pulseaudio/README.md),
use o mesmo modelo Base e o WAV público da etapa essencial.

```sh
THREADS_TESTE=2 ETAPA=regressao-eintr scripts/e2e-linux/pacote "$PACOTE_LOCAL" /caminho/models crates/prosa-local/tests/audio /tmp/interrupcao-nova
```

O [teste](regressao_eintr.py) espera a entrada ficar ativa. O
[simulador](interromper.c) confere o socket de áudio e devolve uma única
interrupção na espera do cliente PulseAudio. O próprio aplicativo deve
retomar a espera na mesma thread e no mesmo descritor. A colagem no GTK
deve corresponder ao histórico. O teste falha também se a interrupção
não acontecer. Confira em `resultados.jsonl` se os pares de identificadores
de `interrupcoes` e `retomadas` coincidem. O simulador depende do registro
do socket e do tamanho da lista de eventos da biblioteca 0.3.2. Ao atualizar
essa dependência, confira esses dois critérios. Repita a etapa `essencial`
sem o simulador para validar a captura normal.

Para investigar desconexões sob emulação, repita a etapa essencial em
outra pasta com `ETAPA=diagnostico-eintr`. O contêiner compila `eintr.c` e
carrega o controle no processo do aplicativo. O controle registra e repete
apenas chamadas de `epoll_wait` sem prazo interrompidas por `EINTR`.
Procure `controle EINTR` em `prosa.log`. Essa rodada altera a execução
e fica fora do resultado de validação do pacote. O aplicativo distribuído
não carrega o controle.

## Ambiente e arquivos

Em `rodar`, o terceiro argumento opcional é uma pasta nova para resultados. Por padrão,
fica em `e2e-AAAAMMDD-HHMMSS`. Guarde-a em local privado. Os registros e as
capturas contêm transcrições. O banco, os WAV e as dependências ficam no
contêiner e nos volumes descartáveis. O nome reservado é `prosa-e2e-astra`.
A instalação baixa pacotes. Antes de abrir o Prosa, o roteiro desconecta a
rede do contêiner. A revisão usa só um servidor HTTP em 127.0.0.1.

## Leitura dos resultados

- `resultados.jsonl` tem o resultado de cada caso e a carga da máquina virtual
  em 1, 5 e 15 minutos. Falhas dão código de saída diferente de zero.
- `ms` vai do envio de `stop ditar` à última escrita do destino. Inclui a CLI,
  o compositor e a escrita no arquivo. É uma medida aproximada.
- `wer` é a distância de edição entre palavras, em porcentagem da referência.
  Ignora caixa e pontuação, mantém acentos e números como escritos. O teste
  exige que a colagem corresponda ao histórico. Não impõe uma meta de WER.
- Em gravações longas, o roteiro mede o tempo de CPU da thread
  `prosa-whisper` antes de soltar e captura a faixa. A atividade da thread
  indica trabalho durante a gravação. O caso
  `parciais` procura pelo menos duas palavras da referência nas imagens da
  faixa dos ditados de 30 s. Falhas de OCR pedem conferência visual.
- O teste de abertura usa `espera.so` só no Prosa. Ele segura a abertura do
  arquivo pelo Whisper por até 15 s. O teste solta a gravação ou pede para
  sair antes de liberar o arquivo. O modelo danificado é uma cópia de teste
  preenchida com zeros e de tamanho igual ao original.
- O caso `cauda` dita o mesmo áudio duas vezes e espera mais 2,2 s na segunda
  vez. Falha se o primeiro WAV salvo ficar mais de 250 ms menor. O teste de
  Repetir usa uma fala de 9,60 s e a pausa extra para isolar o histórico.
- O histórico é consultado por SQLite em leitura e pela interface. A busca e
  o botão Repetir usam OCR em português e um ponteiro virtual do Wayland. Se o texto da
  interface mudar, confira as imagens antes de concluir que houve regressão.
- A memória é o RSS do processo principal. Não inclui processos do WebKit.
  A série de 30 ditados serve para inspeção, sem limiar automático de vazamento.

O Sway roda sem tela. A fonte padrão é uma cópia do monitor de uma saída nula
do PipeWire. O foot roda `cat` em modo cru, sem executar o texto recebido.
O outro destino é uma entrada GTK 4. O roteiro usa a CLI do pacote e não testa
as combinações físicas do Hyprland. Nunca rode os arquivos auxiliares fora
do contêiner. O isolamento interno do WebKit fica desligado nesse ambiente.

## Silenciamento do tocador de teste

O caso `restaurar` usa um tocador de silêncio e o monitor de uma saída nula
como microfone. Para manter a mesma cadência da fala, os dois clientes
pedem 40 ms de latência. A primeira consulta ocorre depois da pausa de
230 ms. Se preciso, o teste aguarda mais dois segundos pelo mudo antes de
tocar o WAV. Confira `consulta_ms` e `mudo_observado_ms` nos resultados.
São tempos até a consulta e a confirmação, sujeitos à carga do ambiente.
O teste exige mudo durante a gravação e som e clipboard restaurados ao final.
