# Cancelamento e retomada do codificador

O [roteiro](cancelamento.py) usa Python 3, CMake 3.19 ou mais recente, um
compilador C++17 e o modelo local Small Q8_0. Na raiz do repositório, execute

```sh
python3 -B scripts/testes-motor/cancelamento.py /caminho/ggml-small-q8_0.bin
```

O roteiro copia os fontes nativos e o Whisper para uma pasta temporária.
Se o ponto de injeção de falha no grafo de convolução mudou, o teste para
antes de compilar. A compilação usa CPU e até dois trabalhos em paralelo.
O [teste nativo](cancelamento.cpp) abre o modelo uma única vez na CPU,
prepara dois segundos de sinal sintético a cada chamada e ativa o diagnóstico
com `PROSA_WHISPER_LOG=1`. Não acessa o microfone nem o perfil do aplicativo.

| Chamada | Condição | Retorno esperado |
| --- | --- | --- |
| 1 | Pedido de cancelamento durante a codificação | `1` |
| 2 | Falha simulada na alocação do grafo antes da primeira consulta de cancelamento | `-1` |
| 3 | Retomada sem nova abertura do modelo | `0` |

O processo deve sair com código zero. Apenas a segunda chamada pode
registrar `whisper_prosa_encode: failed to eval`, uma única vez. Qualquer
menção a `encoder_begin_callback` falha o teste. A verificação cobre o
codificador. A qualidade da transcrição e os dispositivos de áudio exigem
ensaios separados.
