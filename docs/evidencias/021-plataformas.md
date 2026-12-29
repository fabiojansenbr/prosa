# 5.1 · Matriz de plataformas

[Critérios](../../specs/021-plataformas.md) · [Teste físico adiado](ensaio-microfones.md) · [Distribuição](024-pacotes.md)

Rodadas de 28 e 29/12/2026, base 0.3.1 com alterações locais. Nenhuma verificação abaixo exigiu gravar o ambiente, acionar os atalhos do usuário ou alterar sua instalação.

| Ambiente | Verificado | Falta validar |
| --- | --- | --- |
| macOS 26.5.2, arm64, Apple M2, 24 GiB | Transcrição Small Q8_0 na CPU e Metal. [Calibração com Base](006-motor.md). Compilação nativa e [ensaio dos pacotes](024-pacotes.md). [Filtro do ScreenCaptureKit com dados de teste](016-captura-app.md). | Permissão, isolamento entre dois aplicativos em execução, microfones, eco, atalho e colagem em editor real. |
| Omarchy x86_64, Core Ultra 9 275HX | [Leitor de vocabulário](009-vocabulario.md) e [eco em CPU na R8](017-eco-r8.md) em módulos isolados. PipeWire 1.6.12 e WirePlumber 0.5.19, uma entrada e quatro saídas físicas detectadas. Transcrição com CPU, Intel Graphics ARL e GeForce RTX 5070 Laptop via Vulkan. [20 aberturas de captura virtual no CPAL](021-linux.md#interrupção-da-espera-de-áudio) com sinal. [19/19 casos do pacote corrigido](021-interrupcao.md#omarchy-nativo) em contêiner nativo com Sway e áudio virtual. [234 tentativas por compilação](025-colagem.md#repetição-no-omarchy-com-a-correção-de-captura) para medir latência e erros em CPU. [114 de 117 entregas no prazo na RTX](025-wayland.md#omarchy-com-rtx) com o Preciso na R4. Edição e desfazer no Writer passaram em sessão isolada. | Teste no desktop com troca de fontes, microfones e colagem. |
| Arch x86_64 emulado | [Pacote corrigido no Sway](021-interrupcao.md). 7/7 casos de comandos e 11/11 casos essenciais com cada servidor. Regressão de interrupção aprovada com ambos. | Taxa de ocorrência de interrupções em uso real e tempo até silenciar em equipamento físico. |
| Linux ARM isolado | [Sessão virtual com GTK, Sway e PipeWire](021-linux.md). AT-SPI simulado também em D-Bus privado, compositor e clipboard de teste. Nova leitura do campo após preparar o clipboard. 13 cenários de entrega, incluindo tecla modificadora, seleção trocada, senha, troca de PID, título, cancelamento e restauração. | Confirmar suporte dos aplicativos do usuário ao AT-SPI e à identificação de campos. |
| Windows x86_64 | Compilação cruzada de módulos, [inspeção dos dois NSIS, dos executáveis x64 e dos desinstaladores, com 37 recusas na simulação](024-windows.md). | Aplicativo nativo, instalação NSIS, GPU, som, foco, seleção e colagem em máquina Windows. |

A [R9](026-primeiro-ditado.md) passou nos 19 casos virtuais no Omarchy nativo, incluindo edição em 565 ms até o estado ocioso. O mesmo pacote passou nos 29 casos simultâneos sob emulação, com 34,09 s para a edição. Consulte os [resultados por arquitetura](025-pacotes-r9.json).

Na [verificação dos editores da R9](027-editores.md), passaram dois conjuntos de seis casos do Writer no Omarchy e quatro controles do GTK 4 em emulação. O [AppKit](021-editor-mac.md) passou em dez repetições dentro do processo de teste. O [editor Win32](021-editor-windows.md) foi compilado para Windows x64 em um projeto isolado e aguarda execução no Windows Sandbox.

O [comparador da R14](032-windows.md) mede a mesma gravação na CPU e em cada GPU que o motor identificar. A validação com Metal comprovou a recusa de uma troca de dispositivo. Os testes em Windows continuam pendentes.

A [R11](029-windows.md) inclui o executável do aplicativo e o editor com o núcleo completo para Windows x64. A compilação cruzada e as simulações passaram no Mac. A execução no Windows Sandbox e os testes com dispositivos reais seguem pendentes.

A [R10](028-cancelamento.md) separa a falha do motor de um cancelamento anterior. O [controle de bandeja](../../scripts/e2e-linux/README.md#registro-da-bandeja-no-wayland) distingue o aviso de escala do GTK em sessão sem serviço de bandeja do registro do ícone no serviço de teste.

## Apple M2 com Small Q8_0

Executamos o exemplo de produção [medir](../../crates/prosa-local/examples/medir.rs) já compilado, em português, duas vezes por dispositivo, sem dicas, com o mesmo [WAV público](../../crates/prosa-local/tests/audio/fala3.wav). As quatro saídas foram “A Sicília é a maior ilha do mar Mediterrâneo.” O motor informou `metal:Apple M2` nas duas primeiras medidas e `cpu` nas demais. A espera após 3,92 s de fala foi 108 e 98 ms em Metal, 274 e 219 ms na CPU. Havia outras tarefas em execução. A amostra verifica os dispositivos e o resultado em um áudio. O tempo até a colagem permanece sem medição.

```sh
for aparelho in auto cpu
do
  cargo run --locked --release -p prosa-local --example medir -- "$PROSA_TEST_MODEL" crates/prosa-local/tests/audio/fala3.wav --aparelho "$aparelho" --vezes 2 --idioma pt
done
```

## Omarchy com Large V3 Turbo Q8_0

Primeiro medimos o motor público na árvore `345fdd672d28bb845a411e2678e219cd4f2e09ac` de `crates/prosa-local`, compartilhada pela 0.3.1 e por `c4f7db0`. Depois aplicamos as alterações locais do motor em uma cópia temporária e recompilamos em modo de produção. Esta primeira comparação antecede a correção de encerramento. O WAV foi [fala1.wav](../../crates/prosa-local/tests/audio/fala1.wav), em português, com 3,5 s de fala. A configuração foi equilibrada. O registro do motor confirmou Vulkan0 na Intel e Vulkan1 na NVIDIA. Nenhum teste acessou o microfone ou a área de transferência do Omarchy.

| Aparelho | Lote, motor público | Lote, motor em desenvolvimento | Fim da fala até o texto, motor em desenvolvimento |
| --- | ---: | ---: | ---: |
| Core Ultra 9 275HX | 979 ms | 976 ms | 1.000 ms |
| Intel Graphics ARL | 644 ms | 640 ms | 671 ms |
| GeForce RTX 5070 Laptop | 47 ms | 42,58 ms | 43,27 ms |

As 27 transcrições por versão coincidiram. O lote mede a mediana de cinco chamadas aquecidas a `Engine::transcribe` após descartar a primeira. A última coluna usa a mediana de três reproduções em tempo real com o exemplo `medir`. Os 22,92× no lote comparam a RTX com a CPU no mesmo código. O ensaio não demonstra aceleração de 22,92× em relação à versão anterior e não inclui abertura do modelo ou colagem. A primeira rodada na NVIDIA levou 3,94 s para abrir e 2,58 s para aquecer.

No motor em desenvolvimento, 53 testes padrão e 14 opcionais passaram. Um teste de encerramento abrupto, `leaving_at_any_moment_is_clean`, reproduziu SIGSEGV em um processo filho 20 ms após disparar uma thread de abertura com Vulkan nas duas GPUs e passou na CPU. A [documentação do motor](../../crates/prosa-local/INTEGRACAO.md) já registrava o sintoma em NVIDIA. Esse teste chama `std::process::exit` diretamente e não reproduz o fluxo normal de fechamento do aplicativo, que chama `local::shutdown`.

## Encerramento do motor

A [R6 no Omarchy](025-releitura.md#omarchy-com-rtx-5070-laptop) também exercita o retorno
normal do avaliador depois de fechar o modelo. Esse caminho é diferente do pedido
explícito de saída durante a abertura medido abaixo.

O controle em `c4f7db0` sem alterações reproduziu a falha aos 20 ms em ambas as GPUs. O driver registra rotinas de destruição durante a descoberta das placas e pode executá-las antes da liberação do Whisper pelo `atexit`. No Linux com Vulkan, a [ponte](../../crates/prosa-local/native/shim.cpp) agora tenta finalizar o uso nativo antes da chamada a `exit`. O [intermediário de ligação](../../crates/prosa-local/native/exit.cpp) repassa o código original. A leitura do modelo também deixou de simular a leitura de um bloco grande sem avançar no arquivo durante o encerramento.

No primeiro ensaio da correção, a sequência de dez tempos de saída, entre 0 ms e 8 s, passou na CPU e nas duas GPUs. O caso específico de 20 ms passou mais dez vezes por dispositivo. Um consumidor que solicitou saída com código 37 preservou esse valor. O teste original permaneceu inalterado. A correção não trata sinais fatais nem garante a saída de um driver travado.

No fechamento normal, o [grupo de motores](../../crates/prosa-local/src/engine.rs) fecha o canal de pedidos, cancela o processamento pendente e aguarda cada thread, mesmo que o Assistente ou o teste de transcrição ainda retenha uma referência. O [ensaio com modelo](../../crates/prosa-local/tests/modelo.rs) espera o primeiro texto parcial e mantém o canal de áudio aberto durante o encerramento. A abertura e o registro são protegidos pela mesma trava em [prosa-core](../../crates/prosa-core/src/local.rs).

Para repetir, use o caminho de um modelo instalado em `PROSA_TEST_MODEL` e o identificador do aparelho em `PROSA_TEST_DEVICE`. Execute uma vez por dispositivo, conferindo o dispositivo efetivo com o exemplo `medir` antes da rodada.

```sh
cargo test --locked --release -p prosa-local --test modelo -- --ignored --test-threads=1 \
  leaving_at_any_moment_is_clean shutdown_joins_a_model_even_when_the_audio_sender_is_alive
```

### Repetição com o código final no Omarchy

Validamos a composição dos fontes por SHA-256 e recompilamos em modo de produção, sem rede externa. A suíte padrão de `prosa-local` passou em 54 testes, com 19 optativos ignorados por padrão. Os dois ensaios de encerramento foram executados em separado no Core Ultra 9, na Intel Graphics e na RTX 5070 Laptop. As seis execuções passaram, incluindo o teste com parcial ativa e a sequência de dez instantes de encerramento por aparelho.

O teste de integração do Cargo usou um consumidor direto. Com e sem a opção de ligação, a saída preservou o código 37. Apenas o consumidor com a opção incorporou o símbolo `__wrap_exit`. Na [compilação do aplicativo para Linux ARM](021-linux.md), o argumento apareceu no binário do Prosa e ficou de fora do lançador `prosa-cli`.

Em uma nova execução do exemplo `medir` por aparelho, o mesmo Large V3 Turbo Q8_0 e o mesmo WAV deram texto idêntico. A espera do fim da fala ao texto foi **942 ms na CPU, 635 ms na Intel e 45 ms na NVIDIA**. São três observações de conferência. As medianas da tabela acima pertencem à rodada anterior. Não foi feita instalação no Omarchy.

### Cem medições na RTX do Omarchy

Em 28/12/2026, o motor em desenvolvimento transcreveu dois WAVs públicos 50 vezes cada, em séries consecutivas, no Omarchy. Usamos o perfil equilibrado, português, sem dicas, com o modelo Large V3 Turbo Q8_0 aquecido e driver NVIDIA 620.85.02. O log confirmou Vulkan1 na RTX 5070 Laptop nas duas séries. As saídas coincidiram com as referências nas 100 tentativas. As duas frases têm nove palavras cada. As repetições servem para avaliar a variação do tempo, sem ampliar a diversidade da amostra de precisão.

| Entrada | Mediana | p95 | Máximo | Até 300 ms |
| --- | ---: | ---: | ---: | ---: |
| [fala1](../../crates/prosa-local/tests/audio/fala1.wav) | 46,388 ms | 52,618 ms | 57,457 ms | 50/50 |
| [fala3](../../crates/prosa-local/tests/audio/fala3.wav) | 44,086 ms | 56,714 ms | 61,067 ms | 50/50 |
| Conjunto | 45,905 ms | 52,618 ms | 61,067 ms | 100/100 |

O exemplo [medir](../../crates/prosa-local/examples/medir.rs) remove o silêncio final, envia blocos em tempo real e mede a espera pelo texto ao terminar o fluxo. A mediana é a média dos dois tempos centrais. O p95 usa o 48º tempo de cada série ou o 95º do conjunto em ordem crescente. Os números foram calculados antes do arredondamento. A [série em milissegundos](021-rtx.json) preserva a ordem de execução com três casas decimais. A conferência separada reproduziu os percentis e máximos. A medição exclui abertura, microfone, interface e colagem. A [meta de ponta a ponta](025-metas.md) exige observar a escrita no aplicativo de destino.

O SHA-256 do avaliador foi `1548bd08361e70469c9ae4e48a0c3df2f30e82459be57055020d8454015ad30a`. O do modelo foi `317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1`. Para repetir, use um diretório novo para os resultados, o caminho do modelo em `PROSA_TEST_MODEL` e o ID da GPU em `PROSA_TEST_DEVICE`.

```sh
pasta=$(mktemp -d)
for nome in fala1 fala3
do
  cargo run --locked --release -p prosa-local --example medir -- \
    "$PROSA_TEST_MODEL" "crates/prosa-local/tests/audio/$nome.wav" \
    --aparelho "$PROSA_TEST_DEVICE" --idioma pt --soltar 0 --vezes 50 --json "$pasta/$nome.jsonl"
done
```

### Encerramento no Mac

Com o Small Q8_0 no Mac, `leaving_at_any_moment_is_clean` e `shutdown_joins_a_model_even_when_the_audio_sender_is_alive` passaram tanto em CPU quanto em seleção automática. O primeiro encerra o processo durante a abertura do modelo. O segundo verifica se o encerramento aguarda o motor mesmo quando ainda existe um emissor de áudio.

## Permissões no Mac

A consulta passiva `CGPreflightScreenCaptureAccess()` da [prova de captura](016-captura-app.md) e a consulta `AXIsProcessTrusted()` do processo de teste retornaram falso. Não pedimos autorização, não abrimos aplicativos pessoais nem alteramos permissões. O resultado descreve os processos de teste nesta sessão e não determina as permissões de outra instalação do Prosa.

## Próximas verificações físicas

Em cada ambiente, registrar o modelo e o dispositivo efetivo. Repetir o roteiro físico de 2.4 e 2.9 em texto descartável, testar comandos com foco estável e repetir mudando de campo durante a entrega. Confirmar que uma segunda fonte não entra na captura isolada do macOS. No Linux e Windows a fonte do sistema inclui a saída inteira. Usar o [roteiro de sala](017-eco-r8.md#roteiro-de-sala-para-fechar-o-item-44) para comparar fala local isolada, retorno de alto-falantes e fala simultânea, inclusive desde o início da reunião.

Na primeira conferência isolada dos módulos de inserção passaram 26 testes Linux e o Clippy. Treze testes de sessão gráfica ficaram de fora daquela execução. A [rodada no Sway](021-linux.md) exerceu os fluxos gráficos separadamente. No Windows, a biblioteca compilou para MSVC e o Clippy com testes passou nos alvos MSVC e GNU. Os dois testes de seleção e seis de entrega simulada rodaram no Mac.
