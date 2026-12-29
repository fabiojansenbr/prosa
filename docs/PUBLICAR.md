# Publicar uma versão

O Prosa instalado procura versões novas em `releases/latest/download/latest.json`. Ele só instala um pacote com a assinatura do projeto, feita para aquela versão.

1. Mude a versão em `Cargo.toml`, `crates/prosa-local/Cargo.toml`, `ui/package.json` e `packaging/aur/PKGBUILD` (com `pkgrel=1`) e rode `cargo check` e `npm --prefix ui install --package-lock-only`.
2. Escreva `docs/novidades/X.Y.Z.md`. Ele vira o texto da página da versão.
3. Com os testes verdes em `main`, crie a tag: `git tag vX.Y.Z && git push origin vX.Y.Z`.

O fluxo [Pacotes](../.github/workflows/pacotes.yml) compila nos três sistemas e assina os quatro arquivos do atualizador. Antes de publicar, confere as assinaturas com a chave pública do Prosa, a versão, as URLs e as somas. Também compara os seis pacotes de distribuição com os arquivos recebidos das compilações. Se uma dessas verificações falhar, a versão anterior continua disponível no aplicativo.

Mudou só o empacotamento? Publique com uma versão nova mesmo assim: o app compara a versão, não o `pkgrel`.

## Chave de assinatura

A chave pública fica em `crates/prosa/tauri.conf.json`. A privada fica fora do repositório: no computador do mantenedor e no segredo `TAURI_SIGNING_PRIVATE_KEY` do ambiente `versoes`, que só atende tags de versão.

**Guarde uma cópia da chave privada.** Sem ela, quem já instalou o Prosa não recebe mais atualizações e precisa instalar à mão uma versão com outra chave. Se ela vazar, troque as duas e publique uma versão nova.

## Sem o GitHub Actions

`scripts/pacotes` gera os pacotes do Arch e do macOS num Mac. Junte o instalador do Windows e rode:

```bash
export TAURI_SIGNING_PRIVATE_KEY_PATH=CAMINHO/DA/CHAVE TAURI_SIGNING_PRIVATE_KEY_PASSWORD=
scripts/assinar X.Y.Z PASTA_DOS_PACOTES PASTA_NOVA
python3 scripts/ensaio-pacotes atualizacao --conferir X.Y.Z PASTA_DOS_PACOTES PASTA_NOVA
gh release create vX.Y.Z --notes-file docs/novidades/X.Y.Z.md PASTA_NOVA/*
```

## O que cada sistema faz

| | Instalação | Depois |
| --- | --- | --- |
| Arch e Omarchy | O Prosa baixa o pacote, confere a assinatura e chama `pkexec /usr/lib/prosa/instalar-pacote`. O instalador copia o pacote para uma pasta do root e compara a soma SHA-256 da cópia com a do pacote já verificado. Recusa versões iguais ou anteriores à instalada. Se a versão for mais nova, roda `pacman -U`. | reabre pelo caminho do pacote |
| Windows | instalador NSIS em modo passivo; pode ser automática | o instalador reabre o app |
| macOS | troca o `.app` | reabre; como a assinatura não é da Apple, o sistema pode pedir de novo Microfone e Acessibilidade |

No Arch e no Omarchy, a atualização pelo app exige que o Prosa rode de `/usr/lib/prosa/prosa`. O `pacman` precisa reconhecer esse arquivo como parte do pacote `prosa`. No Windows, ela funciona na instalação pelo NSIS. No macOS, funciona no `.app` fora de `AppTranslocation`. Nos demais casos, **Baixar** abre a página de versões.

Para ensaiar uma atualização, compile sem `--release` e abra com `PROSA_ENSAIO_LISTA` (endereço de um `latest.json`) e `PROSA_ENSAIO_CHAVE` (chave pública de teste). As versões publicadas ignoram essas variáveis.
