# 5.1 · Edição em controles nativos do macOS

[Critérios](../../specs/021-plataformas.md) · [Matriz](021-plataformas.md) · [Ensaio AppKit](../../scripts/testes-macos/editor.rs)

Em 29/12/2026, no Apple M2 com macOS 26.5.2 arm64, o processo de teste informou `false` nas consultas `AXIsProcessTrusted`, `CGPreflightPostEventAccess` e `CGPreflightListenEventAccess`. Essas respostas valem para o processo de teste. O ensaio não solicita acesso, não envia eventos globais e não consulta a permissão do aplicativo instalado.

A [R13](031-colagem.md) ampliou o ensaio com cópias concorrentes e falhas de leitura. Os resultados abaixo descrevem a rodada original.

## Como repetir

Em uma sessão gráfica do macOS, com a cadeia de compilação do Prosa disponível e as dependências do Cargo já em cache, execute na raiz do repositório.

```sh
scripts/testes-macos/editor.sh
```

O [script](../../scripts/testes-macos/editor.sh) compila o teste com uma cópia temporária do [backend do Mac](../../crates/prosa-platform/src/macos.rs), usando `Cargo.lock` em modo offline. O processo verifica a política de ativação `Prohibited` e usa uma janela invisível, dois controles `NSTextView`, um `NSSecureTextField` vazio e uma área de transferência exclusiva. Não usa áudio nem a área de transferência geral.

## Resultado

O script passou e repetimos a execução do binário em dez processos independentes. Todos os dez passaram.

| Caso | Observação |
| --- | --- |
| Seleção | O AppKit retornou a primeira ocorrência de “reunião 🙂” em “📣 Olá, reunião 🙂 ou reunião 🙂?” com início 8 e comprimento 10 em unidades UTF-16. O Prosa reconheceu o papel `AXTextArea`. |
| Campo protegido | A célula do `NSSecureTextField` indicou `AXSecureTextField`. A entrega recusou o destino antes de alterar a área privada. |
| Troca de campo | A mudança do foco interno para o segundo editor durante a preparação impediu a colagem. |
| Troca de seleção | Mover a seleção para a segunda ocorrência do mesmo texto impediu a colagem. |
| Cancelamento | O cancelamento depois de preparar o texto preservou ambos os editores e devolveu o conteúdo anterior da área privada. |
| Entrega e desfazer | A colagem substituiu só a primeira ocorrência por “amanhã às três”. O segundo editor e a área privada conservaram o conteúdo anterior. O `NSUndoManager` restaurou a frase inteira. |

A função `deliver` do Prosa executou as verificações antes e depois de preparar a área privada. O teste forneceu a comparação do campo e da seleção por meio do foco local da janela e da identidade do objeto. Também forneceu a recusa pelo subpapel da célula. A colagem usou `readSelectionFromPasteboard`.

Ainda faltam o atalho, a leitura de Acessibilidade entre processos, inclusive a identificação de senha pelo Prosa, a troca de janela durante o ditado, o envio de Cmd+V e o comando de voz para desfazer em outro aplicativo. O item 5.1 permanece aberto.
