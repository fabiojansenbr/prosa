# 5.1 · Editor descartável no Windows x64

[Critérios](../../specs/021-plataformas.md) · [Matriz](021-plataformas.md) · [Editor](../../scripts/testes-windows/editor.rs) · [Gerador do Sandbox](../../scripts/testes-windows/preparar.ps1) · [Pacotes 5.4](024-windows.md)

## Histórico do diagnóstico da R9 em 29/12/2026

**Execução no Windows pendente.** O ensaio exercita a API de produção de leitura de campo e entrega. A primeira compilação cruzada isolada gerou o editor e os testes Windows x64. A [R11](029-windows.md) posteriormente compilou o projeto completo. Os executáveis ainda aguardam teste nativo.

- Em diretório temporário, com Cargo offline e dois jobs, a verificação completa dos testes de `prosa` para MSVC parou em `aws-lc-sys` por falta de cabeçalhos C do Windows, incluindo `stdlib.h`. Para GNU, a verificação de `prosa-platform` parou pela ausência de `x86_64-w64-mingw32-gcc`. Uma consulta separada do CMake para Windows também apontou falta da biblioteca Vulkan, dos cabeçalhos e de `glslc` exigidos pelo motor padrão.
- O recorte isolado usou os arquivos atuais `windows.rs`, `keys.rs`, `platform.rs`, `error.rs`, `session.rs`, a definição de `Shortcuts` com seus valores padrão e o pacote local de tradução. Um alias de módulo substituiu a dependência do núcleo completo. Em Rust 1.95.0 a checagem de tipos passou nos alvos x64 MSVC e GNU. Clippy com `-D warnings` passou no MSVC. A versão GNU usou Zig 0.17.1 como ligador, seu runtime C e pthreads e o `llvm-dlltool`. Gerou o PE32+ do editor e o executável de testes do recorte com `cargo test --lib --no-run`. A inspeção COFF do editor confirmou as importações de `CoCreateInstance`, `GetForegroundWindow`, `SendInput` e `SetClipboardData`.
- No PowerShell 7.6.5 a pasta temporária continha espaços, acento e `&`. O XML gerado mapeou uma única pasta somente para leitura, com uma única cópia idêntica do PE x64. Rede, compartilhamento do clipboard com o hospedeiro e entradas de áudio e vídeo ficaram desativados no XML. O gerador recusou um diretório, um arquivo sem extensão `.exe` e um caminho inexistente. Use apenas o executável que acabou de compilar, pois o gerador não autentica a origem do binário.

## Usar o diagnóstico pré-compilado da R11

Na pasta `diagnostico-windows-x64`, o editor usa o núcleo completo e o Prosa inclui CPU e Vulkan. São executáveis de avaliação sem assinatura de distribuição. Mantenha a instalação habitual. Use somente no Windows Sandbox x64, numa conta de teste. Os modelos não acompanham o pacote. A interface depende do runtime WebView2 instalado no ambiente de teste. A DLL do carregador acompanha o aplicativo.

Confira a soma do ZIP antes de extraí-lo. Na pasta do diagnóstico, em PowerShell, valide as somas locais e gere uma sessão descartável.

```powershell
$ErrorActionPreference = 'Stop'
foreach ($linha in Get-Content -LiteralPath ./SHA256SUMS) {
    $soma, $nome = $linha -split '  ', 2
    if ((Get-FileHash -LiteralPath $nome -Algorithm SHA256).Hash -ne $soma) {
        throw "Arquivo diferente do esperado: $nome"
    }
}
./preparar.ps1 -Executavel ./editor.exe -Aplicativo ./prosa.exe
```

O gerador apenas prepara o arquivo `.wsb`. Antes de abri-lo, confira o mapeamento de uma pasta temporária somente para leitura e as opções de rede, área de transferência compartilhada, entrada de áudio e câmera desativadas. Para verificar somente o editor, omita `-Aplicativo ./prosa.exe`. Use arquivos cuja origem tenha conferido. O gerador não autentica os executáveis.

## Recompilar com o núcleo completo no Windows

Em uma cópia de trabalho descartável da versão a testar, use PowerShell x64 na raiz do projeto, com Rust MSVC, Visual Studio C++, SDK do Windows, CMake, Vulkan SDK e Windows Sandbox habilitado. O exemplo depende de `prosa-platform` e do núcleo completo nessa execução. Use um caminho curto para o diretório de compilação dos shaders.

```powershell
$ErrorActionPreference = 'Stop'
$exemplos = 'crates/prosa-platform/examples'
$null = New-Item -ItemType Directory -Force -Path $exemplos
$destino = Join-Path $exemplos 'ensaio_editor.rs'
$build = Join-Path $env:TEMP ('pe-' + [guid]::NewGuid().ToString('N').Substring(0,8))
[IO.File]::Copy((Resolve-Path 'scripts/testes-windows/editor.rs').Path, (Join-Path $PWD $destino), $false)
try {
    cargo build --locked --release -j 2 --target-dir $build -p prosa-platform --example ensaio_editor
    if ($LASTEXITCODE -ne 0) { throw 'Falha de compilacao' }
    $exe = Join-Path $build 'release/examples/ensaio_editor.exe'
    $wsb = & ./scripts/testes-windows/preparar.ps1 -Executavel $exe
    Write-Host $wsb
} finally {
    Remove-Item -LiteralPath $destino
}
```

## Critérios de execução

Abra o arquivo `.wsb` indicado. Durante o ensaio, deixe as duas janelas do editor em primeiro plano sem tocar no teclado ou no mouse. A execução exige a conta descartável `WDAGUtilityAccount`, o caminho do executável mapeado e o argumento `--sandbox`. Se a janela inicial não obtiver foco, registre a falha de preparação e repita numa sessão nova.

| Etapa | Resultado necessário |
| --- | --- |
| Selecionar a segunda ocorrência em `ação 🙂 \| ação 🙂` | UI Automation devolve a seleção completa e mantém a identidade do campo. A posição usa unidades do provedor. |
| Mudar para a primeira ocorrência, recolher a seleção, mudar para um campo idêntico e mudar para uma janela de mesmo título | Quatro recusas de `insert_checked` e ambos os editores intactos. |
| Focar uma senha sintética e um campo somente leitura | Nenhum campo para comandos locais. Duas recusas de colagem mesmo sem exigir a identidade anterior. |
| Cancelar depois de detectar o texto provisório | O editor fica intacto e a cópia anterior volta. |
| Voltar à seleção inicial e colar | `Delivery::Pasted` e conteúdo exato `ação 🙂 \| café 🚀` lido diretamente do controle Win32. |
| Enviar `WM_UNDO` | Conteúdo original completo restaurado. |

O editor também confere o texto sentinela após as recusas e a colagem normal. Na última tentativa, outro campo copia `ação 🙂` depois de o primeiro receber `café 🚀`. O campo editado deve permanecer correto e a nova cópia deve sobreviver.

Registre a versão do Windows e a saída do console antes de fechar o Sandbox. Exija as mensagens `OK - restauracao, cancelamento e copia concorrente` e `OK - 6 recusas, colagem Unicode e desfazer`. No modo com o aplicativo da R11, confira também `OK - prosa 0.3.1`. A consulta de versão é independente da abertura da interface. Use o caminho indicado pelo console se quiser verificar a abertura dentro da sandbox. Um erro de foco, tempo esgotado ou provedor sem seleção estável mantém o item aberto.

O ensaio cobre controles Win32 do próprio processo. Ainda faltam a execução do aplicativo completo, atalhos, terminais, troca de foco durante a fala e a sequência nativa de instalação, atualização e retorno descrita em [5.4](024-windows.md).
