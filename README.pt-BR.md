[English](README.md) · **Português (Brasil)** · [Español](README.es.md)

# Prosa

Ditado por voz de código aberto para Linux, Windows e macOS. Dite sem internet com o Whisper ou use sua chave de API.

[![Testes](https://github.com/fabiojansenbr/prosa/actions/workflows/testes.yml/badge.svg)](https://github.com/fabiojansenbr/prosa/actions/workflows/testes.yml)
[![Última versão](https://img.shields.io/github/v/release/fabiojansenbr/prosa)](https://github.com/fabiojansenbr/prosa/releases/latest)
[![Licença MIT](https://img.shields.io/badge/license-MIT-blue)](https://github.com/fabiojansenbr/prosa/blob/main/LICENSE)
[![Linux, Windows e macOS](https://img.shields.io/badge/Linux%20%C2%B7%20Windows%20%C2%B7%20macOS-27344b)](https://github.com/fabiojansenbr/prosa/releases/latest)

<p align="center">
  <a href="docs/videos/prosa-pt.mp4"><img src="docs/videos/prosa-pt.webp" width="720" alt="Você diz “terça, não, quarta” e o Prosa escreve a mensagem para a Bia com o dia certo."></a><br>
  <a href="docs/videos/prosa-pt.mp4">Assistir com som (1:28)</a> · <a href="#instalação">Instalar o Prosa</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/pt/inicio-dark.png">
  <img src="docs/imagens/pt/inicio-light.png" alt="Início com um ano de atividade, textos recentes e atalhos personalizados">
</picture>

## O que dá para fazer

- **Ditar** no app que você está usando. Mantenha a transcrição literal ou deixe um modelo revisar o texto.
- **Perguntar** e ler a resposta num cartão. Para reescrever um trecho, selecione o texto e diga “deixa mais curto”.
- **Traduzir** enquanto dita. Fale em um idioma e escreva em outro.
- **Buscar no histórico** pelo texto, pelo app ou pelo título da janela. Se guardou a gravação, você pode refazer o ditado.
- **Adicionar nomes e termos** ao dicionário para ensinar a grafia ao Prosa.
- **Definir o estilo por app.** Use um tom descontraído no chat e outro mais formal no e-mail.
- **Consultar o mapa de atividade.** Cada quadrado representa um dia. Quanto mais forte a cor, mais palavras você ditou.
- **[Assistente](docs/INSTALACAO.md#modo-assistente)** (experimental). Transcreva vídeos ou reuniões, gere um resumo ao encerrar e confira as respostas da IA nos trechos originais.

## Telas

<p align="center">
  <img src="docs/imagens/pt/faixa-traduzindo-dark.png" width="360" alt="Cápsula de gravação com inglês selecionado para a tradução">
</p>
<p align="center">
  <a href="docs/imagens/pt/modelos-local-dark.png"><img src="docs/imagens/pt/modelos-local-dark.png" width="430" alt="Cinco modelos locais do Whisper com tamanho do download e uso de memória"></a>
  <a href="docs/imagens/pt/cartao-light.png"><img src="docs/imagens/pt/cartao-light.png" width="340" alt="Cartão de resposta com uma tabela que compara dois planos de hospedagem"></a>
</p>

## Instalação

Baixe os arquivos somente da [página de versões do Prosa](https://github.com/fabiojansenbr/prosa/releases/latest). Os nomes abaixo são da versão 0.4.0. [Veja o que já foi testado](#testes). [Novidades da versão 0.4.0](docs/novidades/0.4.0.md).

### Linux (Omarchy e Arch)

1. Baixe `prosa-0.4.0-1-x86_64.pkg.tar.zst`. No Omarchy, confira com `omarchy version` se a versão é 4.5 ou mais recente.
2. Na pasta do download, rode `sudo pacman -U ./prosa-0.4.0-1-x86_64.pkg.tar.zst`.
3. No Omarchy, rode `omarchy-install-dictation-prosa` para configurar os atalhos. No Arch sem Omarchy, siga o [guia para outros ambientes](docs/INSTALACAO.md#outros-ambientes-linux).
4. Rode `prosa`.

### Windows (x64)

1. Baixe e abra `Prosa_0.4.0_x64-setup.exe`.
2. O instalador não tem assinatura digital. Se o SmartScreen mostrar “O Windows protegeu o computador”, confira a origem do arquivo e clique em **Mais informações > Executar assim mesmo**.
3. Conclua a instalação e permita que os aplicativos da área de trabalho usem o microfone.

### macOS 13 ou posterior

1. Baixe `Prosa_0.4.0_aarch64.dmg` para Apple Silicon ou `Prosa_0.4.0_x64.dmg` para Intel.
2. Abra o DMG, arraste o Prosa para **Aplicativos** e tente abri-lo uma vez.
3. O Prosa não tem certificado pago de desenvolvedor. Se o macOS não conseguir verificar o desenvolvedor, confira a origem do arquivo. Em **Ajustes do Sistema > Privacidade e Segurança**, clique em **Abrir Mesmo Assim** e confirme.
4. Autorize **Microfone** para gravar e **Acessibilidade** para usar os atalhos e colar o texto.

## Primeiro ditado

1. Em **Transcrição**, escolha **Neste computador** e baixe o modelo recomendado do Whisper. Se preferir, escolha um provedor e informe sua chave de API.
2. Para ditar sem internet, desligue a revisão por IA. Para perguntar ou traduzir, escolha um modelo de texto em **Modelos > Revisão**.
3. Clique num editor. Aperte o atalho de ditar, fale e aperte de novo para terminar. No Omarchy, você também pode segurar o **Alt direito** enquanto fala e soltar para terminar. Para cancelar, aperte **Esc**.

- **Linux (Omarchy)** · Ditar `Alt+Espaço` · Perguntar `Alt+Shift+Espaço` · Traduzir `Ctrl+Alt+Espaço`
- **Windows** · Ditar `Alt direito` · Perguntar `Alt direito+Espaço` · Traduzir `Alt direito+Shift`
- **macOS** · Ditar `Fn` · Perguntar `Fn+Espaço` · Traduzir `Fn+Shift`

[Mudar atalhos](docs/INSTALACAO.md#atalhos-e-uso-diário) · [Resolver problemas](docs/INSTALACAO.md#resolver-problemas)

## Modelos

Escolha um modelo para transcrever o áudio e outro para revisar o texto, responder a perguntas e traduzir.

| Opção | Modelos e provedores |
| --- | --- |
| Áudio · local | Whisper na GPU ou na CPU |
| Áudio · [Chave de API](docs/INSTALACAO.md#chaves-de-api) | Groq, OpenAI, Mistral, Deepgram, ElevenLabs, Gemini, OpenRouter |
| Texto · local | Ollama |
| Texto · [Chave de API](docs/INSTALACAO.md#chaves-de-api) | Anthropic, OpenAI, Gemini, Groq, OpenRouter |
| Texto · [Assinatura](docs/INSTALACAO.md#assinaturas) | Instale o Claude Code, o Codex ou o Antigravity no computador e entre na sua conta. |

A assinatura só vale para texto, pelo programa de terminal do provedor. A Anthropic não autoriza explicitamente esse uso do Claude.

## Atualizações

Antes de atualizar, [faça uma cópia do perfil](docs/INSTALACAO.md#cópia-de-segurança-antes-de-atualizar). A versão 0.4.0 migra os bancos locais. Para instalar pelo aplicativo, abra **Ajustes → Atualizações → Procurar agora** e clique em **Atualizar**.

Por padrão, o Prosa **avisa** quando sai uma versão nova. Enquanto está aberto, ele consulta o GitHub uma vez por dia, sem enviar nada sobre você. Mude em **Ajustes > Atualizações**, inclusive para **Não procurar**.

O Prosa verifica a assinatura do projeto antes de instalar a atualização. Use o pacote do pacman no Arch ou Omarchy, o instalador NSIS no Windows ou o Prosa em Aplicativos no Mac. Se aparecer **Baixar**, siga as instruções de instalação manual abaixo.

- **Arch e Omarchy**: clique em **Atualizar**. O Prosa baixa o pacote, confere a assinatura do projeto, pede a senha do sistema e reabre na versão nova.
- **Windows**: clique em **Atualizar** ou escolha **Instalar sozinho**.
- **macOS**: clique em **Atualizar**. Depois, o macOS pode pedir de novo as permissões de Microfone e Acessibilidade.

Para atualizar à mão, feche o Prosa e instale a [versão mais recente](https://github.com/fabiojansenbr/prosa/releases/latest). No Arch, rode `sudo pacman -U ./prosa-0.4.0-1-x86_64.pkg.tar.zst` com o novo nome do arquivo e reabra o Prosa.

## Privacidade

- O Prosa não exige conta nem coleta dados de uso. Com o Whisper local, o áudio fica no computador.
- Dependendo dos ajustes, provedores remotos podem receber áudio ou texto, palavras do dicionário, títulos de janelas e trechos selecionados.
- Por padrão, o Prosa guarda as gravações e o histórico por tempo indeterminado, sem criptografia. [Escolha o que guardar](docs/INSTALACAO.md#privacidade).
- Nunca dite em campos de senha. Gerenciadores da área de transferência podem guardar o texto colado.

## Testes

- O mantenedor testou o app inteiro (0.1.0-6) em um PC com **Omarchy** e uma RTX 5070. Os [testes de ponta a ponta no Linux](docs/evidencias/e2e-linux/README.md) rodam em um contêiner.
- No **macOS**, o Prosa abre e responde a comandos. Faltam testes manuais de gravação, atalhos e colagem. No **Windows**, ainda não houve testes manuais.
- Os testes com **provedores de API** usaram apenas chaves inválidas. O Antigravity ainda não foi testado.

## Desenvolvimento

O Prosa usa Rust, Tauri 2 e Svelte 5.

[Compilar a partir do código](docs/INSTALACAO.md#compilar-a-partir-do-código) · [Contribuir](CONTRIBUTING.md) · [Relatar uma falha de segurança em privado](SECURITY.md)

## Licença

[MIT](LICENSE). O motor local inclui o [whisper.cpp](crates/prosa-local/vendor/whisper.cpp/LICENSE), também sob a licença MIT.
