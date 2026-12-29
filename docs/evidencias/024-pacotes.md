# 5.4 · Instalação, atualização e reversão

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios de aceite](../../specs/024-pacotes.md) · [Ensaio](../../scripts/ensaio-pacotes) · [Etapa Arch](../../scripts/ensaio-pacotes-arch)

**28/12/2026 · Cobertura parcial.** Instalação, atualização e reversão passaram com as versões publicadas 0.3.0 e 0.3.1 no macOS e no Arch emulado. Os instaladores Windows foram inspecionados. A execução nativa no Windows permanece pendente. O ensaio não instalou o Prosa no perfil pessoal.

## Pacotes publicados

O [verificador](../../scripts/ensaio-pacotes) usa cópias temporárias das duas distribuições e a chave pública configurada no repositório. Por versão, conferiu sete somas SHA-256, quatro assinaturas, o nome e a versão nos comentários autenticados e as URLs do manifesto. Os DMGs têm somas fixadas no ensaio e o conteúdo do aplicativo é comparado ao arquivo assinado da mesma arquitetura. A assinatura do atualizador não cobre diretamente o DMG.

- **macOS em Apple M2**. As duas versões para Apple Silicon e Intel passaram pelo ciclo 0.3.0 → 0.3.1 → 0.3.0. O ensaio montou os quatro DMGs em leitura, comparou os arquivos, validou assinatura local, identidade, versão e arquitetura e executou apenas `--version`, com saída de rede bloqueada. Substituiu o app pelo conteúdo do arquivo de atualização assinado, conferiu a versão e restaurou o backup. Conferiu três marcadores de perfil após cada troca. Os executáveis Intel usaram Rosetta.
- **Arch x86_64 emulado**. O [ensaio](../../scripts/ensaio-distribuicoes-arch) instalou os dois pacotes publicados com suas dependências reais. O instalador rejeitou a soma trocada, a reinstalação da mesma versão e o retrocesso automático. A reversão explícita com pacman restaurou a 0.3.0. Em cada estado, conferimos os dois executáveis por `--version`, os arquivos registrados pelo pacman, as licenças e o atalho. A 0.3.0 inclui 33 entradas e a 0.3.1 inclui 34. Repetimos o ciclo sem rede depois de preparar as dependências e confirmamos que a reversão removeu o arquivo extra, `altgr.lua`. Depois de personalizados, os dois marcadores de perfil mantiveram os mesmos hashes.
- **Windows x64**. Os dois NSIS passaram na [inspeção offline](024-windows.md), incluindo os executáveis PE e as licenças. Os 14 controles negativos em PowerShell passaram após corrigir a verificação da troca conjunta de instalador e manifesto. Não houve execução dos binários no Windows. O roteiro de instalação, atualização e reversão está preparado para Windows Sandbox, com rede e dispositivos de captura desativados.

As verificações de perfil usam marcadores sintéticos. A [migração SQLite e a recuperação de dados](022-estabilidade.md) são ensaiadas em separado. A reversão de arquivos não comprova a leitura de um banco migrado pela versão antiga. Não exercitamos a interface do atualizador, autorização via polkit, Gatekeeper, permissões de gravação ou reabertura da interface neste teste.

### Como repetir com as distribuições

Use pastas locais completas com os arquivos de cada versão, inclusive `latest.json` e `SHA256SUMS`. A preparação da [imagem Arch](../../scripts/ensaio-distribuicoes-arch.Dockerfile) precisa de rede para as dependências e não recebe nenhum pacote do Prosa. A execução posterior usa apenas arquivos locais. Para executar só a parte macOS, omita a preparação e a opção `--arch`. As opções de DMG local são opcionais e apontam para a árvore de saída do Tauri, com o aplicativo correspondente em `bundle/macos`.

```sh
docker --host unix:///var/run/docker.sock build --pull=false --platform linux/amd64 \
  -t prosa-ensaio-arch:local - < scripts/ensaio-distribuicoes-arch.Dockerfile
scripts/ensaio-pacotes distribuicoes --versoes "$PASTA_030" "$PASTA_031" \
  --arch prosa-ensaio-arch:local \
  --dmg-local target/release/bundle/dmg/Prosa_0.3.1_aarch64.dmg \
  --dmg-local-x64 target/x86_64-apple-darwin/release/bundle/dmg/Prosa_0.3.1_x64.dmg
```

## Compilações locais em desenvolvimento

Os pacotes de teste mantêm a versão interna 0.3.1. Não foram publicados nem assinados com a chave privada do atualizador. São distintos dos pacotes originais com o mesmo número.

- **macOS**. Compilamos a árvore de trabalho com Tauri 2.13.1, em modo de produção, `--locked` e macOS mínimo 13. Usamos o alvo nativo Apple Silicon e `--target x86_64-apple-darwin`. Os dois DMGs locais passaram pela instalação temporária a partir do backup da 0.3.0 e pela restauração dele. Cada app conferiu byte a byte com a saída da compilação, com o executável diferente da 0.3.1 publicada e as três licenças originais. A extração dos dois `.app.tar.gz` reproduziu os mesmos arquivos e passou em `codesign --verify --deep --strict`. A assinatura é ad hoc, sem notarização. Uma cópia de DMG publicado, alterada junto com seu SHA256SUMS, foi rejeitada antes da montagem.
- **Arch x86_64**. O [pacote de desenvolvimento para Omarchy](024-arch-local.md) passou em outro contêiner sem rede. Conferimos instalação, atualização, cinco recusas, trocas explícitas com a versão publicada e reversão. O pacote tem a mesma versão interna 0.3.1-1 da distribuição existente. O instalador automático recusa a troca entre os dois.
- **Arch Linux ARM**. Em outro contêiner, instalamos as dependências ausentes `libayatana-appindicator` e `xdg-utils` antes de desconectar a rede. Os dois [executáveis do ensaio Linux](021-linux.md) foram colocados em `src/prosa-0.3.1/target/release` com os recursos usados por `package()`. Rodamos `makepkg --repackage --nodeps --nocheck --nosign` como usuário comum e `pacman -U` dentro do contêiner vazio de Prosa, agora com verificação das dependências. A instalação do pacote `.pkg.tar.xz` preservou os 34 arquivos. Passaram a validação do atalho, a conferência AArch64, a resolução de bibliotecas sem dependência obrigatória de Vulkan e a consulta de versão nos dois binários. Esse pacote usa as opções de compilação do teste gráfico e não roda no Omarchy x86_64.
- **Preparação do Arch**. A pasta `release` local continha mais de 1 GiB de artefatos de outras rodadas. A [receita](../../packaging/aur/PKGBUILD) agora a exclui da cópia dos fontes. O controle com uma pasta de teste confirmou que `Cargo.toml` permanece e que o pacote antigo fica de fora.

### Segunda compilação Linux de 29/12/2026

O [pacote para Omarchy x86_64](024-arch-local.md#segunda-compilação-de-29122026)
foi recompilado com a correção de captura e passou novamente pelo ciclo de
instalação. O [comparativo da interrupção](021-interrupcao.md) separa a
regressão forçada da execução normal.

No Arch ARM, usamos `makepkg --nodeps` com a receita completa, otimização 1,
16 unidades de geração de código e LTO desativado. Durante a montagem
faltavam duas dependências de execução na imagem de desenvolvimento.
A primeira tentativa de instalação sem rede parou antes de modificar o
sistema. Obtivemos `libayatana-appindicator` e `xdg-utils` em outro contêiner,
conferimos os pacotes e copiamos o cache com as assinaturas. A instalação
offline com verificação de dependências passou, assim como o teste dos
34 caminhos, da arquitetura, do atalho e das bibliotecas. Os dois binários
indicaram 0.3.1. O SHA-256 do novo pacote ARM é
`d5417395b3d8a0ee9f33c2513fe1d95e3ed0ed4fba267e543db4e4abf0d023db`.
A suíte teve 523 aprovações, zero falhas e 54 testes ignorados.

As compilações para macOS são as mesmas da primeira entrega. A biblioteca
alterada é usada pelo CPAL no Linux. Repetimos a suíte do Mac com o novo
manifesto e obtivemos 516 aprovações, zero falhas e 38 testes ignorados.

## Testes sintéticos complementares

Os testes abaixo usam marcadores com as versões 0.3.0 e 0.3.1 para isolar falhas de empacotamento na árvore de trabalho sobre `4b1c99e`.

### Arch e Omarchy

Um contêiner descartável da imagem local `archlinux:base-devel` (754e5935939a, amd64 em Rosetta) usou makepkg e pacman 7.1.0. A raiz do contêiner e as entradas eram de leitura. A instalação ficou em `/tmp/sistema`, com banco próprio do pacman, cache temporário e nenhum repositório remoto. O makepkg rodou como `nobody`. O pacman e o instalador tiveram privilégios apenas dentro do contêiner.

- Foram criados dois `.pkg.tar.zst` com `makepkg --repackage --nodeps --nocheck --nosign`. Na cópia do [PKGBUILD](../../packaging/aur/PKGBUILD), mudaram a versão e a lista de dependências obrigatórias, esvaziada para os dois executáveis de teste que imprimem nome e versão. A função `package()`, as licenças, os atalhos, os ícones e os scripts vieram da árvore de trabalho.
- Em raiz vazia, `pacman -U` instalou a 0.3.0-1. O [integrador Omarchy](../../packaging/omarchy/omarchy-install-dictation-prosa) criou o arquivo de atalhos. Os comandos de seleção e recarga foram substituídos por registros locais. Depois da personalização, os hashes dos atalhos, da configuração e do histórico permaneceram iguais.
- O [instalador do pacote](../../packaging/aur/instalar-pacote) inalterado recusou a 0.3.1-1 com a soma da versão antiga. Com a soma correta, atualizou para a 0.3.1-1. Recusou tanto a repetição quanto o retorno à 0.3.0-1. A reversão manual com `pacman -U` restaurou a 0.3.0-1. Em cada uma das seis verificações, `pacman -Qk` encontrou os 34 arquivos, os dois executáveis indicaram a versão esperada e o instalador não deixou cópias no cache temporário.
- Em outro contêiner, [testar-atualizador](../../scripts/testar-atualizador) exercitou o [Assistente](../../packaging/omarchy/assistente) com modelo e executáveis simulados. Passaram instalação, reinstalação, ausência de versão anterior, bloqueio por perfil ocupado, atualização com cópia do perfil, alternância com preferências distintas, recusa do pacote corrompido e retorno ao programa habitual simulado. As três somas do perfil original foram preservadas. A imagem x86_64 não tinha `desktop-file-validate`. O ensaio encaminhou o arquivo gerado para o validador real do `prosa-devbox:latest` (be2a6a2f9a38, arm64, desktop-file-utils 0.29-1).

Ficaram fora a resolução das dependências, o executável real e suas bibliotecas, a autorização por polkit, a sessão gráfica, a reabertura e a instalação Arch arm64.

### macOS

A CLI Tauri 2.13.1 montou quatro aplicativos com [configuração do projeto](../../crates/prosa/tauri.conf.json), recursos originais, manifesto Cargo mínimo e executáveis C inertes compilados com Clang 21.0.0. Foi usado `bundle --ci --bundles app --no-binary-patching`. O ensaio criou os DMGs com `hdiutil`, sem as personalizações visuais da distribuição. A assinatura foi ad hoc.

Para cada arquitetura, arm64 e x86_64, o DMG da 0.3.0 foi montado somente para leitura, sem abrir o Finder. O ensaio copiou o aplicativo com `ditto` para uma pasta Aplicativos temporária e desmontou o volume. A 0.3.1 foi arquivada em `.app.tar.gz` como em [scripts/pacotes](../../scripts/pacotes). O tar recusou a cópia truncada em 100 bytes e a 0.3.0 continuou íntegra. A extração completa permitiu substituir a pasta do aplicativo, conferir a 0.3.1 e restaurar a cópia da 0.3.0.

Na primeira rodada, o caminho dos marcadores incluía a arquitetura e o `HOME` dos processos apontava para a pasta acima. O ensaio corrigido define um `HOME` temporário por arquitetura e cria os marcadores em `$HOME/Library/Application Support/prosa` dentro desse mesmo perfil. Os dois ciclos passaram novamente. O conteúdo de `config.json` e `prosa.db` foi verificado depois da instalação inicial, da recusa do arquivo truncado, da atualização e da restauração.

Passaram as verificações de arquitetura com `lipo`, assinatura com `codesign --verify --strict`, identificador, versão no plist e no binário e conteúdo das três licenças. A troca de pastas foi feita pelo ensaio. Não houve execução do atualizador Tauri, inicialização do app, teste em hardware Intel, notarização, Gatekeeper ou verificação de permissões do macOS.

### Manifesto e Windows

O [script de assinatura](../../scripts/assinar) recebeu seis arquivos de texto com nomes de artefatos da 0.3.1. Com o marcador Windows nomeado para arm64, recusou o conjunto por falta do x64 antes de gerar a saída. Com o nome correto, a CLI local assinou os quatro marcadores de atualização com uma chave descartável. Um comando temporário no lugar do npx repassou somente a chamada de assinatura à CLI instalada. O ensaio guardou em memória os bytes dos seis marcadores antes da assinatura e comparou as cópias com essas entradas. Conferiu a versão, a URL das notas, as quatro URLs completas de download do repositório e as sete somas SHA-256. As referências das somas foram os seis marcadores originais e o manifesto gerado, cujo conteúdo foi validado em separado.

O verificador independente usou a chave pública descartável e `node:crypto` para conferir as quatro assinaturas Ed25519 sobre o resumo BLAKE2b de cada entrada. Também validou a assinatura do comentário autenticado e a correspondência do nome e da versão de cada arquivo. Esse teste cobre o formato emitido pela CLI 2.13.1. O cliente Tauri não foi executado.

Além da recusa por falta de instalador x64, passaram cinco controles negativos. Em cada cópia adulterada, o ensaio recalculou o `SHA256SUMS` para isolar a causa esperada da recusa.

- URL com domínio diferente e caminho preservado.
- Mesmo texto em Base64 contendo apenas a versão nas quatro assinaturas.
- Assinatura do macOS arm64 reutilizada no destino Intel.
- Assinatura do comentário autenticado corrompida.
- Instalador Windows substituído depois da assinatura.

No teste sintético, o arquivo com extensão `.exe` foi somente um marcador. Instalação limpa, atualização, reversão, registro, atalhos, permissões e retomada no Windows seguem sem evidência de execução.

### Como repetir os controles sintéticos

A rodada usou Python 3.14.6, Docker 29.10.1 com as imagens locais indicadas acima e o socket Unix local, Node 24.19.0 e Cargo 1.100.1. No Mac, inclua no PATH os diretórios dos executáveis já instalados de `tauri` 2.13.1 e do toolchain Rust com `cargo` e `rustc` diretamente acessíveis, pois o ensaio troca o HOME. A CLI veio do cache local. Os contêineres usam `--pull=never --network=none`. As chamadas à CLI, ao script de assinatura e ao verificador Node usam `sandbox-exec` com conexões de saída negadas. Execute na raiz do projeto.

```sh
scripts/ensaio-pacotes arch
scripts/ensaio-pacotes assistente
scripts/ensaio-pacotes macos
scripts/ensaio-pacotes manifesto
bash -n scripts/ensaio-pacotes-arch
docker --host unix:///var/run/docker.sock run --rm --pull=never --network=none -i koalaman/shellcheck:stable - < scripts/ensaio-pacotes-arch
python3 -c 'import ast,pathlib; ast.parse(pathlib.Path("scripts/ensaio-pacotes").read_text())'
```

Na preparação, o pacman exigiu inicialização do banco vazio e a configuração local de assinatura opcional para os pacotes de teste. O primeiro comando de verificação de arquitetura também usou a ordem errada de argumentos do lipo. Os ajustes ficaram restritos ao ensaio. Após as correções, passaram a análise sintática, o ShellCheck 0.12.0 e as quatro execuções. Não foram necessários ajustes nos instaladores. Não houve compilação geral, instalação no host, uso de dados pessoais ou chave de produção, publicação ou alteração do fluxo de lançamento.

[Resultados da integração e verificações pendentes](fases-3-a-5.md)
