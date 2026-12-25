# Guia de instalação e uso

Escrito para quem não programa. Quando aparecer um bloco cinza, copie a linha, cole no terminal e
aperte Enter. No Omarchy, o terminal abre com `Super+Enter`, e colar nele é `Ctrl+Shift+V`.

O sinal **[não testado]** marca o que está no código ou na documentação dos fornecedores, mas que
não tem registro de ter sido visto funcionando no Prosa. Conferido em 25/12/2026.

- [Instalar no Omarchy](#instalar-no-omarchy)
- [Escolher quem transcreve e quem revisa](#escolher-quem-transcreve-e-quem-revisa)
- [Ditar sem internet](#fazer-tudo-na-sua-máquina)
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

Num Omarchy instalado, com uma RTX 5070 e microfone USB, ditar, traduzir e perguntar já funcionaram. O resto
foi visto num Arch com Hyprland 0.57.2, em máquina virtual. O [roteiro de teste](ROTEIRO-DE-TESTE.md) lista o
que conferir.

Você precisa de:

- Omarchy 4.5 ou mais novo, que é quando ele passou a aceitar outros programas de ditado. Para
  conferir, rode `omarchy version`.
- O arquivo do pacote, `prosa-0.1.0-6-x86_64.pkg.tar.zst`. Ele não está em nenhuma loja: vem de quem
  compilou, ou [de você mesmo](#compilar-a-partir-do-código).

**1. Instale o pacote.** Supondo que ele esteja em Downloads:

```bash
cd ~/Downloads
sudo pacman -U ./prosa-0.1.0-6-x86_64.pkg.tar.zst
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

O terminal fica livre em seguida, e fechá-lo não fecha o Prosa.

**4. Siga as boas-vindas.** São seis etapas: Começo, Transcrição, Revisão, Microfone, Atalhos e
Prática. Para manter a voz no computador, escolha **Neste computador** em **Transcrição** e clique
em **Baixar o modelo recomendado**. Pode continuar enquanto baixa. Espere o modelo ficar pronto para
praticar. Se escolher um serviço na nuvem, use **Testar** antes de confiar nele.

**5. Deixe-o aberto.** Fechar a janela não encerra o Prosa: ele continua na bandeja, a área de ícones
da barra. Para que abra sozinho ao ligar o computador, use **Ajustes > Abrir o Prosa ao entrar no
sistema** **[não testado]**. Se ele estiver fechado quando você apertar o atalho de ditar, o Omarchy o
abre. Nesse caso, e logo depois de entrar na sessão, a cápsula pode demorar uns segundos a aparecer: a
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
| Na sua máquina | Sim, com Whisper integrado | Sim, com Ollama | Não quer que nada saia do computador |

Antes da integração do motor, os testes num Mac usaram o whisper.cpp e as assinaturas do Claude e
do ChatGPT, com fala sintética em português. Cobriram ditado, tradução, perguntas e busca na web,
sem colar em outro programa. Os
provedores com chave e a assinatura do Google AI, não **[não testado]**. Por isso existe o
botão **Testar**: use-o antes de confiar.

Dá para misturar. Transcrever na própria máquina e revisar com uma chave, por exemplo, mantém a voz
em casa e manda para fora só o texto.

> **Nenhuma assinatura cobre a transcrição.** Pagar Claude, ChatGPT ou Google AI não dá direito a
> transcrever pelo Prosa. A OpenAI, por exemplo, cobra a API
> [separada do ChatGPT](https://help.openai.com/en/articles/8156019). Você precisa de uma chave de API
> ou de um modelo baixado no Prosa.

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

**Transcrição.** O Whisper já vem no Prosa. Depois de baixar um modelo, dá para transcrever sem
internet. A voz fica no computador. Se escolher uma revisão na nuvem, o texto vai para o serviço
escolhido. Para ditar sem mandar nenhum dos dois, use **Estilo > Revisão > Literal** ou o Ollama local.
Com o Literal, um app que tenha regra própria em **Por aplicativo** continua mandando o texto para a
IA; o Prosa mostra quais são e deixa mudar todos de uma vez. Perguntar e traduzir sempre usam a IA.

1. Abra **Modelos > Transcrição > Neste computador**. Comece pelo modelo recomendado.
2. Confira o espaço livre e clique em **Baixar**. O arquivo vem do Hugging Face. O Prosa confere a
   soma SHA-256 antes de liberar o modelo. Se cancelar ou perder a conexão, clique em **Baixar** de
   novo para retomar.
3. Clique em **Usar**. Para trocar, baixe outro e escolha **Usar** na linha dele. Use **Apagar** no
   antigo para recuperar espaço. Quem já tem um modelo compatível pode abrir **Usar um arquivo meu**
   e informar o caminho completo do arquivo. Modelos com `.en` no nome só entendem inglês.

**Qual escolher?** Basta baixar um. Reserve cerca de 1 GB livre para o maior. Se guardar vários,
some os tamanhos e deixe espaço também para o histórico de áudio.

| Modelo | Download e disco | Memória medida | Quando escolher |
|---|---|---|---|
| Preciso | 874 MB | 1,21 GB | Placa dedicada ou Mac com Apple Silicon |
| Preciso compacto | 574 MB | 840 MB | Placa com menos memória ou Mac com Apple Silicon de 8 GB |
| Equilibrado | 264 MB | 840 MB | Processador, Mac Intel ou vídeo integrado de PC |
| Equilibrado compacto | 190 MB | 730 MB | Pouca memória livre no processador |
| Leve | 82 MB | 420 MB | Se o Equilibrado demorar demais. Erra mais |

A memória foi medida num Mac mini M2 de 24 GB, na placa para os dois primeiros e no processador
para os outros. Com gravações em português de 5 segundos, a espera mediana do fim da fala ao texto
foi de 293 ms no Preciso na placa e 197 ms no Equilibrado no processador. A revisão leva tempo à
parte. [Veja as condições da medição](../crates/prosa-local/INTEGRACAO.md#8-o-que-foi-medido).
Os resultados variam. Faltam testes com microfone real, Omarchy instalado, Windows de verdade e
placas AMD, Intel e NVIDIA.

**Onde rodar.** Deixe em **Automático** para o Prosa escolher. Sem uma placa compatível ou se
faltar memória nela, ele tenta o processador. Para evitar a placa, selecione **Só o processador**.
Em computadores x86_64, o motor requer AVX2, FMA, F16C e BMI2. No Linux aarch64,
requer dotprod e FP16.

No Omarchy, só precisa de Vulkan para usar a placa. Se o driver ainda não estiver instalado,
use a linha da sua placa **[não testado]**. Na NVIDIA, confira se a versão do `nvidia-utils`
corresponde ao driver do sistema.

| Placa | Comando |
|---|---|
| AMD | `sudo pacman -S --needed vulkan-icd-loader vulkan-radeon` |
| Intel | `sudo pacman -S --needed vulkan-icd-loader vulkan-intel` |
| NVIDIA | `sudo pacman -S --needed vulkan-icd-loader nvidia-utils` |

Encerre o Prosa e abra de novo. Em **Onde rodar**, confira se a placa aparece. O primeiro ditado
pode demorar enquanto o Prosa prepara a placa. Em **Soltar a memória depois de**, escolha 5, 30
ou 60 minutos sem uso, ou nunca. O padrão é 30 minutos. Depois disso, o próximo ditado precisa
carregar o modelo de novo.

**Enquanto fala.** Ligue **Mostrar o texto enquanto falo** para ver uma prévia. Ela só
aparece com **Faixa** escolhida em **Ajustes > Aparência e início > Enquanto grava**. As
palavras podem mudar até o fim da frase. Só o resultado final é colado. Se sempre dita na mesma
língua, fixe o idioma para evitar erros em frases curtas.

**Revisão com Ollama.** O download do modelo passa de 6 GB (9,5 GB no Mac), e ele precisa caber na memória. O serviço
fica ligado depois do segundo comando:

```bash
sudo pacman -S ollama
sudo systemctl enable --now ollama
ollama pull gemma4:e4b
```

Em **Modelos > Revisão**, escolha **Ollama**; o endereço já vem certo. O primeiro ditado demora enquanto o modelo abre;
depois, ele fica na memória por 30 minutos. Testado num Mac com o `gemma4:e4b`: de 1 a 4 segundos por
ditado, com uma revisão mais simples que a dos modelos na nuvem.

**Ditados curtos.** Um ditado de até 5 palavras sai como foi transcrito, sem esperar a IA. Ele ainda vai
para ela se tiver hesitação, correção no meio da fala, pontuação ditada ou um nome quase igual a um do
dicionário, e nos apps em que você definiu tom ou instrução. O limite fica em **Estilo > Revisão > Entregar
sem a IA**. Em **Histórico**, **Repetir** sempre passa pela IA.

**Sem revisão nenhuma.** Em **Estilo > Revisão**, o nível **Literal** entrega a transcrição como veio.
Traduzir e perguntar continuam precisando de uma IA. Os ditados literais nunca vão para ela, nem para
aprender o seu estilo.

## Usar no dia a dia

1. Clique no campo onde quer escrever.
2. Segure o `Alt direito`, fale e solte. Ou aperte `Alt+Espaço`, fale e aperte de novo.
3. As bordas da tela se acendem e seguem a sua voz. Enquanto o texto é escrito, duas luzes correm em
   volta da tela; depois elas somem e o texto está no campo. Cada modo tem as suas cores, tiradas do tema:
   assim dá para ver se o atalho foi o certo. Luz cinza e fraca é o microfone ainda abrindo: espere para
   falar. No último minuto do limite, a luz pulsa.

Em **Ajustes > Aparência e início > Enquanto grava** dá para trocar o brilho por:

- **Cápsula**: pequena, no pé da tela, com barras que seguem a voz. Passe o mouse para encerrar, cancelar
  ou trocar o idioma da tradução.
- **Faixa**: larga, com o tempo e para onde vão o áudio e o texto: "neste computador" ou o nome do provedor.

Avisos e erros aparecem sempre por escrito, numa cápsula ou na faixa. O brilho só existe no Linux, em
ambientes como o Hyprland; no Windows, no macOS, no GNOME e em sessões X11 vale a cápsula.

Fique na mesma janela até o texto aparecer. Se você mudar, o Prosa não cola no lugar errado: mostra o
texto num cartão, com botão de copiar. Num terminal, um texto de mais de uma linha também vai para o
cartão, porque cada linha colada poderia ser executada sem você apertar Enter. Se o seu terminal só cola e
espera o Enter, ligue **Ajustes > Gravação > Colar várias linhas no terminal**.

**Perguntar** depende do que está selecionado:

| Situação | O que acontece |
|---|---|
| Um trecho selecionado, e você pede uma mudança: "deixa mais formal" | O trecho é trocado. Num terminal, onde colar não substitui a seleção, o resultado sai no cartão |
| Um trecho selecionado, e você pergunta: "o que isso quer dizer?" | A resposta sai num cartão; o texto fica como estava |
| Um trecho selecionado, e você pede algo que precisa da internet: "pesquisa o ano e completa a frase" | O Prosa busca na web só com o que você falou e depois troca o trecho |
| Nada selecionado, e você pergunta | Cartão com a resposta, com busca na web se preciso e se o provedor tiver |
| Cursor num campo, e você pede um texto: "escreve um e-mail pedindo o orçamento" | O rascunho entra no campo |
| "Procura tênis de corrida na Amazon" | O site abre com a busca pronta. Já vêm Google, YouTube, Amazon, GitHub, Gmail, Google Agenda, Drive, Maps e Wikipédia; a lista está em **Ajustes > Sites** |

**Traduzir** vem com inglês e espanhol. A lista fica em **Ajustes > Traduzir para**; o primeiro é o
padrão, e dá para trocar enquanto fala, na cápsula (com o mouse por cima) ou na faixa.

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
do mouse. No Omarchy a mudança vale na hora, desde que os atalhos já tenham sido gravados uma vez no
Hyprland, o que o passo 2 da instalação faz. O Prosa avisa se o Hyprland recusar o atalho ou se
outro programa dele usar as mesmas teclas. Os dois atalhos de ditar da tabela são do próprio Omarchy:
tirá-los no Prosa não os desliga.

- **Só modificadores**, como `Ctrl+Shift`: no Omarchy vale ao soltar, e só se nenhuma outra tecla entrou
  no meio. `Ctrl+Shift+V` continua colando.
- **`Ctrl+Espaço`** é também o prefixo do tmux e do Herdr. Com um terminal em foco ele fica com o terminal;
  para mudar isso, veja `in_terminal` em `~/.config/prosa/shortcuts.lua`.
- **`Alt direito` com outro modificador** não é aceito no Hyprland.

**Pela linha de comando**, para quem gosta de montar os próprios atalhos:

| Comando | O que faz |
|---|---|
| `prosa` | Abre o Prosa, ou mostra a janela se já estiver aberto |
| `prosa toggle ditar` | Começa a gravar ou encerra. Também `perguntar` e `traduzir` |
| `prosa toggle traduzir en` ou `prosa start traduzir en` | Traduz para inglês só nesta gravação. Use um código de “Traduzir para”. Sem o código, vale o primeiro idioma |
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
| Busca na web, ao perguntar | O que você falou. Um trecho selecionado não entra na busca | O provedor da revisão e o buscador que ele usa |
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
| Modelos, histórico, áudios, dicionário e estilo | `~/.local/share/prosa` | a mesma pasta | `%LOCALAPPDATA%\prosa` |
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
**Papel claro** ou **Papel escuro**. Ali também se escolhe o que aparece
enquanto grava e em que borda da tela.

## Limites conhecidos

- **"Colado" quer dizer que a tecla de colar foi enviada** com a janela certa em foco. Nem todo
  programa confirma que recebeu. Se o texto não apareceu, ele está no **Histórico**.
- **Campo de senha.** O Prosa não cola nem lê quando sabe que o campo é de senha, mas nem todo programa
  informa isso. O Firefox, por exemplo, só informa com a acessibilidade da sessão ligada, e um terminal
  pedindo a senha do `sudo` parece um texto qualquer. Não dite com o cursor numa senha.
- **Área de transferência.** O texto passa por ela, e o que você tinha copiado volta em cerca de um
  segundo. Uma imagem copiada volta em um só formato.
- **Terminais** recebem `Ctrl+Shift+V`. Um que use outra tecla para colar não vai receber o texto. Texto
  de mais de uma linha vai para o cartão, a não ser que você ligue **Colar várias linhas no terminal**.
- **Aprender com as minhas correções** acompanha o campo na janela de origem por até dois minutos
  depois de colar. No Linux, o Prosa usa a acessibilidade (AT-SPI). Se o app não mostrar o campo,
  no Hyprland e no Sway também vale selecionar o trecho corrigido. Terminais ficam de fora e muitos
  apps Electron ou Chromium sem acessibilidade não mostram o texto. Nesses casos, abra o item no
  **Histórico**, selecione o nome ou digite a grafia certa e clique em **Adicionar ao dicionário**.
- **GNOME, KDE e outros ambientes Wayland** não deixam colar automaticamente. O texto vai para o cartão
  e você copia.
- **Fala sussurrada** só tem o volume aumentado. O resultado depende do modelo.
- **Idiomas** dependem do provedor e do modelo escolhidos.

## Resolver problemas

| O que aparece | O que fazer |
|---|---|
| `omarchy-install-dictation-prosa` responde "Não encontrei omarchy-dictation-use no PATH" | O Omarchy é antigo ou não é um Omarchy. Atualize com `omarchy update`, ou veja [Outros Linux](#outros-linux) |
| O atalho não faz nada | Rode `omarchy default dictation`; deve responder `prosa`. Se não, repita o passo 2. Depois teste `prosa toggle ditar` no terminal: se a tela mostrar que está gravando, o problema está no atalho |
| Trocou o atalho em Ajustes e nada mudou | Clique em **Gravar atalhos no Hyprland** e leia o aviso ao lado do botão |
| `Ctrl+Alt+Espaço` abre outro ditado | O Superwhisper, que vem no Omarchy, usa essa mesma combinação. Troque o atalho de traduzir no Prosa ou, se não usa mais o outro, remova-o com `omarchy-remove-dictation-superwhisper` **[não testado]** |
| "O Prosa não está aberto." | Rode `prosa` |
| "Falta configurar: chave de API (…)" | Em **Modelos**, guarde a chave ou escolha outro provedor |
| "o cofre de senhas do sistema está bloqueado" ou "não está disponível" | As chaves precisam de um cofre como o `gnome-keyring`, que vem no Omarchy. Saia da sessão, entre de novo e desbloqueie-o se pedir senha. Sem cofre, ainda funcionam as opções sem chave |
| "Chave ou login recusado por …" | Chave errada ou apagada: em **Modelos**, clique em **Trocar**. Na assinatura, rode de novo o comando de entrada, como `claude` ou `codex login` |
| "Limite de uso atingido em …" | Acabou o crédito ou o limite do plano naquele provedor. Espere ou troque |
| O download parou | Confira a conexão e o espaço livre. Clique em **Baixar** de novo |
| O modelo não abre | Se usou um arquivo seu, confira o caminho. Para um modelo do catálogo, apague e baixe de novo |
| A placa não aparece | Confira os drivers em [Onde rodar](#fazer-tudo-na-sua-máquina). O Prosa ignora placas emuladas |
| O Prosa fecha ao usar a placa | Em **Onde rodar**, escolha **Só o processador**. Se nem abrir, com o app fechado edite `config.json` na pasta de preferências e defina `"local_device": "cpu"` dentro de `"stt"` |
| Demora para transcrever | Experimente o Equilibrado ou o Leve. Se só demora depois de uma pausa, aumente o tempo até soltar a memória |
| "Microfone indisponível: não chegou nenhum som" | O microfone está mudo ou é o errado. Teste em **Ajustes > Microfone** |
| "Abrindo o microfone. Espere para falar" | É comum com fone Bluetooth. Comece a falar quando ouvir o som de início ou vir a onda da voz |
| "O microfone falhou por … s" | O sistema perdeu um pedaço do som, ou você começou a falar antes de o microfone abrir. Confira o texto. Se repetir, use outro microfone ou um com fio |
| "Não ouvi nenhuma fala" | Fale mais perto ou deixe ligado **Reforçar fala baixa** |
| O texto foi para o cartão | O cartão diz o motivo: a janela mudou, a tela bloqueou, uma tecla ficou presa ou o cursor não estava num campo |
| Transcreve no idioma errado | Marque os idiomas em **Ajustes > Idiomas que você fala** |
| "Silenciar outros apps" não silencia | Precisa do `pactl`: `sudo pacman -S libpulse` |

Nada disso resolveu? Encerre com `prosa quit`, rode `prosa 2>&1 | tee ~/prosa.log` e tente de novo: os
erros internos aparecem ali e ficam guardados em `prosa.log`. Aberto assim, o Prosa fecha junto com o
terminal.

## Windows e macOS

**[não testado]** nos dois sistemas, da instalação ao uso completo. No macOS, ditar, traduzir e perguntar
foram vistos funcionando, comandados pelo terminal; atalhos, permissões e colagem, não. No Windows, o
programa só foi visto abrindo e respondendo aos comandos no **Wine**, que imita o Windows no Linux: num
Windows de verdade rodaram apenas os testes automáticos, e nenhuma janela dele foi vista. Os instaladores
saem do GitHub Actions ou de uma [compilação sua](#compilar-a-partir-do-código).

**Windows.** Rode `Prosa_0.1.0_x64-setup.exe`. O Prosa precisa do
[WebView2](https://developer.microsoft.com/microsoft-edge/webview2/), que o Windows 11 já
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

Nos dois, [baixe o modelo no Prosa](#fazer-tudo-na-sua-máquina). No Windows, o driver de vídeo
fornece o Vulkan. No Mac com Apple Silicon, a aceleração usa Metal. No Mac Intel, só o processador.

## Outros Linux

O pacote serve para Arch com Hyprland sem Omarchy; foi assim que ele foi testado, em máquina
virtual. Com a configuração em Lua, do
Hyprland 0.57 em diante, acrescente esta linha ao seu `~/.config/hypr/hyprland.lua`:

```lua
dofile("/usr/share/prosa/omarchy/hyprland.lua")
```

Se depois você trocar os atalhos no Prosa, ele diz qual linha usar no lugar dela.

No Sway, ditar e colar num terminal foi testado sem tela física; no X11, não **[não testado]**. Nos
dois, ligue você mesmo os atalhos do ambiente aos comandos `prosa toggle …` e `prosa cancel`: ali o Esc não
cancela sozinho. Se preferir um botão de cancelar na tela, escolha **Cápsula** em **Ajustes**. Para colar, o Sway precisa do `wtype`, e o X11, do `xclip` e do `xdotool`.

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

Isso não toca nos seus textos. Para apagar também preferências, modelos, histórico, áudios e dicionário, sem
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
A compilação usa CMake, Clang, `shaderc`, `spirv-headers` e `vulkan-headers`, mesmo em máquinas
sem placa. A primeira compilação dos programas da placa pode demorar.

### Windows e macOS

É preciso [Rust](https://rustup.rs) atual, Node.js 24 e CMake. No macOS, instale as ferramentas
do Xcode com `xcode-select --install`. No Windows, instale as C++ Build Tools do Visual Studio e o
[Vulkan SDK 1.4 para x64](https://vulkan.lunarg.com/sdk/home). Abra um novo PowerShell e defina
`$env:CARGO_TARGET_DIR = 'C:\t'` para evitar caminhos longos. Na pasta do projeto, rode os dois
primeiros comandos e a linha do seu sistema.

```bash
npm --prefix ui ci
cd crates/prosa
npx @tauri-apps/cli@2.13.1 build --bundles nsis          # Windows
CI=true npx @tauri-apps/cli@2.13.1 build --bundles dmg   # macOS
```

No macOS, o `CI=true` evita que o empacotador comande o Finder para
arrumar a janela do dmg, o que pode pedir permissão ou travar.
O resultado sai em `target/release/bundle` no macOS ou em `C:\t\release\bundle` no Windows.

### Neste Mac, sem o GitHub Actions

`scripts/pacotes linux` gera o pacote do Arch x86_64 num contêiner do Docker e roda os testes.
`scripts/pacotes macos` gera os dmg para chip Apple e Intel. Sem nada depois do nome, faz os dois. Ele
compila o último commit e guarda tudo em `release/local-COMMIT`. O do Windows só sai no Windows ou
pelo GitHub Actions, que em repositório privado gasta os minutos da conta.

### Pelo GitHub Actions

O arquivo [`.github/workflows/pacotes.yml`](../.github/workflows/pacotes.yml) gera o pacote do Arch, o
instalador do Windows e os dois dmg, cada um com um `SHA256SUMS`. Ele roda quando alguém pede, em
Actions > Pacotes > Run workflow. Não usa segredos nem
publica nada: os arquivos ficam na página da execução. No macOS ele só monta o dmg, sem rodar os testes.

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
