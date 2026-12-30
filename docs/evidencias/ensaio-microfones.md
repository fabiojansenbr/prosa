# Ensaio de microfones · 2.4 e 2.9

[Checklist](../PRD-evolucao-do-prosa.md) · [Corte da fala](005-captura.md) · [Perfil de voz](007-preferencias.md) · [Teste do modelo Preciso](preciso.md)

**Pendente de teste físico.** O comparador permite escutar a mesma frase com a espera fixa de 150 ms e com a nova espera adaptativa. Só abre a entrada escolhida quando a pessoa digita G e confirma. Não instala o Prosa, não altera o perfil existente, não cola texto e não grava arquivos de áudio. O processamento usa o Whisper local na CPU. As frases transcritas aparecem no terminal e podem permanecer na rolagem dele. Use as frases de teste sem dados pessoais.

## Quando estiver no computador

O roteiro atual usa o comparador com a opção **T**. A versão antiga do ZIP r2 permite comparar os cortes originais. Se o menu de reprodução não oferecer **T**, use a [compilação atual](#reprodução-técnica) para verificar o ganho.

1. No Omarchy x86_64, salve o arquivo de validação no computador. Na pasta do download, rode `bash validar-prosa-omarchy.sh` na conta habitual, sem sudo. O teste usa o modelo mais preciso do catálogo instalado na pasta padrão. Para apontar outro, passe o caminho do arquivo como único argumento.
2. Escolha o número do microfone e pressione Enter. Somente quando estiver pronto, digite **G** e pressione Enter. Aguarde o aviso de gravação. Diga **“A última palavra é café”**. Pressione Enter ao terminar “fé”. O teste abandona a captura se não houver resposta em 12 segundos. Ctrl+C encerra o processo.
3. Digite **F** e Enter para ouvir o corte fixo. Depois use **A** e Enter para ouvir o adaptativo. Verifique se o “fé” está completo nos dois. Confira também ruído, distorção e a transcrição de cada versão. **S** e Enter confirmam que ouviu os dois completos e permitem a adaptação em memória. Enter sem letra descarta a tentativa.
4. Repita com voz baixa, depois com uma pausa de um segundo após “palavra” e meio segundo de silêncio após “café”. Compare **A** com **T** na mesma tentativa. **A** reproduz o corte adaptado original. **T** reproduz uma cópia com o ganho inicial do perfil, limitado ao intervalo de −1 a 1 por amostra quando há amplificação. Comece com volume de saída baixo. **T** é opcional e não vale como confirmação de **F** ou **A**. Teste **B** para desligar o reforço e novamente para ligar.
5. Se houver um segundo microfone, conecte-o e use **L** para atualizar a lista. Repita os passos nele. Volte ao primeiro sem encerrar a sessão. Os ajustes devem ficar separados. **R** limpa os dois perfis. Enter no menu encerra e descarta as medidas da sessão.

O perfil só aprende de confirmações com fala suficiente e texto nos dois cortes. A verificação de picos usa os canais de entrada antes de misturar e reamostrar o sinal. Uma amostra próxima do limite já impede a atualização por precaução. Se um corte ficar sem texto, ainda é possível ouvir os dois. No primeiro uso de cada entrada e após redefinir, espere ganho inicial de 1× e margem inicial de 150 ms. Se o dispositivo selecionado sumir, o ensaio deve parar em vez de trocar de entrada.

O programa confere se a saída recebeu todas as amostras e se o sistema notificou algum erro. Uma saída muda ou o volume baixo ainda exigem conferência pessoal. Se não conseguir ouvir bem, descarte a tentativa.

O comparador simula o tratamento de ganho do [ditado ao vivo](../../crates/prosa/src/capture.rs) depois de fechar o microfone. Mostra o nível eficaz (RMS) antes e depois e separa as saturações causadas pelo ganho das que foram evitadas. A [R12](030-ganho.md) também informa quando o ditado usaria a gravação original para a leitura final. Com reforço desligado, espere ganho de 1×, níveis iguais e ambos os contadores zerados. Os picos na entrada são verificados à parte. As transcrições **F** e **A** usam o ganho calculado sobre cada áudio inteiro. **T** serve para escuta e não executa a transcrição em tempo real.

## O que registrar

Para cada tentativa, anote o sistema, a entrada, o reforço, a pausa, o ganho inicial, os níveis RMS, as saturações causadas e evitadas, a diferença de duração, a presença da sílaba final em cada reprodução e qualquer distorção. Se o corte fixo também estiver incompleto, repita soltando um pouco mais tarde. Se apenas o adaptativo perder a sílaba, interrompa o aceite e registre a ocorrência.

- **Menor** indica áudio adaptado mais curto. Para comprovar redução com a última sílaba preservada, registre pelo menos uma tentativa com diferença negativa e “fé” inteiro em ambos os cortes naquela entrada.
- **Igual** indica amostras idênticas. O comparador usa a mesma transcrição nas duas linhas. Essa tentativa é inconclusiva para a redução.
- **Maior** indica áudio adaptado mais longo, possível com a margem adicional do perfil. Essa tentativa também é inconclusiva para a redução.

Se nenhum corte ficar menor após a repetição com silêncio final, registre a redução como inconclusiva. A diferença de duração não mede o tempo até o aplicativo de destino receber o texto.

O teste usa Enter para marcar a parada. Resta verificar o atalho real, a entrega no aplicativo de destino e o comportamento em cada sistema. Nenhum ensaio automático marca o aceite de hardware.

## Reprodução técnica

O [comparador](../../crates/prosa/src/capture/ensaio.rs) é opcional. A compilação normal do aplicativo não habilita a ferramenta. A partir do código, com o ambiente de compilação do Prosa e a interface prontos, use um terminal interativo.

```sh
cargo run --locked -p prosa --bin prosa --features ensaio-microfones -- --ensaio-microfones
```

Para verificar os três resultados de duração, o ganho neutro e a limitação de picos positivos e negativos com amostras sintéticas, sem acessar dispositivos de áudio ou carregar o Whisper, rode na raiz do projeto

```sh
cargo test --locked -j 2 -p prosa --bin prosa --features ensaio-microfones capture::ensaio::tests
```

O [gerador do pacote](../../scripts/gerar-ensaio) monta o arquivo para Omarchy com um binário que oferece essa opção. O pacote extrai o executável e as licenças em uma pasta temporária, verifica o conteúdo e remove essa pasta ao encerrar normalmente. Não baixa modelos.

### Resultados sem microfone físico

- Em 29/12/2026, os cinco testes do comparador passaram no Mac. As novas verificações distinguiram os três resultados mesmo com diferença de uma única amostra. Em sete amostras sintéticas com ganho de 4×, apenas os picos de −0,4 e 0,4 foram limitados a −1 e 1. Com ganho de 1× as amostras ficaram intactas. A execução ampliada incluiu os cinco testes e mais nove de captura, reprodução e perfil. Todos os 14 passaram sem acesso a dispositivos.
- A matriz de 96 casos usou quatro WAVs, blocos de 10, 20 e 50 ms, soltura no limite do bloco ou 7 ms depois e atraso de zero ou 100 ms. Nos 48 casos em fala e 24 em silêncio com atraso, as amostras coincidiram com a referência de 150 ms. Nos 24 casos de silêncio regular acrescentado, a margem foi de 50 ms para blocos de 10 e 20 ms e de 100 ms para blocos de 50 ms. A prova compara todo o prefixo do áudio e o instante de fechamento.
- Os testes do comparador reproduziram um fluxo de 48 kHz, com margens de 50, 150 e 220 ms e uma referência fixa. Rejeitaram entradas divergentes e dados perdidos. A conversão para reprodução preservou duração e último valor de uma amostra de controle em 16, 44,1 e 48 kHz.
- Em 28/12/2026, a suíte Rust em série no Mac passou com 378 testes aprovados e 35 ignorados por padrão. Em execução separada do aplicativo com a funcionalidade opcional, 111 passaram e três ficaram ignorados. A formatação e o Clippy passaram.
- O pacote para Omarchy foi montado no Arch Linux x86_64 emulado no Mac, em perfil de desenvolvimento com Whisper nativo otimizado. A compilação normal e a do comparador passaram. Conferimos o SHA-256 e a recusa de uma cópia alterada, da execução sem terminal e de uma sessão com `PROSA_TEST_WAV` definido.
- No contêiner isolado, duas fontes virtuais independentes de 48 kHz no PulseAudio receberam [fala3.wav](../../crates/prosa-local/tests/audio/fala3.wav). Na CPU com o modelo Base, os dois cortes de cada tentativa tiveram duração idêntica (6.211,8 ms na primeira e 6.169,0 ms na segunda) e transcrições iguais entre si, inclusive um erro no nome Sicília. Esse ensaio não demonstrou redução da espera. O comparador recusou a confirmação antecipada e completou as duas reproduções em ambas as entradas. Também testamos desistência antes da gravação, alternância do reforço e redefinição de perfis. Nenhum áudio pessoal participou e não houve escuta humana. A simulação não valida a última sílaba em equipamento real.

### Comparador da segunda entrega de 29/12/2026

O arquivo `microfones/validar-prosa-omarchy.sh` do ZIP r2 inclui a
[correção do cliente de áudio](021-interrupcao.md). SHA-256
`68a8dee0dd50a00e6a9bbcb52ced7fa4a28d81d3affb793a3515ab37651b8eac`.
Em um terminal no Omarchy, a partir da pasta `microfones`, confira
`sha256sum -c validar-prosa-omarchy.sh.sha256` antes de iniciar o roteiro
acima. O arquivo requer um modelo local e não instala o aplicativo.

Recompilamos em modo de produção e verificamos as recusas de execução
sem terminal, com arquivo adulterado e com entrada de teste por variável
de ambiente. No Arch x86_64 emulado sem dispositivos físicos, o ensaio
com duas entradas virtuais do PulseAudio, Base Q8_0 e `fala3.wav` passou.
As durações dos dois cortes coincidiram nas duas entradas (6.181,8 e
6.191,7 ms). As transcrições foram iguais, inclusive o erro em “Sicília”.
Também passaram desistência antes de gravar, reforço, rejeição de aceite
antes de reproduzir os dois cortes e redefinição dos perfis. As saídas
foram virtuais. A audição em microfones físicos permanece pendente.

### Comparador R11 · Duas entradas virtuais

Em 29/12/2026 compilamos o comparador em modo de produção no Omarchy x86_64. A suíte com a opção de ensaio passou em 193 testes, incluindo os cinco do comparador, com seis ignorados. O SHA-256 do arquivo `validar-prosa-omarchy.sh` é `5f87319e46211dfb1a32c6413a437c7350cfedc0cca7c1af1f1d0892f90484dd`. Conferimos também o binário interno e as três licenças.

Repetimos a execução em Arch x86_64 emulado, com Base Q8_0 na CPU, PulseAudio e entradas virtuais de 48 kHz, sem rede nem dispositivos físicos. Usamos [fala3.wav](../../crates/prosa-local/tests/audio/fala3.wav), primeiro com amplitude dividida por 16 e pausa de 600 ms, depois na amplitude original.

| Entrada | Ganho inicial | Margem | Fixa | Adaptada | Resultado |
| --- | ---: | ---: | ---: | ---: | --- |
| Mesa, voz baixa | 1,00× | 150 ms | 6.814,9 ms | 6.814,9 ms | Igual, inconclusivo |
| Fone, voz normal | 1,00× | 150 ms | 6.203,6 ms | 6.157,7 ms | Menor em 45,9 ms |
| Mesa, voz normal | 5,20× | 185 ms | 6.190,2 ms | 6.225,2 ms | Maior em 35,0 ms, inconclusivo para redução |

O perfil da Mesa foi recuperado e ficou separado do Fone. A mudança brusca de volume expôs um limite. Na última rodada, não havia saturação na entrada, mas a simulação do ganho ao vivo elevou o RMS de 0,10252 para 0,40953 e limitou 8.871 amostras. Isso pode distorcer a voz. A opção **T** permite ouvir esse efeito. O reforço pode ser desligado com **B** e os perfis podem ser redefinidos com **R** durante o ensaio. A R11 manteve a regra de ganho do produto.

As nove reproduções virtuais T, F e A foram concluídas. As nove tentativas de confirmar sem ouvir os dois recortes originais foram recusadas. Também passaram as verificações de desistência, redefinição dos perfis e recusa de execução com pacote alterado, sem terminal ou com entrada de teste injetada. Nos três pares os textos coincidiram, com erros em “Sicília” e, na fala baixa, também em “Mediterrâneo”. O reconhecimento usou o tratamento da frase completa. O PCM de **T** foi avaliado separadamente.

Os 45,9 ms são uma diferença entre os recortes de uma amostra. A latência até o editor, a última sílaba e o efeito acústico do ganho em microfones físicos continuam pendentes.

### Comparador R12 · Ganho e duas entradas virtuais

O [controle de ganho](030-ganho.md) entrou no aplicativo e no comparador. A compilação Arch x86_64 sob Rosetta passou em 32 testes suplementares de captura e perfil. O caso que depende de modelo passou separadamente com Small nas três plataformas testadas, Arch x86_64 emulado, Arch ARM e Mac. O SHA-256 de `validar-prosa-omarchy.sh` é `c289d3bb42e099d66ee418fa9a2bf9a8c1ed6c5afa6324d76dc91052e4a7b82f`. Verificamos o arquivo, o executável interno e as três licenças antes do ensaio.

Em Arch x86_64 emulado, repetimos a sequência da R11 com duas fontes virtuais de 48 kHz, sem dispositivos físicos e sem rede. O perfil da Mesa aprendeu o ganho e a pausa da gravação baixa. A entrada Fone começou com os valores padrão. Ao retornar à Mesa, o comparador recuperou os valores da primeira rodada.

| Entrada | Ganho inicial | Margem | Fixa | Adaptada | Saturações evitadas |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mesa, voz baixa | 1,00× | 150 ms | 6.798,4 ms | 6.798,4 ms | 0 |
| Fone, voz normal | 1,00× | 150 ms | 6.151,1 ms | 6.151,1 ms | 0 |
| Mesa, voz normal | 5,18× | 185 ms | 6.167,9 ms | 6.125,8 ms | 8.804 |

Nenhum ganho acrescentou saturação. Na última rodada, o nível RMS passou de 0,10347 para 0,17989. O aviso de releitura apareceu e a diferença de duração foi de −42,1 ms. Os dois recortes das rodadas anteriores foram iguais. Os relógios de captura variam entre execuções. Para comparar as versões nas mesmas amostras, use os [resultados com arquivos fixos](030-ganho.md).

As reproduções F, A e T, a recusa de confirmar antes de ouvir F e A, a desativação do reforço e a redefinição dos perfis passaram no ensaio automatizado. O Base preservou “mar Mediterrâneo” e errou “Sicília”. O teste virtual não confirma a última sílaba ao ouvido. Os itens 2.4 e 2.9 continuam abertos.
