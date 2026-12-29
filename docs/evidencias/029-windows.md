# R11 · Colagem e validação em Windows x64

[Plano](../PRD-evolucao-do-prosa.md) · [Execução no Windows Sandbox](021-editor-windows.md) · [Instalação e reversão](024-windows.md) · [Medições](029-windows.json)

29/12/2026 · Compilação cruzada no Mac M2. **Pendente de execução nativa no Windows.** O pacote de avaliação contém o Prosa, o editor de teste, a DLL do carregador WebView2 e as licenças. O instalador NSIS é uma verificação separada. A versão continua em desenvolvimento sobre a base 0.3.1.

## Área de transferência

O código do Windows chamava `OpenClipboard` sem informar uma janela. Segundo a [documentação da Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-openclipboard), nessa condição `EmptyClipboard` deixa o conteúdo sem proprietário e a gravação com `SetClipboardData` pode falhar.

Agora a [integração do Prosa](../../crates/prosa-platform/src/windows.rs) cria uma janela de mensagens invisível por operação e a mantém até fechar a área de transferência. O usuário pode copiar outro conteúdo enquanto o Prosa espera o foco estabilizar, as teclas serem soltas ou o campo consumir o texto. Por isso o programa confere a janela proprietária e o [número de sequência](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getclipboardsequencenumber) antes de enviar o atalho. Confere novamente depois de obter acesso exclusivo para restaurar o conteúdo anterior. Se a cópia tiver mudado, preserva a nova. Se não conseguir reabrir a área de transferência, não força a restauração.

A conferência anterior ao atalho não torna atômica a leitura pelo aplicativo de destino. Uma cópia após o envio das teclas ainda pode alterar o texto lido pelo campo. O teste com cópia concorrente no editor exige que o campo já tenha recebido a colagem antes de fazer a segunda cópia.

### Testes da lógica sem acessar a área de transferência pessoal

Em uma cópia temporária extraímos as funções de janela, colagem e restauração de `windows.rs`. Substituímos a API do Windows e a leitura e escrita dos blocos de memória por um estado em memória. A simulação passou nos seis casos abaixo.

| Condição | Resultado |
| --- | --- |
| Colagem normal | Conteúdo anterior restaurado |
| Cancelamento após a preparação | Atalho não enviado e conteúdo anterior restaurado |
| Nova cópia enquanto o atalho espera | Entrega recusada e nova cópia mantida |
| Nova cópia entre o fechamento e a leitura da sequência | Mudança de proprietário detectada e entrega recusada |
| Nova cópia ao reabrir para restaurar | Nova cópia preservada |
| Falha ao escrever o texto provisório | Erro devolvido e conteúdo anterior restaurado |

Repetimos com quatro alterações intencionais, uma por vez. Retirar a janela provocou seis falhas. Remover a conferência do proprietário provocou uma. Retirar a conferência após reabrir provocou outra. Omitir a checagem antes da colagem provocou duas. A simulação não representa o agendamento de eventos do Windows, a UI Automation ou o comportamento de aplicativos externos. O [editor de teste](../../scripts/testes-windows/editor.rs) e os testes ignorados que exigem a área de transferência real cobrem parte dessas diferenças quando executados no Windows.

### Perfil de instalação

Repetimos o ciclo simulado 0.3.0 → 0.3.1 → 0.3.0 com os dois instaladores originais inspecionados localmente. Seis arquivos do perfil foram preservados. As [43 alterações inválidas](024-windows.md) foram recusadas, inclusive a perda da biblioteca do Assistente ou de um modelo. Nenhum instalador foi executado no Mac.

## Como foi compilado

Usamos a árvore de desenvolvimento, `Cargo.lock`, Rust 1.95.0 com o alvo `x86_64-pc-windows-gnu`, Zig 0.17.1 para C e C++, ferramentas LLVM 22 de recursos e bibliotecas de importação e a interface compilada da R10. A compilação foi feita offline em pasta temporária. O editor é um exemplo de `prosa-platform` ligado ao núcleo do projeto. A checagem Rust incluiu o aplicativo, o núcleo, a plataforma, o motor local e os testes. Em um recorte independente da plataforma também conferimos os tipos em MSVC, com Clippy exigindo zero avisos.

O CMake compilou o motor nativo separadamente para x64. A configuração do Cargo para `prosa_whisper` recebeu os caminhos e bibliotecas estáticas pelo mecanismo de substituição do script de compilação da dependência nativa. O ligador recebeu os arquivos de importação de `windows.0.53.0` e `WebView2Loader.dll` dos pacotes do Cargo. A primeira compilação do aplicativo com CPU permitiu verificar a ligação do código Rust com o motor e conferir as importações do arquivo PE. O perfil otimizado de teste usa nível 2, 16 unidades de geração de código e LTO desativado.

### Vulkan e integridade dos arquivos

O pacote contém a segunda compilação otimizada, com CPU e Vulkan. Reaproveitamos o código de shaders gerado na compilação Linux ARM da R10, com as mesmas fontes do motor. Na cópia temporária do CMake, substituímos a etapa de geração pela lista dos arquivos gerados. Os objetos nativos foram compilados para Windows x64. Conferimos os 156 arquivos de shaders, as 184 dependências de entrada e os 1.580 módulos SPIR-V na biblioteca. No aplicativo final localizamos, byte a byte, 1.577 desses módulos. Os três módulos de `add1` sem referência no código do motor permaneceram apenas na biblioteca.

Os dois executáveis e a DLL têm formato PE x64. Inspecionamos as importações de janela, área de transferência e teclado. O aplicativo importa `WebView2Loader.dll`, incluída no pacote. Não houve dependência estática de `vulkan-1.dll`, MSVCP140 ou VCRUNTIME140. A disponibilidade do dispositivo e do runtime WebView2 ainda precisa ser verificada no Windows.

Com PowerShell 7 no Mac, o [teste do gerador](../../scripts/testes-windows/testar-preparo.ps1) passou com os arquivos reais nos dois modos. Conferimos os hashes das cópias, o mapeamento somente para leitura, a desativação de rede e redirecionamentos, o comando configurado e dez recusas. O Cargo também gerou executáveis de testes do aplicativo e da plataforma para Windows no perfil de CPU, sem executá-los. Para repetir a verificação do gerador na raiz dos fontes, ajuste o caminho do pacote no comando abaixo.

```powershell
pwsh -NoProfile -File scripts/testes-windows/testar-preparo.ps1 -Pacote C:\ProsaR11\diagnostico-windows-x64
```

## Outras plataformas

Os aplicativos principais de Linux e macOS são os da R10, verificados por SHA-256. As alterações de código do aplicativo nesta rodada são específicas do Windows ou da opção de compilação do [comparador de microfones](ensaio-microfones.md). O comparador para Omarchy foi recompilado separadamente. O [roteiro de eco em sala](017-eco-r8.md#roteiro-de-sala-para-fechar-o-item-44) agora exige controles da fala curta com e sem sobreposição e marcadores diferentes durante a pausa. Esses ensaios físicos continuam pendentes.
