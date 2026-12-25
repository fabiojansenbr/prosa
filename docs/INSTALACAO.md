# Guia de instalação e uso

Escrito para quem não programa. Quando aparecer um bloco cinza, copie a linha, cole no terminal e
aperte Enter. No Omarchy, o terminal abre com `Super+Enter`, e colar nele é `Ctrl+Shift+V`.

O sinal **[não testado]** marca o que está no código ou na documentação dos fornecedores, mas que
não tem registro de ter sido visto funcionando no Prosa. Conferido em 25/12/2026.

- [Instalar no Omarchy](#instalar-no-omarchy)
- [Escolher quem transcreve e quem revisa](#escolher-quem-transcreve-e-quem-revisa)
- [Usar no dia a dia](#usar-no-dia-a-dia)
- [Atalhos](#atalhos)
- [Privacidade: o que sai do computador](#privacidade-o-que-sai-do-computador)
- [Tema do Omarchy](#tema-do-omarchy)
- [Limites conhecidos](#limites-conhecidos)
- [Resolver problemas](#resolver-problemas)
- [Windows e macOS](#windows-e-macos)
- [Outros Linux](#outros-linux)
- [Atualizar e desinstalar](#atualizar-e-desinstalar)
- [Compilar a partir do código](#compilar-a-partir-do-código)

## Instalar no Omarchy

**[não testado]** em um Omarchy instalado de verdade. O que já foi visto funcionando rodou num Arch
com Hyprland 0.57.2, em máquina virtual, com teclado e mouse virtuais e um arquivo de áudio no lugar do
microfone.

Você precisa de:

- Omarchy 4.5 ou mais novo, que é quando ele passou a aceitar outros programas de ditado. Para
  conferir, rode `omarchy version`.
- O arquivo do pacote, `prosa-0.1.0-1-x86_64.pkg.tar.zst`. Ele não está em nenhuma loja: vem de quem
  compilou, ou [de você mesmo](#compilar-a-partir-do-código).

**1. Instale o pacote.** Supondo que ele esteja em Downloads:

```bash
cd ~/Downloads
sudo pacman -U ./prosa-0.1.0-1-x86_64.pkg.tar.zst
```

O computador pede a sua senha e baixa o que faltar. Se vier também um arquivo `SHA256SUMS`, confira
antes se o pacote chegou inteiro com `sha256sum -c SHA256SUMS`; a resposta deve ser `OK` ou `SUCESSO`.

**2. Faça do Prosa o ditado do Omarchy.** Sem `sudo`:

```bash
omarchy-install-dictation-prosa
```

Ele copia os atalhos para `~/.config/prosa/shortcuts.lua`, seleciona o Prosa e recarrega o Hyprland.
No fim, lista os atalhos. Para conferir, `omarchy default dictation` deve responder `prosa`.

**3. Abra o Prosa.** Procure por ele no menu de aplicativos ou rode:

```bash
prosa
```

**4. Siga as boas-vindas.** São seis etapas: Começo, Transcrição, Revisão, Microfone, Atalhos e
Prática. Nas de Transcrição e Revisão, escolha quem faz cada trabalho e clique em **Testar** antes de
continuar. A próxima seção ajuda nessa escolha.

**5. Deixe-o aberto.** Fechar a janela não encerra o Prosa: ele continua na bandeja, a área de ícones
da barra. Para que abra sozinho ao ligar o computador, use **Ajustes > Abrir o Prosa ao entrar no
sistema** **[não testado]**. Se ele estiver fechado quando você apertar o atalho de ditar, o Omarchy o
abre. Nesse caso, e logo depois de entrar na sessão, a faixa pode demorar uns segundos a aparecer: a
gravação já está valendo.

Opcional: para o Prosa aparecer no menu em Setup > Defaults > Dictation, copie a entrada de
`/usr/share/prosa/omarchy/menu.jsonc` para dentro das chaves de
`~/.config/omarchy/extensions/omarchy-menu.jsonc` **[não testado]**.

## Escolher quem transcreve e quem revisa

O Prosa trabalha em duas etapas, e cada uma tem a sua escolha na página **Modelos**:

1. **Transcrição**: a sua voz vira texto bruto.
2. **Revisão**: o texto bruto é pontuado, limpo, traduzido ou respondido. Recebe só texto.

| Caminho | Transcrição | Revisão | Para quem |
|---|---|---|---|
| Chave de API | Sim | Sim | Quer o mais simples. Paga pelo uso |
| Assinatura que você já paga | **Não existe** | Sim, com ressalvas | Já assina Claude, ChatGPT ou Google AI |
| Na sua máquina | Sim, com whisper.cpp | Sim, com Ollama | Não quer que nada saia do computador |

O whisper.cpp e as assinaturas do Claude e do ChatGPT foram testados de verdade num Mac, com fala
sintética em português: ditado, tradução, perguntas e busca na web, sem colar em outro programa. Os
provedores com chave, o Ollama e a assinatura do Google AI, não **[não testado]**. Por isso existe o
botão **Testar**: use-o antes de confiar.

Dá para misturar. Transcrever na própria máquina e revisar com uma chave, por exemplo, mantém a voz
em casa e manda para fora só o texto.

> **Nenhuma assinatura cobre a transcrição.** Pagar Claude, ChatGPT ou Google AI não dá direito a
> transcrever pelo Prosa. A OpenAI, por exemplo, cobra a API
> [separada do ChatGPT](https://help.openai.com/en/articles/8156019). Você precisa de uma chave de API
> ou do whisper.cpp.

### Usar uma chave de API

Uma chave é uma senha comprida que o provedor gera para programas. O uso é cobrado por ele, direto na
sua conta lá, conforme o preço dele.

1. Em **Modelos**, escolha o provedor e clique em **Criar uma chave**. A página dele abre no navegador.
2. Crie a chave, copie, volte ao Prosa, cole e clique em **Guardar**. Ela vai para o cofre de senhas
   do sistema e não aparece mais na tela.
3. Clique em **Testar**. Na transcrição, o Prosa manda uma fala curta que vem com ele, não a sua voz.

| Etapa | Provedores | Já vem marcado |
|---|---|---|
| Transcrição | Groq, OpenAI, Mistral, Deepgram, ElevenLabs, Gemini, OpenRouter | Groq, modelo `whisper-large-v3-turbo` |
| Revisão | Anthropic, OpenAI, Gemini, Groq, OpenRouter | Anthropic, modelo `claude-haiku-5-5` |

Groq, OpenAI, Gemini e OpenRouter servem às duas etapas com a mesma chave. O campo **Modelo** pode
ficar vazio. Há ainda **Servidor próprio**, para quem tem um endereço compatível com a API da OpenAI;
a chave guardada só é enviada ao endereço para o qual foi criada. Com `http://` num endereço de outro
computador, o áudio, o texto e a chave viajam sem criptografia: o Prosa avisa e pede confirmação antes
de guardar a chave. Endereço com usuário ou senha dentro dele (`http://nome:senha@…`) é recusado.

### Usar uma assinatura que você já paga

Vale **só para a revisão**. O Prosa abre o programa oficial de linha de comando do fornecedor, já
instalado e conectado por você, e entrega o texto a ele. O Prosa não lê nem guarda a sua sessão.

| Assinatura | Instalar no Omarchy | Entrar na conta |
|---|---|---|
| Claude | `sudo pacman -S claude-code` | `claude` |
| ChatGPT | `sudo pacman -S openai-codex` | `codex login` |
| Google AI | `sudo pacman -S antigravity-cli` | `agy` |

O `claude-code` e o `antigravity-cli` vêm do repositório do Omarchy. Em outro sistema, use os
instaladores oficiais do [Claude Code](https://code.claude.com/docs/en/setup), do
[Codex](https://learn.chatgpt.com/docs/codex/cli) e do [Antigravity](https://antigravity.google). Depois de entrar, volte a **Modelos**,
escolha a linha correspondente, clique em **Verificar de novo** e em **Testar**.

O que cada fornecedor diz sobre isso:

- **Claude: a Anthropic não autoriza explicitamente este uso.** As
  [regras dela](https://code.claude.com/docs/en/legal-and-compliance) dizem que o login da assinatura
  é para o uso comum do Claude Code e dos aplicativos da própria Anthropic, que quem desenvolve
  produtos deve usar chave de API e que ela não permite a terceiros encaminhar pedidos pelas
  credenciais desses planos em nome dos usuários. O Prosa roda o Claude Code oficial, sem
  modificação, no seu computador e com o seu login, mas isso não é uma autorização. A Anthropic avisa
  que pode agir contra usos fora das regras sem aviso prévio. Na dúvida, use uma chave. O uso
  [desconta do limite do seu plano](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan).
- **ChatGPT:** o Codex aceita o login da assinatura, mas a OpenAI
  [recomenda chave de API](https://learn.chatgpt.com/docs/auth) quando ele é chamado por outros
  programas.
- **Google AI:** os [termos do Antigravity](https://antigravity.google/terms) permitem chamá-lo por
  outra ferramenta e sem janela. Eles também dizem que o Google usa o que passa por ali para melhorar
  produtos, que funcionários podem ler e que não se deve enviar nada confidencial. Dá para desligar
  esse uso nas configurações do Antigravity. Além disso, não há como desligar a busca na web dele: o
  Prosa só pode pedir que não busque. Ele também pode guardar no histórico dele os textos que recebe,
  e apagar um item no Prosa não o apaga lá.

### Fazer tudo na sua máquina

**Transcrição com whisper.cpp.** É o programa que transcreve sem internet. Instale-o; no Arch e no
Omarchy o pacote se chama `whisper-cpp`, com hífen:

```bash
sudo pacman -S whisper-cpp
```

Ele não traz nenhum modelo, que é o arquivo com o que ele aprendeu. Baixe um da
[página indicada pelo projeto](https://huggingface.co/ggerganov/whisper.cpp/tree/main):

| Arquivo | Tamanho | Quando usar |
|---|---|---|
| `ggml-large-v3-turbo.bin` | 1,6 GB | Melhor resultado desta lista; pede uma máquina boa |
| `ggml-large-v3-turbo-q5_0.bin` | 574 MB | Bom começo: o mesmo modelo, compactado |
| `ggml-small.bin` | 488 MB | Se o anterior ficar lento |
| `ggml-base.bin` | 148 MB | Computador modesto; erra mais |

Evite os que têm `.en` no nome: só entendem inglês. Para baixar o segundo e conferir se chegou inteiro:

```bash
mkdir -p ~/.local/share/whisper
cd ~/.local/share/whisper
curl -L --fail -O https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin
echo "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2  ggml-large-v3-turbo-q5_0.bin" | sha256sum -c
realpath ggml-large-v3-turbo-q5_0.bin
```

A última linha mostra o caminho completo, algo como `/home/voce/.local/share/whisper/ggml-…bin`. Em
**Modelos > Transcrição**, escolha **Neste computador**, cole esse caminho em **Arquivo do modelo** e
clique em **Testar**. Cole o caminho inteiro: `~` não funciona nesse campo.

*Mais rápido:* desse jeito o modelo é carregado a cada ditado. Se deixar o servidor do whisper.cpp
aberto, ele fica na memória:

```bash
whisper-server -m ~/.local/share/whisper/ggml-large-v3-turbo-q5_0.bin
```

O terminal precisa ficar aberto. Não acrescente `--host`: sem ele, só o seu computador fala com o
servidor. Depois escreva `http://localhost:8080` no campo **whisper-server**, logo abaixo do arquivo do
modelo. Se os dois campos estiverem preenchidos, vale o servidor; se só o arquivo estiver, o Prosa não
procura servidor nenhum; se os dois estiverem vazios, ele procura um na porta 8080.

*Fala sempre no mesmo idioma?* Aceite a sugestão de fixá-lo, que aparece ali mesmo. O whisper.cpp deixa
de fazer uma passada só para descobrir a língua, e os ditados curtos saem mais rápido. Quem mistura
idiomas deve deixar a detecção ligada.

**Revisão com Ollama.** O download do modelo passa de 6 GB, e ele precisa caber na memória. O serviço
fica ligado depois do segundo comando:

```bash
sudo pacman -S ollama
sudo systemctl enable --now ollama
ollama pull gemma4:e4b
```

Em **Modelos > Revisão**, escolha **Ollama**; o endereço já vem certo.

**Sem revisão nenhuma.** Em **Estilo > Revisão**, o nível **Literal** entrega a transcrição como veio.
Traduzir e perguntar continuam precisando de uma IA. Os ditados literais nunca vão para ela, nem para
aprender o seu estilo.

## Usar no dia a dia

1. Clique no campo onde quer escrever.
2. Segure o `Alt direito`, fale e solte. Ou aperte `Alt+Espaço`, fale e aperte de novo.
3. Uma faixa aparece no alto da tela com a onda da sua voz, o tempo e para onde o áudio vai: "neste
   computador" ou o nome do provedor. Enquanto o texto é escrito, ela mostra também para onde ele vai, ou
   "sem IA" no nível literal. Depois ela some e o texto está no campo.

Fique na mesma janela até o texto aparecer. Se você mudar, o Prosa não cola no lugar errado: mostra o
texto num cartão, com botão de copiar. Num terminal, um texto de mais de uma linha também vai para o
cartão, porque cada linha colada poderia ser executada sem você apertar Enter.

**Perguntar** depende do que está selecionado:

| Situação | O que acontece |
|---|---|
| Um trecho selecionado, e você pede uma mudança: "deixa mais formal" | O trecho é trocado. Num terminal, onde colar não substitui a seleção, o resultado sai no cartão |
| Um trecho selecionado, e você pergunta: "o que isso quer dizer?" | A resposta sai num cartão; o texto fica como estava |
| Nada selecionado, e você pergunta | Cartão com a resposta, com busca na web se preciso e se o provedor tiver |
| Cursor num campo, e você pede um texto: "escreve um e-mail pedindo o orçamento" | O rascunho entra no campo |
| "Procura tênis de corrida na Amazon" | O site abre com a busca pronta. Já vêm Google, YouTube, Amazon e GitHub; a lista está em **Ajustes > Sites** |

**Traduzir** vem com inglês e espanhol. A lista fica em **Ajustes > Traduzir para**; o primeiro é o
padrão, e dá para trocar na própria faixa enquanto fala.

Outras coisas úteis:

- **Dicionário**: cadastre nomes de pessoas, empresas e siglas. Aceita importar um CSV.
- **Estilo > Por aplicativo**: revisão e tom diferentes em cada programa.
- **Histórico**: mostra o texto bruto e o revisado e tem o botão **Repetir**, que refaz com o mesmo
  áudio. Um ditado cancelado também fica lá.
- **Ajustes > Limite por ditado**: vem em 15 minutos e vai até 60. No fim do tempo, o que foi falado é
  entregue normalmente.

## Atalhos

| | Omarchy | Windows | macOS |
|---|---|---|---|
| Ditar | `Alt direito` segurado, ou `Alt+Espaço` | `Alt direito` | `Fn` |
| Perguntar | `Alt+Shift+Espaço` | `Alt direito+Espaço` | `Fn+Espaço` |
| Traduzir | `Ctrl+Alt+Espaço` | `Alt direito+Shift` | `Fn+Shift` |
| Cancelar | `Esc` | `Esc` | `Esc` |

- **Segurar ou tocar.** Segure enquanto fala e solte, ou dê um toque curto para começar e outro para
  encerrar. No Omarchy, segurar só vale para ditar; perguntar e traduzir são um toque para começar e
  outro para encerrar.
- **O atalho de ditar encerra qualquer modo.**
- **Segurando um atalho, outro só troca o modo no primeiro meio segundo.** Depois disso ele não faz nada:
  a gravação segue até você soltar a tecla que a começou. A exceção é o de ditar, que encerra os outros
  modos.
- **`Esc` cancela** sem inserir nada. Fora da gravação, a tecla é dos outros programas.
- **Teclado com AltGr** (ABNT2 e internacional): no Omarchy, segure o `Alt direito` sozinho por um
  instante. Junto com outra tecla, ele continua digitando os caracteres dele.

**Trocar um atalho.** Em **Ajustes > Atalhos**, clique em **Adicionar** e aperte as teclas ou um botão
do mouse. No Omarchy falta mais um passo: clique em **Gravar atalhos no Hyprland**. O Hyprland só
aceita uma tecla junto de `Ctrl`, `Alt`, `Shift` ou `Super`, uma tecla de função ou um botão do mouse;
o Prosa avisa o que ele recusar. Os dois atalhos de ditar da tabela são do próprio Omarchy: tirá-los
no Prosa não os desliga.

**Pela linha de comando**, para quem gosta de montar os próprios atalhos:

| Comando | O que faz |
|---|---|
| `prosa` | Abre o Prosa, ou mostra a janela se já estiver aberto |
| `prosa toggle ditar` | Começa a gravar ou encerra. Também `perguntar` e `traduzir` |
| `prosa start ditar` e `prosa stop ditar` | O apertar e o soltar de um atalho segurado. O segundo só encerra a gravação que é dele |
| `prosa stop` | Encerra a gravação, seja qual for |
| `prosa cancel` | Descarta a gravação ou o que está sendo escrito |
| `prosa status --json` | Estado atual, para mostrar numa barra |
| `prosa show` | Mostra a janela |
| `prosa quit` | Encerra o Prosa |

## Privacidade: o que sai do computador

O Prosa não tem servidor, conta nem coleta de uso. O que sai vai direto para quem você escolheu.

| Escolha | O que sai | Para onde |
|---|---|---|
| Transcrição **neste computador** | Nada | |
| Transcrição com chave | O áudio de cada gravação, até 100 palavras do dicionário e os idiomas que você marcou | O provedor escolhido |
| Revisão com **Ollama** neste computador | Nada | |
| Revisão com chave ou assinatura | O texto transcrito, o dicionário, o perfil de estilo, o nome do programa em foco e o título da janela. Ao perguntar, também o trecho selecionado | O provedor escolhido |
| Ditado **literal** | Nada além da transcrição | |
| Busca na web, ao perguntar sem seleção | A pergunta | O provedor da revisão e o buscador que ele usa |
| Pedir para abrir um site | Os termos da busca | O site |

Cuidados:

- **Título da janela.** Pode trazer assunto de e-mail ou nome de documento. Para não enviar, desligue
  **Ajustes > Informar o app em foco à IA**.
- **Dicionário.** As palavras ficam guardadas aqui, mas vão junto com o áudio para quem transcreve e com
  o texto para quem revisa, inclusive as aprendidas sozinhas. Não cadastre o que esses dois serviços não
  podem ver.
- **Perfil de estilo.** De tempos em tempos, até 20 transcrições recentes do mesmo tipo de programa vão
  para a IA da revisão, que descreve como você escreve. Ficam de fora os ditados no nível Literal e os de
  programas que hoje têm esse nível. Para impedir de vez, desligue **Estilo > Aprender meu estilo**.
- **O que o provedor faz com os dados** é regra dele, não do Prosa. Leia a política antes de ditar
  algo confidencial.
- **Seleção.** Só é lida no modo Perguntar.

**O que fica no seu computador:**

| | Linux | macOS | Windows |
|---|---|---|---|
| Preferências | `~/.config/prosa` | `~/Library/Application Support/prosa` | `%APPDATA%\prosa` |
| Histórico, áudios, dicionário e estilo | `~/.local/share/prosa` | a mesma pasta | `%LOCALAPPDATA%\prosa` |
| Chaves | Cofre de senhas da sessão | Chaves (Keychain) | Gerenciador de Credenciais |

O histórico e os áudios não são criptografados, embora só o seu usuário possa abri-los no Linux e no
macOS. De fábrica, ficam guardados para sempre. Em **Histórico > O que fica guardado** dá para manter
por um ano, um mês, uma semana, 24 horas ou nunca, e desligar só o áudio. Diminuir o prazo apaga na
hora o que passou dele. Com **nunca**, um ditado que falhar não pode ser repetido.

O microfone só fica aberto enquanto você grava ou faz o teste.

## Tema do Omarchy

O Prosa usa as cores do tema ativo do Omarchy e muda junto com ele. Não precisa configurar nada:
ele lê o `colors.toml` que o Omarchy publica em `~/.local/state/omarchy/current/theme` e ajusta o
contraste para o texto continuar legível.

Prefere o visual próprio do Prosa? Em **Ajustes > Aparência e início**, troque **Como o Omarchy** por
**Papel claro** ou **Papel escuro**. Ali também dá para pôr a faixa de gravação no pé da tela.

## Limites conhecidos

- **"Colado" quer dizer que a tecla de colar foi enviada** com a janela certa em foco. Nem todo
  programa confirma que recebeu. Se o texto não apareceu, ele está no **Histórico**.
- **Campo de senha.** O Prosa não cola nem lê quando sabe que o campo é de senha, mas nem todo programa
  informa isso. O Firefox, por exemplo, só informa com a acessibilidade da sessão ligada, e um terminal
  pedindo a senha do `sudo` parece um texto qualquer. Não dite com o cursor numa senha.
- **Área de transferência.** O texto passa por ela, e o que você tinha copiado volta em cerca de um
  segundo. Uma imagem copiada volta em um só formato.
- **Terminais** recebem `Ctrl+Shift+V`. Um que use outra tecla para colar não vai receber o texto. Texto
  de mais de uma linha vai para o cartão.
- **Aprender com correções**, no Hyprland, só enxerga o trecho que você seleciona ao corrigir; o Linux
  não deixa ler o campo inteiro.
- **GNOME, KDE e outros ambientes Wayland** não deixam colar automaticamente. O texto vai para o cartão
  e você copia.
- **Fala sussurrada** só tem o volume aumentado. O resultado depende do modelo.
- **Idiomas** dependem do provedor e do modelo escolhidos.

## Resolver problemas

| O que aparece | O que fazer |
|---|---|
| `omarchy-install-dictation-prosa` responde "Não encontrei omarchy-dictation-use no PATH" | O Omarchy é antigo ou não é um Omarchy. Atualize com `omarchy update`, ou veja [Outros Linux](#outros-linux) |
| O atalho não faz nada | Rode `omarchy default dictation`; deve responder `prosa`. Se não, repita o passo 2. Depois teste `prosa toggle ditar` no terminal: se a faixa aparecer, o problema está no atalho |
| Trocou o atalho em Ajustes e nada mudou | Clique em **Gravar atalhos no Hyprland** |
| `Ctrl+Alt+Espaço` abre outro ditado | O Superwhisper, que vem no Omarchy, usa essa mesma combinação. Troque o atalho de traduzir no Prosa ou, se não usa mais o outro, remova-o com `omarchy-remove-dictation-superwhisper` **[não testado]** |
| "O Prosa não está aberto." | Rode `prosa` |
| "Falta configurar: chave de API (…)" | Em **Modelos**, guarde a chave ou escolha outro provedor |
| "o cofre de senhas do sistema está bloqueado" ou "não está disponível" | As chaves precisam de um cofre como o `gnome-keyring`, que vem no Omarchy. Saia da sessão, entre de novo e desbloqueie-o se pedir senha. Sem cofre, ainda funcionam as opções sem chave |
| "Chave ou login recusado por …" | Chave errada ou apagada: em **Modelos**, clique em **Trocar**. Na assinatura, rode de novo o comando de entrada, como `claude` ou `codex login` |
| "Limite de uso atingido em …" | Acabou o crédito ou o limite do plano naquele provedor. Espere ou troque |
| "Falta configurar: whisper.cpp (não encontrei o programa whisper-cli)" | `sudo pacman -S whisper-cpp` |
| "modelo do whisper.cpp (não encontrei …)" | O caminho está errado ou começa com `~`. Cole a saída do `realpath` |
| "Microfone indisponível: não chegou nenhum som" | O microfone está mudo ou é o errado. Teste em **Ajustes > Microfone** |
| "Não ouvi nenhuma fala" | Fale mais perto ou deixe ligado **Reforçar fala baixa** |
| O texto foi para o cartão | O cartão diz o motivo: a janela mudou, a tela bloqueou, uma tecla ficou presa ou o cursor não estava num campo |
| Transcreve no idioma errado | Marque os idiomas em **Ajustes > Idiomas que você fala** |
| "Silenciar outros apps" não silencia | Precisa do `pactl`: `sudo pacman -S libpulse` |
| Está lento com whisper.cpp | Fixe um só idioma, deixe o `whisper-server` aberto e com o endereço em **Modelos**, ou use um modelo menor |

Nada disso resolveu? Encerre com `prosa quit`, rode `prosa` num terminal e tente de novo: os erros
internos aparecem ali.

## Windows e macOS

**[não testado]** nos dois sistemas, da instalação ao uso completo. No macOS, ditar, traduzir e perguntar
foram vistos funcionando, comandados pelo terminal; atalhos, permissões e colagem, não. No Windows, o
programa só foi visto abrindo e respondendo aos comandos no **Wine**, que imita o Windows no Linux: num
Windows de verdade rodaram apenas os testes automáticos, e nenhuma janela dele foi vista. Os instaladores
saem do GitHub Actions ou de uma [compilação sua](#compilar-a-partir-do-código).

**Windows.** Rode `Prosa_0.1.0_x64-setup.exe`. Se preferir não instalar, descompacte
`Prosa_0.1.0_x64-portatil.zip` e abra `prosa.exe`, sem separar os dois arquivos da pasta; essa versão
precisa do [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), que o Windows 11 já
traz. O programa não tem assinatura digital, então o Windows deve
alertar; só siga em frente se confiar em quem lhe deu o arquivo. Se o microfone estiver bloqueado, o
Prosa abre a tela de privacidade certa. O texto não entra em programas abertos como administrador, e
a tecla `Fn` não serve de atalho.

**macOS 13 ou mais novo.** Há um dmg para Apple Silicon (`aarch64`) e outro para Intel (`x64`). Abra e
arraste o Prosa para Aplicativos. Ele não é notarizado pela Apple: na primeira vez o sistema deve
bloquear, e a liberação fica em Ajustes do Sistema > Privacidade e Segurança. O Prosa vive na barra de
menus, sem ícone no Dock, e pede duas permissões: **Microfone** e **Acessibilidade**, esta para ouvir
o atalho e colar o texto. Depois de atualizar, pode ser preciso conceder a Acessibilidade de novo. Se
a tecla `Fn` abrir os emojis, desligue isso em Ajustes do Sistema > Teclado.

Nos dois, o whisper.cpp também serve para transcrever sem nuvem, com o programa `whisper-cli` ou com um
`whisper-server` aberto.

## Outros Linux

O pacote serve para Arch com Hyprland sem Omarchy; foi assim que ele foi testado, em máquina
virtual. Com a configuração em Lua, do
Hyprland 0.57 em diante, acrescente esta linha ao seu `~/.config/hypr/hyprland.lua`:

```lua
dofile("/usr/share/prosa/omarchy/hyprland.lua")
```

Se depois você trocar os atalhos no Prosa, ele diz qual linha usar no lugar dela.

No Sway, ditar e colar num terminal foi testado sem tela física; no X11, não **[não testado]**. Nos
dois, ligue você mesmo os atalhos do ambiente aos comandos `prosa toggle …`. Para colar, o Sway precisa do `wtype`, e o X11, do `xclip` e do `xdotool`.

## Atualizar e desinstalar

**Atualizar**: encerre com `prosa quit`, instale o pacote novo com `sudo pacman -U` e abra de novo. Os
seus dados ficam.

**Desinstalar**: antes de tudo, escolha outro ditado no menu do Omarchy, em Setup > Defaults >
Dictation, ou os atalhos ficarão sem dono. Se quiser apagar as chaves, use o botão **Apagar** de cada
uma em **Modelos**. Se ligou o início automático, desligue-o em **Ajustes**. Então:

```bash
prosa quit
sudo pacman -R prosa
```

Isso não toca nos seus textos. Para apagar também preferências, histórico, áudios e dicionário, sem
volta:

```bash
rm -r ~/.config/prosa ~/.local/share/prosa
```

## Compilar a partir do código

Esta parte pede alguma familiaridade com o terminal.

### Pacote para Omarchy e Arch

Dentro da pasta do projeto:

```bash
cd packaging/aur
makepkg -si
```

O `makepkg` instala as ferramentas que faltam, baixa as dependências, compila, roda os testes e
instala. O pacote fica nessa mesma pasta. Para só gerar o arquivo, sem instalar, use `makepkg -s`.
Ele compila a pasta como ela está, inclusive mudanças que ainda não estão em um commit.

### Windows e macOS

É preciso [Rust](https://rustup.rs) atual, Node.js 24 e as ferramentas de compilação do sistema: no
Windows, as "C++ Build Tools" do Visual Studio; no macOS, `xcode-select --install`. Na pasta do projeto:

```bash
npm --prefix ui ci
cd crates/prosa
npx @tauri-apps/cli@2.13.1 build --bundles nsis          # Windows
CI=true npx @tauri-apps/cli@2.13.1 build --bundles dmg   # macOS
```

Rode só a linha do seu sistema. No macOS, o `CI=true` evita que o empacotador comande o Finder para
arrumar a janela do dmg, o que pode pedir permissão ou travar.
O resultado sai em `target/release/bundle`, na raiz do projeto.

### Pelo GitHub Actions

O arquivo [`.github/workflows/pacotes.yml`](../.github/workflows/pacotes.yml) gera o pacote do Arch, o
instalador do Windows e os dois dmg, cada um com um `SHA256SUMS`. Ele roda quando alguém pede, em
Actions > Pacotes > Run workflow, ou quando uma tag como `v0.1.0` é enviada. Não usa segredos nem
publica nada: os arquivos ficam na página da execução. Em 25/12/2026 cada parte já passou, em duas
execuções, porque na primeira a do Linux falhou: testes no Arch x86_64 e no Windows, o pacote, o
instalador e os dois dmg. No macOS ele só monta o dmg, sem rodar os testes.

### Testes e desenvolvimento

```bash
npm --prefix ui ci
npm --prefix ui run check
npm --prefix ui test
npm --prefix ui run build
cargo test --workspace
```

A interface precisa ser gerada antes, porque o Rust a embute no programa. Três variáveis ajudam a
testar sem mexer no seu uso normal: `PROSA_HOME=/pasta/absoluta` isola preferências, histórico e
instância; `PROSA_TEST_WAV=arquivo.wav` toma o lugar do microfone; `PROSA_HIDDEN=1` abre só na bandeja.
