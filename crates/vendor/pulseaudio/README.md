# PulseAudio 0.3.2

O cliente usado pelo CPAL pode receber uma interrupção do sistema durante a espera por áudio. A versão 0.3.2 propaga esse erro e encerra a conexão. O ajuste em `src/client/reactor.rs` volta ao início do laço somente se a espera sem prazo retornar `ErrorKind::Interrupted`. Os demais erros continuam sendo propagados.

A cópia veio de `pulseaudio-0.3.2.crate` do registro crates.io, SHA-256 `9ba79a4c6904c987cc31fa50e9b750539404511c2dbd9ce95e5e58444177a21e`, [revisão original](https://github.com/colinmarc/pulseaudio-rs/tree/dc9c95f3d5f9c05fd962e7d0a028233ab42d8abc). Inclui o diretório de fontes e a [licença MIT](LICENSE.md). O manifesto usa as dependências de execução do original e desativa a publicação.

Para retirar a cópia, confirme o tratamento de interrupções na versão compatível com CPAL, remova o patch e a exclusão em `Cargo.toml`, atualize o lock e confira as licenças. Repita os [testes Linux](../../../scripts/e2e-linux/README.md) com os dois servidores de áudio e sem o controle que altera a espera.
