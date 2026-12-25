# whisper.cpp dentro do Prosa

Versão 1.9.6, commit `96ec4d9823e9d0211944172da35f9f29134af990`, licença MIT (`LICENSE`).

Ficaram só as pastas que o Prosa compila: `include`, `src` (sem o parakeet) e `ggml` com os
backends cpu, blas, metal, vulkan e cuda.

## O que mudou

Só `src/whisper.cpp`, em trechos marcados com `PROSA`:

1. **Silêncio depois da fala** (`whisper_prosa_keep_silence`, `whisper_prosa_use_silence`). Com
   `audio_ctx` reduzido, o decodificador não vê o silêncio que vem depois da fala, não sabe que
   acabou e repete a frase. O silêncio de uma janela inteira é codificado uma vez e guardado; depois
   disso, o decodificador pode olhar para ele em qualquer trecho. Exige flash attention.
2. **Codificador que dá para interromper** (`whisper_prosa_encode`). O original só para depois de
   terminar, o que na placa pode levar mais de um segundo.
3. **Vazamento ao abrir um arquivo quebrado**: `delete ctx` virou `whisper_free(ctx)`. Com o Metal,
   a memória esquecida derrubava o programa na saída.
4. **Placa sem memória para o modelo**: o original ignora a falha e derruba o processo ao carregar os
   pesos. Agora abrir devolve erro, e o Prosa passa para o processador.

## Para atualizar

Copie as mesmas pastas da versão nova, refaça os trechos marcados com `PROSA` (`git diff` entre as
duas versões do arquivo mostra todos), acerte `WHISPER_VERSION` em `native/CMakeLists.txt` e rode os
testes de `tests/modelo.rs` com um modelo turbo e um small.
