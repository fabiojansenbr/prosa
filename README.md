# Prosa

Você fala e o texto sai pronto no campo em que o cursor estiver, em qualquer programa. O Prosa
tira os "é…", pontua, entende quando você se corrige no meio da frase e escreve o resultado. Feito
primeiro para o Omarchy (Linux com Hyprland); também tem código para Windows e macOS.

![A faixa de gravação sobre um terminal, com a onda da voz e o destino do áudio](docs/evidencias/hyprland-1-gravando.png)

## O que ele faz

- **Ditar.** A fala vira texto revisado. Você escolhe o quanto a IA pode mexer: nada, pouco ou tudo.
- **Perguntar.** Selecione um trecho e diga "deixa mais curto": o trecho é trocado. Sem nada
  selecionado, a resposta aparece num cartão, com as fontes se houve busca na web.
- **Traduzir.** Você fala em português e o texto sai em outro idioma.
- **Lembrar.** Histórico com o áudio para repetir, dicionário de nomes próprios e um perfil de como
  você escreve. Fica tudo guardado no seu computador; os nomes do dicionário e o perfil acompanham
  os pedidos aos serviços que você escolheu.

Não há conta para criar nem servidor do Prosa no meio. Quem transcreve e quem revisa são serviços que
você escolhe, ou programas rodando na sua própria máquina.

## Antes de instalar, saiba

- **Transcrever e revisar são duas etapas, com duas escolhas.** A primeira recebe a sua voz; a
  segunda, só o texto.
- **Nenhuma assinatura cobre a transcrição.** Claude, ChatGPT e Google AI não incluem esse uso. Para
  ela você precisa de uma chave de API, cobrada à parte, ou do whisper.cpp na sua máquina.
- **Usar a assinatura do Claude na revisão não é algo que a Anthropic autorize de forma explícita.**
  Funciona pelo programa oficial dela, mas a decisão e o risco são seus.
  [Leia os detalhes](docs/INSTALACAO.md#usar-uma-assinatura-que-você-já-paga).

## Instalar no Omarchy

É preciso o Omarchy 4.5 ou mais novo (`omarchy version` mostra) e o arquivo do pacote. O Prosa ainda
não está no AUR nem em nenhuma loja: peça o arquivo a quem compilou ou
[compile você mesmo](#compilar).

1. Na pasta em que o pacote está, instale:

   ```bash
   sudo pacman -U ./prosa-0.1.0-1-x86_64.pkg.tar.zst
   ```

2. Faça dele o ditado do Omarchy, sem `sudo`. Isso liga os atalhos e recarrega o Hyprland:

   ```bash
   omarchy-install-dictation-prosa
   ```

3. Abra o Prosa pelo menu de aplicativos ou com `prosa`. As boas-vindas levam você pelas escolhas; use
   o botão **Testar** nas etapas de Transcrição e Revisão.
4. Clique num campo de texto, segure o `Alt direito`, fale e solte.

Fechar a janela não encerra o Prosa: ele fica na bandeja. O que esperar em cada passo e o que fazer
quando algo dá errado está no **[guia de instalação e uso](docs/INSTALACAO.md)**.

## Quem transcreve e quem revisa

Cada etapa tem a sua escolha na página **Modelos**, e dá para misturar.

| Caminho | Transcrição (recebe a voz) | Revisão (recebe só texto) | O que fazer |
|---|---|---|---|
| Chave de API | Groq, OpenAI, Mistral, Deepgram, ElevenLabs, Gemini, OpenRouter | Anthropic, OpenAI, Gemini, Groq, OpenRouter | **Criar uma chave**, colar, **Guardar**, **Testar**. O provedor cobra pelo uso |
| Assinatura | Não existe | Claude, ChatGPT ou Google AI | Instalar o programa oficial (`claude`, `codex` ou `agy`), entrar na conta e escolher a linha dele |
| Na sua máquina | whisper.cpp | Ollama | Instalar os dois e baixar um modelo para cada |

Para transcrever sem que a voz saia do computador:

```bash
sudo pacman -S whisper-cpp
mkdir -p ~/.local/share/whisper && cd ~/.local/share/whisper
curl -L --fail -O https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin
realpath ggml-large-v3-turbo-q5_0.bin
```

Em **Modelos > Transcrição**, escolha **Neste computador** e cole em **Arquivo do modelo** o caminho que
a última linha mostrou. Com o nível **Literal**, em **Estilo > Revisão**, nenhuma IA é necessária para
ditar. O guia traz [os outros modelos, o Ollama e como deixar tudo mais
rápido](docs/INSTALACAO.md#fazer-tudo-na-sua-máquina).

## Atalhos de fábrica

| | Omarchy | Windows | macOS |
|---|---|---|---|
| Ditar | `Alt direito` segurado, ou `Alt+Espaço` | `Alt direito` | `Fn` |
| Perguntar | `Alt+Shift+Espaço` | `Alt direito+Espaço` | `Fn+Espaço` |
| Traduzir | `Ctrl+Alt+Espaço` | `Alt direito+Shift` | `Fn+Shift` |
| Cancelar | `Esc` | `Esc` | `Esc` |

`Esc` só é do Prosa enquanto ele grava ou escreve. Para trocar um atalho, vá em **Ajustes > Atalhos**; no
Omarchy, clique depois em **Gravar atalhos no Hyprland**. Pelo terminal, `prosa toggle ditar`,
`prosa cancel` e `prosa status --json` fazem o mesmo papel.

## Privacidade

- O Prosa não tem servidor, conta nem coleta de uso. O que sai vai direto para quem você escolheu.
- Quem transcreve com chave recebe o áudio e até 100 palavras do dicionário. Com whisper.cpp, nada sai.
- Quem revisa recebe o texto, o dicionário, o perfil de estilo, o nome do programa e o título da janela.
  Ao **Perguntar**, recebe também o trecho que estiver selecionado na tela. O título pode ser desligado
  em **Ajustes > Informar o app em foco à IA**.
- As chaves ficam no cofre de senhas do sistema. O histórico e os áudios ficam no seu computador, sem
  criptografia e, de fábrica, para sempre. O prazo muda em **Histórico > O que fica guardado**.

A lista completa está em [o que sai do computador](docs/INSTALACAO.md#privacidade-o-que-sai-do-computador).

## Limites conhecidos

- **Não dite com o cursor numa senha.** O Prosa recusa o campo quando o programa avisa que é de senha, e
  nem todos avisam: o terminal nunca, o Firefox só com a acessibilidade ligada.
- **Terminal** recebe só textos de uma linha. Os maiores vão para um cartão, com botão de copiar.
- **GNOME, KDE e outros Wayland** não deixam colar: o texto vai para o cartão.
- **Logo depois de abrir o app**, a primeira faixa pode demorar a aparecer, até uns segundos num
  computador lento. Em sessões X11, ela pode aparecer vazia por um instante. A gravação já vale desde a tecla.
- **"Colado"** quer dizer que a tecla de colar foi enviada. Se o texto não apareceu, está no Histórico.
- **Windows e macOS**: os instaladores não têm assinatura reconhecida, e o sistema vai alertar.

[Os demais limites](docs/INSTALACAO.md#limites-conhecidos) estão no guia.

## Em que pé está

Versão 0.1.0, em desenvolvimento. Até aqui a fala foi sempre sintética.

- **Com IA de verdade:** ditado, tradução, perguntas e busca na web foram testados num Mac com as
  assinaturas do Claude (Claude Code) e do ChatGPT (Codex), com whisper.cpp e sem colar o resultado em
  outro programa. Nos testes em Linux, a IA da revisão era um servidor de mentira.
- **Nunca testados:** os provedores com chave de API, o Ollama e a assinatura do Google AI.
- **No GitHub**, em 25/12/2026, os testes automáticos passaram num Windows de verdade e num Arch x86_64, e
  de lá saíram os instaladores do Windows e do macOS (Apple e Intel). Ninguém os instalou ainda.

| Sistema | O que já foi visto funcionando | O que falta |
|---|---|---|
| Hyprland (aarch64) | O caminho inteiro numa máquina virtual com Hyprland 0.57.2 e whisper.cpp: atalhos do teclado, colagem, pergunta com seleção, tradução, repetição, limite de tempo, senha recusada, troca de tema e silenciar outros apps | Um Omarchy instalado de verdade, com microfone e placa de vídeo |
| Arch x86_64 | O pacote instala e faz um ditado literal inteiro no Sway, sem tela física e com o processador traduzido | O Hyprland num PC x86_64 |
| macOS (Apple Silicon) | Ditar, traduzir e perguntar, comandados pelo terminal, com whisper.cpp; faixa e cartão na tela | Atalhos, permissões e colagem |
| Windows (x64) | O programa abre e responde aos comandos do terminal, só no Wine | O instalador, as janelas, os atalhos e a colagem |

**Só a linha do Hyprland tem registro guardado**: o roteiro, com as respostas de cada passo, está em
[hyprland-verificacao.txt](docs/evidencias/hyprland-verificacao.txt), ao lado das imagens. O que dizem as
linhas do Arch x86_64, do macOS e do Windows foi visto durante o desenvolvimento, mas não foi gravado; do
macOS há só uma imagem da faixa e uma do cartão. Os atalhos num ditado longo, a abertura do app e o som
devolvido têm um registro à parte, no Sway: [sway-atalhos-e-abertura.txt](docs/evidencias/sway-atalhos-e-abertura.txt).

## Compilar

No Omarchy ou no Arch, dentro da pasta do projeto. O `makepkg` baixa o que falta, roda os testes e
instala:

```bash
cd packaging/aur
makepkg -si
```

No Windows e no macOS, com [Rust](https://rustup.rs), Node.js 24 e as ferramentas de compilação do
sistema:

```bash
npm --prefix ui ci
cd crates/prosa
npx @tauri-apps/cli@2.13.1 build --bundles nsis          # Windows
CI=true npx @tauri-apps/cli@2.13.1 build --bundles dmg   # macOS
```

Os detalhes e os testes estão em
[Compilar a partir do código](docs/INSTALACAO.md#compilar-a-partir-do-código).

## Para quem programa

- [Arquitetura](docs/ARQUITETURA.md), [contratos internos](docs/CONTRATOS.md) e
  [mapa funcional](docs/MAPA-FUNCIONAL.md)

## Licença

[MIT](LICENSE). O motor local inclui o [whisper.cpp](crates/prosa-local/vendor/whisper.cpp/LICENSE), também MIT.
