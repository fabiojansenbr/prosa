# 5.4 · Conferir o pacote local do Arch x86_64

[Distribuições e resultados](024-pacotes.md) · [Verificação no Mac](../../scripts/ensaio-arch-local) · [Instalação no contêiner](../../scripts/ensaio-distribuicoes-arch)

A compilação de desenvolvimento e a publicada têm a mesma versão interna, `0.3.1-1`. O ensaio identifica a instalação ativa pela soma de cada arquivo colocado em `usr`. Também exige que o executável do aplicativo local seja diferente do publicado.

## Como reproduzir

No Mac com Docker, Python 3.10 ou superior e Node no PATH, prepare a imagem como descrito no [ensaio de distribuição](024-pacotes.md#como-repetir-com-as-distribuições). Use as duas pastas completas de distribuição. A preparação da imagem precisa de rede. Os testes usam só arquivos locais.

Na raiz do projeto, confira primeiro o controle.

```sh
scripts/ensaio-arch-local --arch prosa-ensaio-arch:local \
  --versoes "$PASTA_030" "$PASTA_031" --controle
```

Para testar a compilação de desenvolvimento, indique o caminho do pacote e a soma SHA-256 hexadecimal registrada ao compilar. Use apenas uma compilação local de confiança. A soma permite detectar alterações posteriores. Ela não certifica a origem.

```sh
scripts/ensaio-arch-local --arch prosa-ensaio-arch:local \
  --versoes "$PASTA_030" "$PASTA_031" \
  --pacote "$PACOTE_LOCAL" --sha256 "$SHA256_LOCAL"
```

## O que o ensaio confere

1. Verifica as somas e assinaturas das distribuições. Monta somente as cópias dos pacotes Arch em leitura dentro de um contêiner descartável, sem rede, sem dispositivos do usuário e sem acesso ao Docker do host.
2. Confere a arquitetura do pacote e dos dois executáveis, a ausência de dependência obrigatória de Vulkan e o arquivo de menu. Instala o pacote em ambiente vazio, confere os arquivos e as versões das duas interfaces de linha de comando e desinstala pelo pacman.
3. Instala a 0.3.0 e cria marcadores de preferências e histórico. Verifica a recusa de uma soma inválida. Executa o instalador da 0.3.0 com a soma correta e verifica a atualização.
4. Confirma que o instalador rejeita a repetição e o retrocesso. Testa as trocas entre a compilação em avaliação e a 0.3.1 publicada nos dois sentidos. O instalador recusa a versão igual. A reinstalação explícita pelo pacman deve reproduzir os arquivos esperados.
5. Volta à 0.3.0 com o pacman, confere a remoção de `altgr.lua` e compara os marcadores de perfil em cada transição.

O modo de controle usa a própria distribuição 0.3.1 em ambas as posições. Nesse modo as reinstalações do mesmo número de versão só exercitam o gerenciador. O teste da troca entre binários diferentes exige `--pacote`.

## Segunda compilação de 29/12/2026

O novo arquivo `prosa-0.3.1-1-x86_64.pkg.tar.zst` tem 17.852.495 bytes e
SHA-256 `b0a521c5dfcd00af1fbf2da597d6ef3993669a79e68ec8a51dce4a44152bb6eb`.
O sufixo `r2` identifica a pasta de validação e o ZIP. O número da
distribuição continua 0.3.1-1. O conteúdo desta compilação inclui o
[tratamento de interrupções da captura](021-interrupcao.md).

Partimos da mesma imagem e receita descritas abaixo, com cinco tarefas
no Cargo. A compilação otimizada levou 17 min e 4 s. Na suíte do pacote
passaram 522 testes, com 54 ignorados e a mesma exclusão sob Rosetta.
O teste excluído passou na compilação Linux ARM da mesma árvore.
Rodamos o ciclo completo com as duas distribuições e o novo pacote em
outro contêiner sem rede. Passaram instalação, atualização, as recusas,
trocas explícitas e reversão. O pacman encontrou todos os 34 caminhos
no pacote local e os 33 da versão restaurada.

## Primeira compilação x86_64 de 29/12/2026

Testamos o arquivo `prosa-0.3.1-1-x86_64.pkg.tar.zst`, SHA-256 `c6feede98488e2971faf063e27047c09c843fd288cec3ff63e058bf9d360a2ce`. A arquitetura é a do Omarchy x86_64. O número interno 0.3.1-1 é o mesmo da distribuição publicada. A compilação de desenvolvimento não foi publicada, assinada para o atualizador nem instalada no perfil do usuário.

### Compilação e testes do pacote

Empacotamos os fontes da árvore de desenvolvimento sobre `4b1c99e`, incluindo as alterações locais. A compilação usou Arch Linux x86_64 emulado com Rosetta no Mac M2. O contêiner iniciou em `archlinux:base-devel` e recebeu as dependências da [receita](../../packaging/aur/PKGBUILD), com Cargo e Rust 1.101.0, LLVM 23.1.7, Node 26.15.1, npm 12.2.3 e makepkg 7.1.0. O usuário comum executou na pasta `packaging/aur` a preparação dos fontes, seguida da compilação, testes e montagem sem acesso à rede.

```sh
makepkg --nobuild --noconfirm
# Desconectar da rede o contêiner já preparado antes da segunda etapa.
RUST_TEST_THREADS=1 CARGO_BUILD_JOBS=4 CARGO_NET_OFFLINE=true \
  PROSA_SKIP_TEST=linux::tests::missing_programs_are_named \
  makepkg --noextract --noconfirm --nosign
```

A compilação com o perfil release levou 18 min e 2 s. A suíte de empacotamento terminou com **522 aprovações, 54 testes ignorados por padrão e um excluído**. A exclusão é a mesma que o [roteiro de distribuição](../../scripts/pacotes) já aplica sob Rosetta. Ao executar separadamente o caso excluído no binário da suíte, `query("prosa-programa-inexistente", &[])` não sinalizou erro de abertura. A asserção que esperava a mensagem de programa ausente falhou. O mesmo teste passou no Linux ARM. Ao compilar em Arch nativo, mantenha esse teste habilitado.

### Instalação e reversão

O arquivo copiado da compilação tinha a mesma soma no contêiner e no Mac. A execução com `--pacote` passou em um segundo contêiner descartável de Arch x86_64 sem rede. A instalação limpa encontrou os 34 caminhos registrados e os conteúdos esperados. A CLI e o aplicativo indicaram 0.3.1. O aplicativo diferiu do publicado e os dois binários dispensaram o carregador Vulkan na ligação. Os ciclos de instalação, remoção, atualização a partir de 0.3.0, verificação das cinco recusas e troca explícita por pacman passaram. A reversão recuperou os 33 caminhos da 0.3.0. Os dois marcadores de perfil foram preservados.

A instalação foi verificada separadamente do [ditado no Sway](021-linux.md#pacote-x86_64-emulado). A captura virtual falhou em cinco dos onze casos essenciais em cada servidor de áudio sob emulação.

## Controle em 28/12/2026

No Mac com emulação de Linux x86_64, passaram o ciclo com os dois pacotes publicados e o controle ampliado com cinco recusas pelo instalador. O verificador local recusou uma soma incorreta, o próprio pacote publicado e uma cópia da 0.3.1 recomprimida com o executável original. Nenhum desses três controles negativos foi instalado.

A execução verifica o instalador na conta administrativa do contêiner e a integridade dos arquivos. A interface gráfica, a autorização via polkit, a migração do banco e o uso de hardware do Omarchy têm ensaios separados. O resultado de cada compilação local deve ser registrado com sua soma no [relatório de pacotes](024-pacotes.md).

## Revisão r4 de 29/12/2026

O ciclo passou com a [nova confirmação da área de transferência](025-wayland.md#pacotes-de-desenvolvimento). O pacote de Linux x86_64 continua sendo uma compilação local de desenvolvimento.
