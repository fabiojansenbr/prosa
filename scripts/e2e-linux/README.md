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

O terceiro argumento opcional é uma pasta nova para resultados. Por padrão,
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
