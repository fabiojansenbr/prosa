[English](README.md) · **Português (Brasil)** · [Español](README.es.md)

# Prosa

O Prosa transforma sua fala em texto no programa em que você está escrevendo. Foi feito para quem usa Omarchy com Hyprland. Depois de baixar um modelo, dá para ditar sem internet.

![Faixa de gravação sobre um terminal no Hyprland](docs/evidencias/hyprland-1-gravando.png)

- **Ditar** com Alt direito. Mantenha a transcrição ou peça a um modelo para revisá-la.
- **Perguntar** com Alt+Shift+Espaço. Selecione um trecho e diga “deixa mais curto” ou faça uma pergunta para ver a resposta num cartão.
- **Traduzir** com Ctrl+Alt+Espaço. Fale em um idioma e insira o texto em outro.

**Testes até 26 de dezembro de 2026**

- **Omarchy**. O responsável pelo projeto instalou a versão 0.1.0-6 num PC com RTX 5070 e microfone USB. Funcionaram o ditado, a tradução, as perguntas, a busca na web, a cápsula, o brilho e a bandeja.
- **macOS**. O app abriu e respondeu a comandos. Ninguém testou manualmente os atalhos, as permissões ou a colagem. Ninguém testou o Prosa manualmente no **Windows**.
- **Provedores com chave de API** retornaram erros de autenticação com uma chave falsa. Ninguém testou uma chave real nem o Antigravity.

## Instalar no Omarchy

Confira com `omarchy version` se a versão é 4.5 ou mais recente. Obtenha o pacote de alguém de confiança ou [compile você mesmo](docs/INSTALACAO.md#compilar-a-partir-do-código).

Na pasta do pacote x86_64, rode os comandos abaixo. Só o primeiro usa `sudo`.

```bash
sudo pacman -U ./prosa-0.1.0-7-x86_64.pkg.tar.zst
omarchy-install-dictation-prosa
prosa
```

Em **Transcrição**, escolha **Neste computador** e baixe o modelo recomendado. Desligue a revisão por IA nas boas-vindas e espere o download terminar. Depois, confira **Estilo > Revisão > Literal** e as regras por aplicativo. Clique num editor, segure **Alt direito**, fale e solte.

O Prosa segue o idioma do sistema. Escolha português, inglês ou espanhol em **Ajustes > Aparência e início > Idioma do Prosa**.

[Guia completo](docs/INSTALACAO.md) · [Windows e macOS](docs/INSTALACAO.md#windows-e-macos) · [Outros ambientes Linux](docs/INSTALACAO.md#outros-ambientes-linux) · [Resolver problemas](docs/INSTALACAO.md#resolver-problemas)

## Antes de ditar

Em **Modelos**, há duas escolhas. A transcrição recebe áudio. A revisão recebe texto e também pode responder e traduzir. Use [modelos locais](docs/INSTALACAO.md#ditado-local) ou uma API cobrada à parte. [Assinaturas](docs/INSTALACAO.md#assinaturas) só servem para a etapa de texto. A Anthropic não autoriza explicitamente esse uso do Claude.

Por padrão, o Prosa guarda áudios e histórico no computador sem criptografia e sem prazo para apagar. Serviços na nuvem podem receber palavras do dicionário, títulos de janelas e trechos selecionados. [Confira a privacidade](docs/INSTALACAO.md#privacidade). Nunca dite num campo de senha.

[Como contribuir](CONTRIBUTING.md) · [Segurança](SECURITY.md)
