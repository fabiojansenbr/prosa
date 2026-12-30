# R14 · Medição por dispositivo e instaladores do Windows

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios de plataforma](../../specs/021-plataformas.md) · [Critérios de instalação](../../specs/024-pacotes.md)

29/12/2026 · A R14 reúne os testes que faltavam no pacote do Windows. O Mac M2 rodou os testes do medidor com o binário nativo do macOS e as simulações com PowerShell 7.6.5. A execução em Windows x64, inclusive em PowerShell 5.1 e no Windows Sandbox, continua pendente. Os aplicativos de uso diário não mudaram nesta revisão.

## Qual pasta usar

| Pasta | Ambiente | Como iniciar depois de conferir o ZIP e as somas no guia de cada pasta |
| --- | --- | --- |
| `motor-windows-x64` | Windows x64 nativo, conta de teste, sem elevação | No PowerShell, execute `./comparar.ps1`. Guarde o relatório e confira se todas as placas esperadas aparecem. |
| `instaladores-windows-x64` | Preparação no Windows e instalação somente no Windows Sandbox | Execute `./preparar-instaladores.ps1`. Revise o XML e abra o arquivo gerado na mesma máquina. Não inicie os instaladores diretamente. |
| `diagnostico-windows-x64` | Outra sessão do Windows Sandbox | Siga o [roteiro do editor](021-editor-windows.md). O teste de edição usa uma área de transferência isolada. |

O medidor usa apenas a gravação pública incluída, sem capturar voz. O pacote inclui Small Q8_0, a mesma versão do catálogo do Prosa, com o [aviso de licença do Whisper](https://github.com/openai/whisper/blob/main/LICENSE). Os instaladores são os das versões publicadas 0.3.0 e 0.3.1. Não instalam a revisão em desenvolvimento.

## Quando uma medição deve ser descartada

O [medidor](../../crates/prosa-local/examples/medir.rs) agora lista identificadores em JSON com `--dispositivos`. Confere o dispositivo após aquecer, antes de cada leitura e depois de obter o texto. Um erro do motor interrompe a operação. Descarte o lote do dispositivo se o processo terminar com erro, mesmo que já haja uma linha válida. O [comparador](../../scripts/testes-windows/comparar.ps1) só aceita as duas leituras juntas. Ele usa um processo por dispositivo e não confunde duas placas do mesmo modelo com identificadores distintos.

| Controle | Comportamento anterior | R14 |
| --- | --- | --- |
| Pedido de placa Vulkan inexistente no M2 | Escolheu Metal e terminou com sucesso | Recusou sem gravar medida |
| Um segundo de silêncio | Registrou a mensagem de erro como transcrição | Recusou sem gravar medida |
| Falha de Metal no aquecimento | Gravou a CPU | Recusou sem gravar medida |
| Falha de Metal no ditado | Gravou Metal no JSON e CPU no resumo | Recusou sem gravar medida |
| Metal sem falha | Dispositivo disponível | JSON e resumo indicaram Metal |

A [verificação independente](032-troca.json) usou cópias temporárias do medidor com a mesma biblioteca e duas threads. O recurso de teste `Options.break_gpu_after` foi configurado com `Some(1)` para falhar durante o aquecimento e `Some(3)` para falhar na leitura da fala. O código entregue usa as opções normais.

## Mesma gravação, duas tentativas

O [relatório](032-motor.json) contém duas rodadas com [fala3.wav](../../crates/prosa-local/tests/audio/fala3.wav) do Common Voice em português. Em ambas, as quatro transcrições coincidiram com “A Sicília é a maior ilha do mar Mediterrâneo.” Os tempos em milissegundos medem do fim do envio da fala até o texto, sem colagem.

| Rodada no Mac | CPU | Metal |
| --- | --- | --- |
| Binário diretamente, Metal primeiro | 479 e 2.757 | 132 e 205 |
| Mesmo binário pelo comparador PowerShell, CPU primeiro | 174 e 213 | 97 e 133 |

A carga do sistema variou e houve outras tarefas simultâneas. Duas tentativas por dispositivo são úteis para conferir a entrega do texto. Não permitem estimar ganho de velocidade ou p95. No teste PowerShell usamos um binário Mac chamado `medir.exe` para exercitar o roteiro, com pasta contendo espaços, acentos e `&`. A soma desse arquivo no relatório difere da soma do executável Windows.

O compilador gerou o medidor Windows x64 com a biblioteca CPU e Vulkan da [compilação cruzada](029-windows.md). A inspeção confirmou PE32+ de console, bibliotecas importadas e 1.577 módulos de GPU idênticos aos da biblioteca, com as mesmas três exclusões de `add1` do aplicativo. A presença desses módulos não comprova o funcionamento de nenhum driver. Os 20 [casos do comparador](../../scripts/testes-windows/testar-comparacao.ps1) passaram com um simulador, incluindo duas GPUs com nomes parecidos, CPU única, erro de processo, divergência de dispositivo, arquivos alterados e resultados incompletos. O roteiro compara palavras e preserva divergências de transcrição no relatório para revisão.

## Instalação e reversão

O [preparador PowerShell](../../scripts/testes-windows/preparar-instaladores.ps1) valida as quatro entradas, copia apenas esses arquivos para um diretório temporário e verifica as cópias. Gera a configuração do Windows Sandbox com um mapeamento somente para leitura. Rede, área de transferência compartilhada, câmera e microfone ficam desativados. A preparação não abre o Sandbox. A sessão precisa ter WebView2 e permitir a execução do roteiro local.

Os dois NSIS, o manifesto e o roteiro conferiram com as saídas do [gerador em Python](../../scripts/ensaio-pacotes-windows.py). O [controle do XML](../../scripts/testes-windows/testar-instaladores.ps1) passou com finais de linha LF e CRLF, além de 12 recusas. A [simulação](032-instaladores.json) preservou seis arquivos sintéticos e recusou 43 alterações indevidas. Também passaram os dois testes de reconstrução do desinstalador e as dez recusas do preparo do editor. Nenhum instalador foi executado nesses controles.

## Repetir as verificações locais

Na raiz dos fontes, em macOS com Python 3, PowerShell 7 e dependências do Cargo disponíveis, ajuste `kit` para o caminho extraído. O primeiro ensaio PowerShell usa um simulador Python em macOS ou Linux. O pacote de uso em Windows dispensa Python.

```sh
kit=/caminho/instaladores-windows-x64
tmp=$(mktemp -d)
cargo test --offline --locked -p prosa-local --example avaliar --example medir
pwsh -NoProfile -File scripts/testes-windows/testar-comparacao.ps1
python3 -B scripts/ensaio-pacotes-windows.py "$kit/entradas" "$kit/entradas" --controles --sandbox "$tmp/modelo"
pwsh -NoProfile -File scripts/testes-windows/testar-instaladores.ps1 -Modelo "$tmp/modelo"
```

Para encerrar 5.1 faltam as medições nativas no Windows e os testes de hardware e interação reais. Para 5.4 falta executar os instaladores no Windows Sandbox e repetir os ciclos com os pacotes finais da próxima versão.
