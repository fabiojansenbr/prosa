# 3.1 · Modo desenvolvedor

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios de aceite](../../specs/008-desenvolvedor.md) · [Guia](../INSTALACAO.md#modo-desenvolvedor-na-versão-em-desenvolvimento)

## O que mudou

- Ditar nomes de variáveis exigia acertar os espaços e a caixa à mão → uma instrução por vez produz camelCase, snake_case ou PascalCase.
- Pontuação, caminhos, endereços e bibliotecas dependiam da revisão → um [formatador local](../../crates/prosa-core/src/text/developer.rs) transforma a instrução em texto. Os [caminhos e endereços](../../crates/prosa-core/src/text/developer/address.rs) preservam caixa e zeros. Uma biblioteca pode usar uma grafia cadastrada no dicionário, sem adivinhar nomes parecidos.
- O uso é opcional → o [controle em Estilo](../../ui/src/components/ModoDesenvolvedor.svelte) começa desligado. O modo Literal e o limite de palavras têm prioridade. Com o limite padrão de cinco palavras, comandos como “código símbolo seta” ficam literais. Escolher “nenhum ditado” remove esse limite também para frases comuns.
- O [fluxo de ditado](../../crates/prosa/src/pipeline.rs) conserva a transcrição bruta quando o histórico está ativo. Uma instrução reconhecida não passa por revisão nem ensina estilo. As preferências de voz, retenção e dicionário permanecem independentes.

## Alcance

Até 512 bytes e 16 palavras por identificador. O modo aceita uma instrução explícita no início da fala, em português, inglês ou espanhol. Se reconhecer a categoria e não puder interpretar o conteúdo, mantém a fala. Frases sem o prefixo e a categoria reconhecidos, inclusive por erro do transcritor, ainda podem seguir para a revisão habitual. A opção não torna local um provedor remoto de transcrição.

O Prosa escreve texto. Não acessa os caminhos, não abre links e não executa o código. Os endereços aceitam HTTP ou HTTPS, com HTTPS por padrão. Não há verificação de existência de arquivos, domínios ou dependências. Confira nomes e caminhos antes de usar.

## Ensaio de voz sintética

No Mac M2 com macOS 26.5.2, geramos 14 instruções e um controle em português com a voz Luciana, a 160 palavras por minuto, sem microfone. O [leitor de WAV](../../crates/prosa-local/examples/avaliar.rs) processou os mesmos arquivos PCM mono de 16 kHz e 16 bits com perfil Equilibrado e sem dicas extras. Usamos Base e Small na CPU e o Preciso com Metal, confirmado pelo [procedimento do ensaio anterior](preciso.md). Comparamos a saída do formatador com a referência exata, desconsiderando o limite de palavras, como na opção “nenhum ditado”. Não houve revisão por IA, colagem ou interação com a instalação do Omarchy.

- Os 14 comandos escritos corretamente produziram as 14 saídas esperadas. A frase de controle continuou como ditado comum.
- Com as transcrições de áudio, o Preciso acertou 11 de 14, o Small acertou 4 e o Base acertou 1. Nenhum dos três acionou o formatador na frase de controle. É uma amostra de uma voz sintética com dois conjuntos de frases relacionados, incluindo alternativas escolhidas após a primeira rodada. Não estima a taxa de acerto na voz do usuário.
- O Preciso trocou “venda” por “vinda” nas duas variações de PascalCase e não transcreveu corretamente o caminho para main.rs. O formato não recupera dados que o transcritor perdeu. A palavra “código” precedida de artigo ficou fora da gramática para preservar o ditado comum. Dicas gerais de programação foram avaliadas à parte e não foram ativadas.
- [Transcrições e resultados por comando](008-audio.json). Um valor nulo na saída indica que o formatador devolveu o controle ao fluxo habitual. Uma saída igual à transcrição indica que a instrução ficou literal.

## Verificações

- Os exemplos da interface em três idiomas foram confrontados com as saídas do Rust. Cobertura de erros inclui nomes conflitantes, domínio inválido, números com zeros, ditados incompletos e duas instruções juntas.
- Testes com banco temporário, reconhecimento simulado e revisão que falha se chamada cobrem o caminho compartilhado pelo ditado e pela repetição com e sem áudio. Conferimos texto bruto, resultado, ausência de aprendizado de estilo, regra por aplicativo, limite curto e mudança de preferência em andamento. Uma configuração anterior carregou com a opção desligada e a nova escolha sobreviveu à serialização. Não há alteração do esquema do banco nesta etapa.
- Na interface, 50 testes passaram com 24 temas do Omarchy disponíveis, além de 92 fluxos com ponte simulada e quatro fluxos específicos repetidos no WebKit. Doze combinações de idioma, tema e largura de tela passaram em acessibilidade automatizada, rolagem e console. Forçar o salvamento a desligar a opção fez o teste falhar. A versão correta passou. Compilação da interface e análise do Svelte sem erros.
- A revisão independente detectou pontuação após a categoria, falso reconhecimento em frases longas, comandos consecutivos e bibliotecas com espaços no dicionário. Reproduzimos a falha com “Código URL. exemplo ponto com barra interno.” e o nome incorreto em “Código camel case nome código símbolo seta”. Após a correção, o primeiro produz `https://exemplo.com/interno` e o segundo fica literal. A segunda conferência confirmou os quatro ajustes e levantou outra variação de pontuação. Incluímos reticências, interrogação e exclamação nos testes de regressão.

## Regressão

A validação ocorreu no Mac. A primeira execução de `cancel_and_timeout_kill_the_whole_tree` não encontrou o arquivo com o identificador do subprocesso depois de um prazo de um segundo, enquanto outra compilação ocorria. O teste passou isolado e em série, sem alterar seu prazo nem as asserções. Antes e depois do último ajuste de pontuação, cada rodada completa teve 393 testes Rust aprovados e zero falhas com o recurso de linha de comando ativo. Os 35 casos ignorados por padrão incluem integrações externas e testes que dependem de modelos, credenciais ou dispositivos. A compilação do aplicativo, o Clippy com avisos tratados como erros, a formatação e a verificação de espaços passaram.

As condições do ensaio não cobrem ditado em hardware físico, inserção em um editor real, Linux ou Windows. O item 3.1 é uma mudança na versão em desenvolvimento. Os testes físicos pendentes na fase 2 permanecem em aberto.

## Repetição dos testes

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --features prosa/cli -- -D warnings
RUST_TEST_THREADS=1 cargo test --locked --workspace --features prosa/cli
cargo build --locked --workspace --features prosa/cli
npm --prefix ui run check
npm --prefix ui test
npm --prefix ui run build
npm --prefix ui run fluxos
```

Para incluir todos os temas, defina `OMARCHY_THEMES` com a pasta de temas do Omarchy. Para repetir as frases de referência no macOS, use cada campo `fala` como argumento de `say -v Luciana -r 160 -o amostra.aiff`, converta com `afconvert -f WAVE -d LEI16@16000 -c 1 amostra.aiff amostra.wav` e use o leitor de WAV em português. Aplique `prosa_core::text::developer_text` à transcrição com dicionário vazio. Compare a saída com o campo `esperado`. As versões de voz e do modelo podem alterar a transcrição.
