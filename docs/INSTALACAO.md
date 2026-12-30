[English](INSTALL.md) · **Português (Brasil)** · [Español](INSTALACION.md)

# Guia de instalação e uso

**Testes até 26 de dezembro de 2026**

- **Omarchy**. O responsável pelo projeto instalou a versão 0.1.0-6 num PC com RTX 5070 e microfone USB. Funcionaram o ditado, a tradução, as perguntas, a busca na web, a cápsula, o brilho e a bandeja.
- **Linux**. Os [testes de ponta a ponta](evidencias/e2e-linux/README.md) rodam em um contêiner.
- **macOS**. O app abriu e respondeu a comandos. Ainda faltam testes manuais de gravação, atalhos, permissões e colagem. Ninguém testou o Prosa manualmente no **Windows**.
- **Provedores com chave de API** retornaram erros de autenticação com uma chave falsa. Ninguém testou uma chave real nem o Antigravity.

**Índice**

- [Instalar no Omarchy](#instalar-no-omarchy)
- [Windows e macOS](#windows-e-macos)
- [Outros ambientes Linux](#outros-ambientes-linux)
- [Ditado local](#ditado-local)
- [Chaves de API](#chaves-de-api)
- [Assinaturas](#assinaturas)
- [Atalhos e uso diário](#atalhos-e-uso-diário)
- [Cópia de segurança antes de atualizar](#cópia-de-segurança-antes-de-atualizar)
- [Ditado e edição](#ditado-e-edição)
- [Modo Assistente](#modo-assistente)
- [Privacidade](#privacidade)
- [Resolver problemas](#resolver-problemas)
- [Atualizar e desinstalar](#atualizar-e-desinstalar)
- [Compilar a partir do código](#compilar-a-partir-do-código)

## Instalar no Omarchy

Confira com `omarchy version` se a versão é 4.5 ou mais recente. O Prosa ainda não está no AUR. Baixe `prosa-0.4.1-1-x86_64.pkg.tar.zst` somente da [página de versões do Prosa](https://github.com/fabiojansenbr/prosa/releases/latest) ou [compile um](#compilar-a-partir-do-código). Baixe também `SHA256SUMS`. Ele lista os pacotes de todos os sistemas. Na pasta do download, rode `sha256sum --ignore-missing -c SHA256SUMS`. Antes de instalar, confira se aparece `OK` ao lado do pacote que você baixou.

Na pasta do pacote x86_64, rode os comandos abaixo. Só o primeiro usa `sudo`.

```bash
sudo pacman -U ./prosa-0.4.1-1-x86_64.pkg.tar.zst
omarchy-install-dictation-prosa
prosa
```

Em **Transcrição**, escolha **Neste computador** e baixe o modelo recomendado. Desligue a revisão por IA nas boas-vindas e espere o download terminar. Depois, confira **Estilo > Revisão > Literal** e as regras por aplicativo. Clique num editor, segure **Alt direito**, fale e solte.

O segundo comando cria `~/.config/prosa/shortcuts.lua` se o arquivo não existir, seleciona o Prosa e recarrega o Hyprland. Confira se `omarchy default dictation` responde `prosa`. Ao fechar a janela, o Prosa fica na bandeja.

O Prosa segue o idioma do sistema. Escolha português, inglês ou espanhol em **Ajustes > Aparência e início > Idioma do Prosa**.

Mudar o idioma da interface não altera os idiomas que você fala. Os destinos de tradução acompanham a interface enquanto a lista em **Ajustes** for a de fábrica.

## Windows e macOS

Baixe o instalador e `SHA256SUMS` somente da [página de versões do Prosa](https://github.com/fabiojansenbr/prosa/releases/latest). Antes de abrir o instalador, compare a soma calculada abaixo com a do mesmo arquivo na lista. Ignore diferenças entre maiúsculas e minúsculas.

### Windows (x64)

1. Baixe `Prosa_0.4.1_x64-setup.exe`. Na pasta do download, rode `(Get-FileHash .\Prosa_0.4.1_x64-setup.exe -Algorithm SHA256).Hash` no PowerShell. Se a soma conferir, abra o instalador.
2. O instalador não tem assinatura digital. Se o SmartScreen mostrar “O Windows protegeu o computador”, confira a origem do arquivo e clique em **Mais informações > Executar assim mesmo**.
3. Instale o [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) se faltar. Conclua a instalação e permita que os aplicativos da área de trabalho usem o microfone. Teste num editor aberto sem privilégios de administrador.

### macOS 13 ou posterior

1. Baixe `Prosa_0.4.1_aarch64.dmg` para Apple Silicon ou `Prosa_0.4.1_x64.dmg` para Intel. No Terminal, entre na pasta do download e rode `shasum -a 256 Prosa_0.4.1_aarch64.dmg`. No Intel, troque `aarch64` por `x64`.
2. Abra o DMG, arraste o Prosa para **Aplicativos** e tente abri-lo uma vez.
3. O Prosa não tem certificado pago de desenvolvedor nem notarização da Apple. Se o macOS não conseguir verificar o desenvolvedor, confira a origem do arquivo. Em **Ajustes do Sistema > Privacidade e Segurança**, clique em **Abrir Mesmo Assim** e confirme.
4. Autorize **Microfone** para gravar e **Acessibilidade** para usar os atalhos e colar o texto.

Procure o Prosa na barra de menus. Se Fn abrir emojis, mude a ação em Teclado.

[Avisos do SmartScreen](https://learn.microsoft.com/pt-br/windows/apps/package-and-deploy/publish-first-app) · [Guia da Apple para abrir apps de desenvolvedores desconhecidos](https://support.apple.com/pt-br/guide/mac-help/mh40616/mac)

Depois, [baixe um modelo](#ditado-local) e teste os [atalhos](#atalhos-e-uso-diário).

## Outros ambientes Linux

No Arch com Hyprland 0.57+ **sem Omarchy**, instale o pacote e acrescente esta linha a `~/.config/hypr/hyprland.lua`.

```lua
dofile("/usr/share/prosa/omarchy/hyprland.lua")
```

No Sway ou X11, associe teclas aos [comandos](#atalhos-e-uso-diário), inclusive para cancelar. A colagem requer `wtype` no Sway ou `xclip` e `xdotool` no X11. No X11, **Perguntar** ignora a seleção e mostra as respostas num cartão. Os comandos para abrir sites continuam funcionando. No GNOME e no KDE com Wayland, copie o texto do cartão.

## Ditado local

1. Em **Modelos > Transcrição > Neste computador**, baixe um modelo do Whisper. Reserve cerca de 1 GB para o maior e espaço extra para gravações. O Prosa confere o arquivo do Hugging Face. Se parar, inicie o download de novo para retomar.
2. Selecione o modelo baixado. Em **Estilo > Revisão**, escolha **Literal** para ditar sem internet. Regras por aplicativo têm prioridade. Confira cada uma. **Leve** e **Completa** podem enviar texto para revisão.
3. Os pedidos comuns de **Perguntar** e o modo **Traduzir** precisam de um modelo de texto. Para processar o texto aqui também, instale o Ollama e selecione-o em **Modelos > Revisão**. Mantenha o endereço local. Estes comandos instalam e iniciam o serviço no Arch e baixam vários GB.

```bash
sudo pacman -S ollama
sudo systemctl enable --now ollama
ollama pull gemma4:e4b
```

Para começar, baixe só o modelo recomendado. Se o ditado demorar, tente um menor. Os cinco tamanhos são 874, 574, 264, 190 e 82 MB. Por padrão, o Prosa libera a memória após 30 minutos sem uso. O próximo ditado carrega o modelo de novo. Para ver uma prévia enquanto fala, ative **Mostrar o texto enquanto falo** e escolha a faixa em **Ajustes > Aparência e início**.

**Hardware**. O motor local requer AVX2, FMA, F16C e BMI2 em x86_64 ou dotprod e FP16 no Linux aarch64. Apple Silicon usa Metal. Macs Intel usam o processador. No Windows, o Vulkan vem com o driver de vídeo. No Arch, a aceleração pela placa exige `vulkan-icd-loader` e o driver correspondente.

| AMD | Intel | NVIDIA |
| --- | --- | --- |
| `vulkan-radeon` | `vulkan-intel` | `nvidia-utils` |

## Chaves de API

Escolha cada etapa separadamente em **Modelos**. Por exemplo, você pode transcrever localmente e enviar só texto para revisão.

- **Transcrição**
  (Groq, OpenAI, Mistral, Deepgram, ElevenLabs, Gemini, OpenRouter).
- **Revisão**
  (Anthropic, OpenAI, Gemini, Groq, OpenRouter).

Para guardar chaves no Linux, instale e desbloqueie um cofre compatível com Secret Service, como o GNOME Keyring. Crie uma chave no provedor, cole no Prosa, guarde e teste. O teste de transcrição usa uma gravação que vem com o app. O provedor pode cobrar pelas chamadas à API, inclusive nos testes. [O ChatGPT e a API são cobrados separadamente](https://help.openai.com/en/articles/8156019).

**Servidor próprio** aceita um endereço compatível com a API da OpenAI. Use HTTPS em servidores remotos. Com HTTP, áudio, texto e chaves trafegam sem criptografia.

## Assinaturas

**Nenhuma dessas assinaturas cobre a transcrição no Prosa.** Só para texto, o Prosa chama o programa oficial de terminal do fornecedor com o seu login. Confira os termos e limites do plano antes de instalar. Entre com o comando abaixo, selecione o programa em **Modelos > Revisão** e teste.

- **Claude** · [Claude Code](https://code.claude.com/docs/en/setup) · `claude`
  - A Anthropic não autoriza explicitamente este uso. As [regras](https://code.claude.com/docs/en/legal-and-compliance) restringem o uso das credenciais de assinatura por terceiros. Usar o app oficial não garante permissão. Há risco de restrições na conta. Na dúvida, use uma chave de API.
- **ChatGPT** · [Codex](https://learn.chatgpt.com/docs/codex/cli) · `codex login`
  - O Codex aceita o login do ChatGPT. A OpenAI [recomenda chaves de API](https://learn.chatgpt.com/docs/auth) para uso automatizado.
- **Google AI** · [Antigravity](https://antigravity.google) · `agy`
  - Sem testes. Leia os [termos do Google](https://antigravity.google/terms). Os dados podem ser usados para melhorar produtos e lidos por pessoas. Confira as opções de dados e evite material confidencial. O Prosa pode pedir ao Antigravity que evite buscas na web, mas não consegue desativá-las. Apagar o histórico do Prosa não apaga cópias no Antigravity.

## Atalhos e uso diário

| | Omarchy | Windows | macOS |
| --- | --- | --- | --- |
| Ditar | Segure Alt direito ou toque Alt+Espaço | Alt direito | Fn |
| Perguntar | Alt+Shift+Espaço | Alt direito+Espaço | Fn+Espaço |
| Traduzir | Ctrl+Alt+Espaço | Alt direito+Shift | Fn+Shift |
| Cancelar | Esc | Esc | Esc |

Toque uma vez para iniciar e outra para encerrar. No Omarchy, segurar e soltar só vale para ditar. Em teclados com AltGr, segure essa tecla sozinha por um instante. Mude as teclas em **Ajustes > Atalhos**. O Omarchy controla os dois atalhos de fábrica de ditado.

**AltGr mais rápido no Omarchy (opcional)**. Se o teclado usa AltGr (`ISO_Level3_Shift`), acrescente `dofile("/usr/share/prosa/omarchy/altgr.lua")(180)` ao fim de `~/.config/prosa/shortcuts.lua` e rode `hyprctl reload config-only`. Isso substitui o atalho dessa tecla e desativa a animação da cápsula. Pressionar outra tecla durante os 180 ms cancela o início do ditado. Se o ditado disparar ao digitar símbolos, aumente para 250 ms. Para voltar ao padrão, remova a linha e recarregue. A repetição do teclado permanece igual.

- Em **Perguntar**, selecione um trecho e diga “deixa mais formal” para substituí-lo. Pergunte “o que isso quer dizer?” para receber um cartão. A busca na web depende do provedor e da configuração.
- **Traduzir** usa o primeiro idioma de destino em **Ajustes**. Use a faixa ou passe o mouse sobre a cápsula para trocar enquanto grava.
- Para mover a cápsula, escolha **Livre** em **Ajustes > Aparência e início > Lugar da cápsula** e arraste-a enquanto grava. No Wayland sem layer-shell, a cápsula pode ser movida, mas a posição não é salva. No Hyprland também dá para usar o brilho nas bordas da tela.
- Cadastre nomes em **Dicionário**. Use **Histórico** para recuperar texto ou repetir uma gravação se guardou o áudio. O limite de gravação vem em 15 minutos e pode subir para 60.

**Terminal no Linux**. Use um comando por vez e repita para encerrar.

```bash
prosa toggle ditar
prosa toggle perguntar
prosa toggle traduzir en
```

O código precisa estar entre os idiomas de destino em **Ajustes**; sem ele, vale o primeiro. Trocar o idioma do Prosa também troca os idiomas de destino, a não ser que você já os tenha mudado. Use `prosa stop` para encerrar a gravação, `prosa cancel` para descartar, `prosa status --json` para ver o estado e `prosa show` para abrir a janela.

<a id="cópia-de-segurança-antes-de-testar"></a>

## Cópia de segurança antes de atualizar

Antes de instalar a [versão 0.4.0](novidades/0.4.0.md), encerre o Prosa e copie as pastas de preferências e dados indicadas em [Privacidade](#privacidade). Proteja a cópia, que pode incluir áudio, transcrições, atalhos e a biblioteca do Assistente. A migração é automática. Para voltar à 0.3.1, encerre o app, guarde o perfil da 0.4.0 à parte e restaure a cópia anterior à migração.

<a id="correções-por-aplicativo-na-versão-em-desenvolvimento"></a>

## Correções por aplicativo

O Prosa prioriza no dicionário os termos presentes no título da janela, quando o contexto está habilitado, e os corrigidos com frequência no aplicativo. Somente palavras já cadastradas entram nessa lista. Se o sistema não identificar a janela a tempo, a transcrição ao vivo usa o dicionário geral.

Com **Aprender com as minhas correções** e o histórico ativos, o dicionário guarda localmente a grafia anterior, a palavra corrigida, o aplicativo e a contagem. Após a mesma correção em dois ditados no mesmo aplicativo, o Prosa pode usá-la antes da revisão. Grafias conflitantes bloqueiam a troca. O modo literal e os textos curtos que pulam a IA não fazem essa substituição. Se a revisão alterar um dado protegido, como os zeros de um código, o Prosa pode entregar a transcrição original. Confira dados importantes antes de enviar.

Desligar o aprendizado ou escolher **Nunca** para o histórico suspende a criação e o uso dessas associações. Os termos do dicionário continuam disponíveis. As associações pertencem ao dicionário e não expiram com o histórico. Edite ou exclua uma palavra para apagar suas associações. O aviso de palavra nova permite desfazer a inclusão. Em terminais e em aplicativos sem acesso ao campo, use a inclusão manual.

## Desempenho do ditado

Em **Início → Diagnóstico**, confira os tempos dos últimos 100 ditados colados na sessão. A mediana representa o meio da amostra. O p95 é o tempo que pelo menos 95% das medições não ultrapassaram. O total começa ao soltar o atalho e termina quando a colagem retorna. A revisão só aparece quando usada. As correções dependem do aprendizado e da possibilidade de observar a edição. Apagar as medidas preserva o histórico e o dicionário.

Em **Modelos**, o Whisper **Leve** usa Base e o **Equilibrado** usa Small. O **Perfil de transcrição** é uma escolha separada. Rápido dedica menos tempo a trechos incertos, Equilibrado mantém o comportamento anterior e Máxima precisão permite mais tentativas. Repetir continua relendo a gravação inteira.

Use **Calibrar** com o motor livre. O teste compara os modelos instalados ou seu arquivo próprio, a CPU, as placas disponíveis e o número de threads com áudio sintético local. A primeira opção foi a mais rápida nesse ensaio. Confira a precisão antes de aplicar. Cancelar pode aguardar o processamento atual. Liberar memória mais cedo respeita o limite escolhido e nunca age se ele for zero.

Em **Estilo**, **Pular a IA em frases prontas** vale para revisão leve de frases simples já pontuadas. Em **Ajustes**, **Adaptar à minha voz** usa ritmo e pausas e só reforça o volume se o reforço estiver ligado. Selecione cada microfone pelo nome para separar os perfis. A entrada padrão conta como uma só. Redefinir, desativar ou encerrar o Prosa apaga as medidas de voz. As duas opções começam desligadas.

<a id="vocabulário-do-projeto-na-versão-em-desenvolvimento"></a>

## Vocabulário do projeto

1. Em **Dicionário → Vocabulário do projeto**, clique em **Escolher pasta**. O Prosa lê a pasta uma vez neste computador, sem manter vínculo nem salvar o nome ou o caminho no banco.
2. Busque sugestões ou filtre por identificadores e bibliotecas. Marque cada termo ou use **Selecionar termos visíveis**. Confira também os itens selecionados que os filtros ocultaram.
3. Desmarque dados sensíveis que tenham passado pelos filtros. Os termos importados entram no dicionário geral e, conforme seus ajustes, podem ser enviados aos provedores de transcrição e revisão. Clique em **Importar seleção** para adicionar os termos ou em **Cancelar** para sair sem salvar.

Para editar, filtre por **De projetos** e clique na palavra. Para desfazer uma importação, abra a lista de importações de pastas, clique em **Remover** e confirme. O Prosa mantém as palavras anteriores e as que você editou.

<a id="modo-desenvolvedor-na-versão-em-desenvolvimento"></a>

## Modo desenvolvedor

Ative **Estilo → Código → Modo desenvolvedor** e dite um trecho por vez. A opção começa desligada. Com revisão Leve ou Completa, diga “código camel case nome do cliente” para escrever `nomeDoCliente`. O modo Literal e as exceções por aplicativo continuam valendo. O limite de **Entregar sem a IA** preserva ditados curtos como vieram, inclusive os comandos. Para testar todos os exemplos, escolha **nenhum ditado**. Isso também permite a revisão normal por IA de frases curtas comuns.

| Diga | Resultado |
| --- | --- |
| código snake case total da compra | `total_da_compra` |
| código Pascal case pedido de venda | `PedidoDeVenda` |
| código caminho src barra main ponto rs | `src/main.rs` |
| código URL exemplo ponto com | `https://exemplo.com` |
| código símbolo seta | `=>` |
| código biblioteca react | `React` |

Também pode dizer “camelo”, “sublinhado” e “classe” no lugar de “camel case”, “snake case” e “Pascal case”. A formatação converte acentos comuns dos identificadores, conserva zeros e respeita a caixa dos caminhos. Para uma biblioteca própria, cadastre a grafia exata no dicionário. Confira o resultado antes de usar, pois a voz pode ser transcrita com outra grafia.

O Prosa insere texto. Não abre URLs, não consulta pastas e não executa o código. A formatação acontece no aparelho depois da transcrição, inclusive em **Repetir**. Com prefixo e categoria reconhecidos, a revisão por IA é dispensada mesmo quando falta conteúdo. Uma instrução não reconhecida segue o fluxo normal de revisão. A escolha do provedor de transcrição de áudio permanece a mesma.

<a id="ditado-e-edição-em-desenvolvimento"></a>

## Ditado e edição

**Dicionário → Pacotes de vocabulário**. Escolha português, inglês ou espanhol, independentemente da interface. Abra Tecnologia, Medicina, Direito ou Engenharia para conferir os termos antes de clicar em **Instalar**. Os pacotes começam desligados. Os termos ativos podem chegar aos provedores de transcrição e revisão. **Desinstalar** preserva suas palavras e correções. O CSV não inclui os pacotes.

**Estilo → Edição por voz**. Selecione uma frase em um campo editável, acione **Perguntar** e diga “Editar texto, substituir hoje por amanhã”. Mantenha a seleção e a janela até a colagem. Para apagar ou substituir um trecho, indique algo que apareça uma única vez, como em “Editar texto, apagar ontem”. Para abrir um parágrafo, diga “Editar texto, nova linha antes de depois”. Para “Editar texto, criar lista”, separe os itens com ponto e vírgula ou quebras de linha. Veja os exemplos em **Ver comandos de edição**. Para desfazer, selecione **todo o resultado** na mesma posição, no mesmo campo e na mesma janela em até dois minutos e use **Perguntar** com “Editar texto, desfazer”.

**Ditar** escreve as palavras do comando. Se a transcrição errar o prefixo, **Perguntar** pode enviar a seleção à IA como num pedido comum.

**Estilo → Atalhos de texto**. Em **Novo atalho de texto**, cadastre “assinatura” e o texto desejado. Use **Ditar** e diga apenas “inserir meu atalho de texto assinatura”. Escolha revisão **Leve** ou **Completa** no aplicativo de destino e ultrapasse o limite de **Entregar sem a IA**. Mantenha o foco fora de terminais. O atalho insere texto simples, sem abrir links. **Apagar** remove o atalho e mantém os ditados anteriores.

No Linux, Windows e macOS, os recursos de acessibilidade precisam identificar o campo e a posição do cursor ou da seleção para editar ou inserir um atalho. No Mac, autorize Acessibilidade. Esses comandos não funcionam em terminais nem com **Repetir**. O Prosa os processa localmente após a transcrição. O provedor de áudio continua o mesmo. A retenção do histórico vale também para a seleção e o texto inserido.

**Histórico**. Abra um ditado do Whisper local e escolha **Revisado** se houver duas versões. Clique numa palavra sublinhada. Para mudar só a cópia do histórico, desmarque **Aprender esta correção no dicionário**. Depois escolha uma sugestão ou digite de 2 a 40 letras e clique em **Corrigir**. A transcrição bruta e o texto já colado ficam intactos. Use **Desfazer correção** antes que o Prosa salve outras alterações. Itens sem dados de confiança ou com palavras ambíguas podem não ter destaques.

## Modo Assistente

1. Escolha Whisper local em **Modelos** e instale um modelo. Para notas, resumos e sugestões, escolha **Ollama local** ou a IA configurada em **Modelos**. Selecione **Sem IA de texto** para usar só transcrição, marcações e busca local.
2. Abra **Assistente** na janela ou na bandeja. Escolha **Vídeo ou aula** ou **Reunião** e a saída que reproduz o som. Linux usa o monitor do PipeWire/PulseAudio, Windows usa WASAPI em modo compartilhado e macOS 13+ pede permissão para áudio do sistema pelo ScreenCaptureKit. No Mac, você pode [selecionar um aplicativo](#captura-e-fontes).
3. Para consultar um projeto, use **Escolher pasta**, confira a lista e clique em **Usar estes arquivos**. Evite dados sigilosos. A filtragem não identifica todo segredo. Para refletir mudanças nos arquivos, selecione a pasta novamente antes da sessão.
   Ao escolher outro provedor, autorize o envio da transcrição, do resumo e das perguntas para esta sessão. O envio de trechos e caminhos de arquivos da base exige uma segunda autorização. Sem essa autorização, a consulta ao projeto fica neste computador. Durante a escuta, se a IA de texto não estiver habilitada para a base, o Prosa procura uma resposta direta na documentação e nos comentários do código. Abra **Ver fontes** para conferir os trechos. O provedor pode guardar o texto e cobrar por consulta. Pausar não desfaz envios anteriores.
4. Avise os participantes e obtenha autorização. Outros aplicativos e notificações podem entrar na transcrição. Em reuniões, o microfone é opcional e independente do botão de mudo da chamada. Use fones. O modo discreto oculta o texto no indicador, mas a janela principal pode aparecer no compartilhamento.
5. Clique em **Iniciar escuta**. O atalho configurável em **Ajustes** ou `prosa assistant` abre o painel ou alterna pausa e retomada. Pause antes de ditar. Fechar o painel mantém a escuta. Para parar, use **Encerrar** no indicador ou na bandeja.
6. Em **Resumo e conversa**, **Resumo e conversa locais** usa o Gemma 3 4B se instalado ou o primeiro modelo local disponível. Ao **Encerrar**, o Assistente analisa a transcrição em partes e reúne o resultado. Em reuniões, confira decisões, tarefas e pendências. Em aulas, revise os conceitos e cartões. Clique nos horários para verificar a fala original. Sem IA, use a transcrição, as notas manuais e a busca local.

**Melhorar precisão** baixa um modelo do Whisper para o Assistente. A escolha da placa é automática e independente do ditado e do Ollama. Depois da primeira fala, confira o dispositivo usado na linha **Transcrição**. Em **Opções avançadas**, você pode indicar o idioma original e os nomes que espera ouvir. Para traduzir, abra **Tradução e sugestões**.

Se quiser refazer a transcrição, abra **Salvar neste computador** e marque a opção de guardar o áudio antes de iniciar. Em **Transcrição**, escolha **Refazer transcrição com o áudio salvo**. A cópia mantém as notas e o prazo original. O áudio, o resumo e a conversa ficam na sessão anterior. Sem áudio, use **Corrigir texto**. Gere a análise de novo para incluir as correções.

A próxima escuta começa com as opções da última: tipo, saída, idiomas, modelos, microfone, vozes, modo discreto, sugestões, prazo e áudio. Confira o microfone antes de iniciar. O título, os termos esperados e as autorizações de envio valem só para uma sessão. Se a saída foi desconectada, vale **Automático**. No Mac, **Ouvir apenas um aplicativo** também continua marcado. Se o app foi fechado, escolha-o de novo.

### Captura e fontes

- No macOS 13+, marque **Ouvir apenas um aplicativo** e escolha o app aberto antes de iniciar. A escuta inclui todas as abas e janelas desse app. Se ele fechar ou reiniciar, selecione-o de novo. O Prosa interrompe a escuta sem mudar para o sistema inteiro. Linux e Windows capturam toda a saída escolhida.
- Em **Reunião**, **Incluir meu microfone** ativa a redução local de eco com o som da saída como referência. Ainda pode haver eco ou perda de falas simultâneas. A gravação opcional preserva o áudio original.
- Após confirmar a pasta, digite uma pergunta e use **Buscar na base** ou **Sugerir resposta**. A busca local combina termos exatos e alguns equivalentes em português, inglês e espanhol, como “prazo” e “deadline”. No cartão, abra **Ver fontes**. Em **Conversa**, confira cada afirmação pelo arquivo e linhas ou pela sessão e horário. Se faltarem fontes ou houver divergências, confira os originais. Mesmo uma citação literal pode ser mal interpretada.

### Biblioteca e revisão

**Nova escuta** guarda o texto localmente até você excluir. Também é possível escolher 7, 30 ou 90 dias ou **Sessão temporária**. Os prazos contam desde o início e são aplicados ao acessar a biblioteca ou iniciar outra sessão salva. O banco do Assistente é separado do ditado e não é criptografado. O áudio é opcional e começa desmarcado. **Ouvir trecho** depende dessa escolha. O agrupamento experimental pode confundir vozes e falas sobrepostas. Corrija os rótulos na transcrição. As características acústicas usadas pelo agrupamento ficam em memória.

Em **Biblioteca**, busque título, projeto, notas ou falas. **Abrir** recupera o que foi salvo, inclusive após interrupções, sem retomar a escuta. **Abrir com IA** permite escolher modelos novamente e autorizar uma pasta. Na aba **Conversa**, as fontes apontam para horários ou arquivos e linhas. Marque até quatro outras sessões do mesmo projeto por pergunta. A busca seleciona trechos relevantes e pode omitir contexto. A resposta e as referências ficam na conversa atual mesmo que a outra sessão seja excluída. Confira antes de confiar. O Prosa não envia respostas aos participantes.

Para deixar a tradução para depois, escolha **Resumo e conversa locais** e mantenha **Traduzir legendas para** desligado. Na revisão, abra **Transcrição**, escolha o idioma e use **Traduzir transcrição**. Isso usa a IA de tradução selecionada e pode substituir traduções anteriores. É possível parar e retomar. O original permanece visível.

Exporte em Markdown, TXT, PDF (páginas de imagem) ou SRT (legendas com horários aproximados). Exportações e cópias de outros perfis têm retenção independente.

### Revisão

- Antes da escuta, marque **Vozes e privacidade → Agrupar vozes do sistema (experimental)**. Em **Transcrição → Corrigir voz**, troque ou remova o rótulo de uma fala. **Nome para esta voz** vale para todo o grupo na sessão. Salve o campo vazio para retirar o nome. Os grupos não identificam pessoas.
- Salve sessões com o mesmo **Projeto**. Em **Conversa → Comparar com outras sessões**, marque até quatro e use **Comparar decisões neste dispositivo** para conferir possíveis divergências. **Guardar seleção** memoriza só referências por 7, 30 ou 90 dias, respeitando o vencimento de cada sessão. Use **Marcar sessões da memória** para reutilizá-las. Ao perguntar, a IA escolhida pode receber trechos dessas sessões. **Excluir memória do projeto** preserva sessões e conversas.
- Em reuniões com **Notas e resumos**, abra **Resumo → Próximos passos → Revisar tarefa**. Confira as falas pelos horários, ajuste o título e marque responsável e prazo apenas se confirmados. Após corrigir a transcrição, use **Refazer análise**. Use **Ver prévia da tarefa** e depois **Confirmar e salvar .ics**. Cada arquivo contém uma tarefa para importação manual, sem convites nem envio automático.

Veja [como revisar as fontes e os dados salvos](MODO-ASSISTENTE.md).

### Saída automática, legendas e tradução

No Omarchy, escolha **Automático**. Enquanto o painel está aberto, o Prosa verifica as saídas a cada três segundos. Se houver apenas uma em uso, como **Soundcore P30i (Bluetooth)**, ela tem prioridade. Com várias em uso, a saída padrão ganha se estiver entre elas. Sem reprodução ou sem `pactl`, vale a padrão. Se houver dúvida, escolha a saída manualmente. A fonte fica fixa durante a sessão. Para mudar, encerre e feche a sessão antes de iniciar outra.

A barra mostra a última fala e a prévia da próxima. Clique em **CC** para ocultar ou mostrar o texto e em **Sugestão** para conferir uma resposta. Ative **Modo discreto** antes de compartilhar a tela. A janela principal continua exibindo o conteúdo.

Para traduzir, escolha uma IA de texto e selecione **Traduzir legendas para** antes ou durante a sessão. O Whisper detecta o idioma falado e a IA traduz cada fala confirmada. No indicador, a frase atual fica em um espaço fixo e troca uma vez por fala, e a linha de baixo mostra o que está sendo dito. A latência e o custo dependem do modelo. Ao exportar, **Incluir transcrição** inclui também as traduções concluídas.

### IA por tarefa

Antes de iniciar, escolha separadamente **Tradução**, **Notas e resumos** e **Sugestões e conversa**. Cada opção pode ficar desligada. **Só tradução local** escolhe o Gemma 3 4B quando instalado, ou o primeiro modelo local disponível, e desliga as outras duas tarefas. Selecione o idioma e use **Testar** na linha de tradução para traduzir uma frase fictícia e carregar o modelo antes de uma reunião.

Para usar Claude, escolha **Claude Code** com o login da assinatura ou **Anthropic** com a chave de API em **Modelos → Revisão**. No Assistente, **Ollama + Sonnet** traduz localmente e usa Sonnet para notas, resumos e sugestões. **Haiku + Sonnet** usa Haiku para as legendas. Confira as escolhas antes de autorizar. Mesmo com tradução local, os resumos remotos enviam a transcrição e as sugestões remotas enviam a pergunta e falas recentes. Compartilhar trechos do projeto exige autorização separada. Uma falha não desvia o texto para outro provedor.

No Omarchy, **Instalar ou iniciar Ollama** abre o terminal. Se o programa estiver ausente, o atalho pede confirmação para usar o pacman e escolhe o pacote CUDA se detectar NVIDIA com o driver em funcionamento. Confirme separadamente a inicialização do serviço e o download de vários GB do Gemma 3 4B. Se já houver serviço, use **Baixar Gemma 3 4B**. Depois clique em **Atualizar modelos**.

### Teste separado no Omarchy x86_64

Se recebeu o atualizador experimental, execute os comandos na pasta do download, sem `sudo`. O primeiro confere o arquivo usando a soma que acompanha a entrega.

```bash
sha256sum -c atualizar-prosa-omarchy.sh.sha256 &&
bash atualizar-prosa-omarchy.sh
```

O menu ganha **Prosa Assistente (teste)**. Você pode reabrir a versão de teste com `~/.local/bin/prosa-assistente`. Ela tem perfil próprio, começa sem IA de texto e inclui o Whisper leve. Os atalhos do Hyprland continuam com o Prosa habitual. As chaves de API digitadas na versão de teste duram até fechar o processo. As assinaturas via CLI usam o login existente da sua conta.

Para voltar, salve e feche a sessão ou exporte a sessão temporária. Rode `~/.local/bin/prosa-assistente voltar`. Isso fecha o teste e abre o Prosa instalado com as configurações e o histórico originais. O atualizador não troca o pacote do sistema. Quando houver duas versões de teste, `~/.local/bin/prosa-assistente anterior` alterna entre elas e recupera o perfil de cada uma.

## Privacidade

O Prosa não tem conta, servidor intermediário nem coleta de uso. Serviços remotos seguem suas próprias regras de retenção.

- **Transcrição**. O Whisper local mantém o áudio no computador. Um provedor remoto recebe o áudio e pode receber os idiomas escolhidos e até 100 palavras do dicionário, inclusive as aprendidas.
- **Revisão**. Um modelo remoto pode receber transcrição, dicionário, perfil de estilo, nome do app e título da janela. Desative o envio do contexto em **Ajustes > Privacidade**. O aprendizado de estilo vem ligado e pode enviar até 20 transcrições recentes elegíveis por vez ao modelo. Desligue em **Estilo**.
- **Perguntar** também pode enviar o trecho selecionado ao modelo. Na busca separada com seleção, o Prosa envia o pedido falado sem o trecho. Buscadores e sites abertos recebem os termos da pesquisa. Veja a [limitação do Antigravity](#assinaturas).
- **Aprender palavras**. Por até dois minutos depois de um ditado, o Prosa pode ler o campo em que escreveu, inclusive uma seleção feita ali, para notar nomes que você corrigiu. Isso fica no computador, mas as palavras aprendidas entram no dicionário. Desligue em **Dicionário**.

O **Histórico** guarda texto e áudio por tempo indeterminado por padrão. O Prosa não os criptografa. Encurtar o prazo apaga na hora os itens vencidos. Desative o áudio ou escolha nunca guardar o histórico se puder dispensar a repetição. As chaves ficam no cofre do sistema.

| | Preferências | Dados e modelos |
| --- | --- | --- |
| Linux | `~/.config/prosa` | `~/.local/share/prosa` |
| macOS | `~/Library/Application Support/prosa` | `~/Library/Application Support/prosa` |
| Windows | `%APPDATA%\prosa` | `%LOCALAPPDATA%\prosa` |

**Nunca dite num campo de senha.** Alguns apps e terminais não identificam esses campos. O texto passa pela área de transferência e pode ficar no histórico dela.

## Resolver problemas

- **Atalho sem efeito**. No Omarchy, abra o Prosa e teste `prosa toggle ditar` duas vezes. Se gravar, confira `omarchy default dictation` e repita a [configuração](#instalar-no-omarchy). Se houver conflito, troque o atalho em **Ajustes**.
- **Sem áudio**. Confira as permissões do microfone e teste a entrada em **Ajustes**. Espere o microfone abrir antes de falar, principalmente com Bluetooth.
- **Transcrição lenta ou com falha**. Confira o espaço livre, tente um modelo menor e use só o processador se a placa falhar. Veja os [drivers](#ditado-local). Se a chave for recusada, desbloqueie o cofre do sistema, confira a chave e os limites do provedor.
- **Texto ausente**. Fique na mesma janela. O Prosa pode enviar o atalho de colar sem que o programa o aceite. Confira o **Histórico**. Mudar de janela ou ditar várias linhas num terminal pode levar o texto ao cartão. Mantenha a colagem de várias linhas no terminal desligada para evitar executar comandos. O Prosa não reconhece terminais dentro de editores, como o do VS Code: ali, evite ditar várias linhas.

No Linux, rode `prosa quit`, depois `prosa 2>&1 | tee ~/prosa.log` e reproduza o problema. Revise o registro localmente. Nunca publique segredos, gravações ou textos ditados.

## Atualizar e desinstalar

Antes de atualizar, [faça uma cópia do perfil](#cópia-de-segurança-antes-de-atualizar). A versão 0.4.0 migra os bancos locais. Para instalar pelo aplicativo, abra **Ajustes → Atualizações → Procurar agora** e clique em **Atualizar**.

Por padrão, o Prosa **avisa** quando sai uma versão nova. Enquanto está aberto, ele consulta o GitHub uma vez por dia, sem enviar nada sobre você. Mude em **Ajustes > Atualizações**, inclusive para **Não procurar**.

O Prosa verifica a assinatura do projeto antes de instalar a atualização. Use o pacote do pacman no Arch ou Omarchy, o instalador NSIS no Windows ou o Prosa em Aplicativos no Mac. Se aparecer **Baixar**, siga as instruções de instalação manual abaixo.

- **Arch e Omarchy**: clique em **Atualizar**. O Prosa baixa o pacote, confere a assinatura do projeto e usa o polkit para pedir a senha do sistema. Depois da instalação, o Prosa reabre. Se a janela de senha não aparecer, rode no terminal o comando que o Prosa mostra e abra o app de novo.
- **Windows**: clique em **Atualizar** ou escolha **Instalar sozinho**.
- **macOS**: clique em **Atualizar**. Depois, o macOS pode pedir de novo as permissões de Microfone e Acessibilidade.

Para atualizar à mão, feche o Prosa e baixe a [versão mais recente](https://github.com/fabiojansenbr/prosa/releases/latest). No Windows, execute o instalador. No macOS, substitua o Prosa em Aplicativos. No Arch ou Omarchy, rode os comandos abaixo na pasta do download com o novo nome do arquivo. Preferências e histórico ficam guardados.

```bash
prosa quit
sudo pacman -U ./prosa-0.4.1-1-x86_64.pkg.tar.zst
prosa
```

Antes de remover o Prosa, escolha outro ditado no Omarchy, desligue o início automático em **Ajustes** e apague as chaves que não quiser manter em **Modelos**. Os comandos abaixo preservam seus [arquivos locais](#privacidade).

```bash
prosa quit
sudo pacman -R prosa
```

## Compilar a partir do código

**Omarchy / Arch**. Instale `base-devel`. Na raiz do projeto, rode como usuário comum. Isso compila sua cópia de trabalho, roda os testes Rust e instala o pacote. Use `makepkg -s` para só gerar o pacote.

```bash
cd packaging/aur
makepkg -si
```

**Windows / macOS**. Instale [Rust](https://rustup.rs), Node.js 24 e CMake. No macOS rode `xcode-select --install`. No Windows instale as ferramentas de compilação C++ do Visual Studio e o [Vulkan SDK 1.4 para x64](https://vulkan.lunarg.com/sdk/home). Abra um novo PowerShell e defina `$env:CARGO_TARGET_DIR = 'C:\t'` para encurtar os caminhos.

Na raiz, rode as duas primeiras linhas e a do seu sistema.

```bash
npm --prefix ui ci
cd crates/prosa
npx @tauri-apps/cli@2.13.1 build --ci --bundles nsis -- --locked           # Windows
CI=true npx @tauri-apps/cli@2.13.1 build --ci --bundles dmg -- --locked    # macOS
```

O instalador fica em `C:\t\release\bundle` no Windows ou `target/release/bundle` no macOS. Veja [desenvolvimento e testes](../CONTRIBUTING.md).
