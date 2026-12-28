# Roteiro de teste

Anote a versão do Prosa, o sistema, o ambiente gráfico, o microfone e os modelos usados. Use dados fictícios num editor com um documento vazio. Marque cada caso como **passou**, **falhou** ou **não se aplica**. Anote os valores originais dos ajustes e restaure-os ao terminar.

Comece com a [transcrição local](INSTALACAO.md#ditado-local). Para testar revisão, perguntas e tradução, configure também um modelo de texto. Confira a [privacidade](INSTALACAO.md#privacidade) antes de ativar serviços externos. Os testes de histórico e repetição pressupõem que o texto e o áudio sejam guardados.

## Atalhos de fábrica

| | Omarchy | Windows | macOS |
| --- | --- | --- | --- |
| Ditar | Segure Alt direito ou toque Alt+Espaço | Alt direito | Fn |
| Perguntar | Alt+Shift+Espaço | Alt direito+Espaço | Fn+Espaço |
| Traduzir | Ctrl+Alt+Espaço | Alt direito+Shift | Fn+Shift |
| Cancelar | Esc | Esc | Esc |

Toque uma vez para iniciar e outra para encerrar. No Omarchy, segurar e soltar só vale para ditar. Em teclados com AltGr, segure essa tecla sozinha por um instante. Mude as teclas em **Ajustes > Atalhos**. O Omarchy controla os dois atalhos de fábrica de ditado.

Use o atalho do modo indicado em cada teste. No Omarchy, pressione a combinação de Perguntar ou Traduzir uma vez para começar e outra para encerrar.

## Integração com o sistema

| Nº | Faça | Deve acontecer |
|---|---|---|
| N1 | Em **Ajustes > Aparência e início > Idioma do Prosa**, alterne os três idiomas e volte à opção do sistema. Teste com a lista de fábrica em **Traduzir para** e depois com uma lista personalizada | Os menus, a bandeja, o indicador de gravação e as mensagens acompanham o idioma. Os destinos de fábrica também mudam. Os personalizados ficam como estão |
| N2 | Com busca disponível, selecione “O Linux 6.1 saiu em ____” num editor em que o Prosa lê a seleção. Use **Perguntar** e diga “Pesquise na internet em que ano saiu o Linux 6.1 e complete a frase” | O Prosa troca o trecho pela frase com 2022. A busca recebe só o pedido falado |
| N3 | Use **Perguntar** e diga “procura padaria no Google Maps” | O Maps abre com a busca |
| N4 | No Hyprland, com **Brilho nas bordas** e dois idiomas em **Traduzir para**, comece a traduzir e passe o mouse na cápsula | A cápsula aparece junto do brilho e deixa trocar o idioma |
| N5 | Em **Ajustes > Limite por ditado**, ponha 1 minuto e comece a ditar. Depois volte ao valor de antes | A cápsula mostra o tempo que falta |
| N6 | Dite um nome que sai errado num editor ou no navegador. Corrija o nome à mão, espere alguns segundos no mesmo campo e só então mude de janela | Um aviso diz que o nome entrou no dicionário. Anote em quais programas isso não funciona |
| N7 | Em **Histórico**, abra um item, selecione uma palavra e clique em **Adicionar ao dicionário** | A palavra aparece em **Dicionário** |
| N8 | Abra o menu da bandeja | Confira a versão instalada, **Ajustes** e a seleção em **Microfone** |
| N9 | Em **Ajustes > Sobre**, clique em **Relatar um problema** | Abre o GitHub com versão e sistema preenchidos, sem nenhum texto seu |
| N10 | Em **Ajustes > Gravação**, deixe **Colar várias linhas no terminal** desligado | A proteção está ativa para o teste 17 |

## Parte 1. O essencial (uns 15 minutos)

| Nº | Faça | Deve acontecer |
|---|---|---|
| 1 | No Omarchy, rode `pacman -Q prosa` | A versão corresponde ao pacote instalado |
| 2 | Rode `prosa` e feche esse terminal | O terminal fica livre, e o Prosa continua aberto depois de fechá-lo |
| 3 | Veja **Modelos** e **Ajustes** | Modelo, microfone e atalhos continuam como você deixou |
| 4 | Na transcrição local, confira **Onde rodar** | A placa compatível aparece se houver driver. Sem placa compatível, teste o processador |
| 5 | Num editor, segure `Alt direito`, diga "Vamos marcar a reunião para quinta às três da tarde" e solte | O texto entra no campo, certo e pontuado |
| 6 | Repita com `Alt+Espaço`: um toque, fale, outro toque | Mesmo resultado |
| 7 | Com revisão **Completa**, diga “o preço é vinte, não, trinta reais” | Confira se fica só trinta reais |
| 8 | Fale por 1 minuto, sem parar para respirar muito | Nada falta no meio nem no fim, e nenhuma frase se repete |
| 9 | Dite duas frases curtas separadas, “E aí?” e “Sim, pode ser.” | As duas aparecem sem cortes |
| 10 | Comece a ditar, fique calado e encerre | Aviso de que não houve fala; nada é colado |
| 11 | Comece a ditar, fale uma frase e aperte `Esc` | Nada é colado. Em **Histórico** fica um item descartado, com **Repetir**. Se cancelar a gravação sem falar, não fica nenhum item |
| 12 | Use **Traduzir** e fale em português | O texto sai no primeiro idioma de destino configurado |
| 13 | Sem seleção e fora de um campo, use **Perguntar** e diga “qual é a capital da Austrália?” | Um cartão responde Canberra |
| 14 | Selecione um parágrafo num editor e use **Perguntar** para pedir “deixa mais formal” | O trecho é trocado pela nova versão |
| 15 | Copie e cole uma palavra fictícia, sem pressionar Enter, com `Ctrl+Shift+C` e `Ctrl+Shift+V` no terminal | Copia e cola; o Prosa não começa a gravar |

## Parte 2. Onde o texto entra

| Nº | Faça | Deve acontecer |
|---|---|---|
| 16 | Dite uma palavra fictícia no navegador, no editor, no terminal e num app de mensagens, sem enviar | Confira a inserção em cada campo e anote se o texto foi para o cartão |
| 17 | No terminal, sem pressionar Enter, dite uma lista de três frutas. Limpe a linha com Ctrl+C ao terminar | Se o texto tiver mais de uma linha, sai num cartão, para nenhum comando rodar sozinho |
| 18 | Dite e mude de janela antes de o texto sair | Ele não entra na janela errada; aparece num cartão com botão de copiar |
| 19 | Copie uma palavra, dite algo e depois cole com `Ctrl+V` | Cola a palavra que você tinha copiado |
| 20 | Num formulário local de teste sem credenciais, use um campo de senha vazio e uma palavra fictícia. Não envie o formulário | Se o app identificar o campo protegido, o Prosa recusa a colagem. Registre se o app não o identificar |
| 21 | Fora da gravação, pressione `Esc` com um menu do editor aberto | O menu recebe a tecla normalmente |

## Parte 3. Perguntar e traduzir

| Nº | Faça | Deve acontecer |
|---|---|---|
| 22 | Selecione um texto e pergunte "o que isso quer dizer?" | A resposta sai num cartão, e o texto não muda |
| 23 | Com o cursor num campo: "escreve um e-mail pedindo o orçamento" | O rascunho entra no campo |
| 24 | "Procura no YouTube vídeos de café" | O YouTube abre com a busca "vídeos de café" |
| 25 | Em **Modelos**, ligue **Buscar na web quando a pergunta pedir**. Com um provedor que oferece busca, pergunte algo de hoje, como a cotação do dólar | O Prosa responde. O aviso “Pesquisando na web” só aparece se o provedor informar que está pesquisando |
| 26 | Em **Ajustes > Traduzir para**, veja a lista. Com **Cápsula**, comece a traduzir, passe o mouse e troque o idioma | A tradução sai no idioma escolhido |

## Parte 4. Aparência

| Nº | Faça | Deve acontecer |
|---|---|---|
| 27 | Em **Ajustes > Aparência e início > Enquanto grava**, teste **Brilho nas bordas**, **Cápsula** e **Faixa** | O brilho segue a voz e é suave; a cápsula fica embaixo; cada modo tem a sua cor |
| 27a | Em **Lugar da cápsula**, escolha **Livre**. Grave, arraste a cápsula até um canto e grave de novo. Se tiver dois monitores, repita no outro | Ela segue o mouse, reaparece inteira onde foi solta e não tira o foco do app |
| 28 | Grave com o brilho e clique perto das bordas da tela | O clique funciona normalmente |
| 29 | Troque o tema do Omarchy com o Prosa aberto | As cores do Prosa mudam junto |
| 30 | Se usar dois monitores, dite em cada um | O indicador aparece onde você está |

## Parte 5. Dicionário, estilo, histórico e início

| Nº | Faça | Deve acontecer |
|---|---|---|
| 31 | Em **Dicionário**, cadastre um nome que costuma sair errado e dite-o | Sai escrito como você cadastrou |
| 32 | Clique em **Exportar** e depois em **Importar CSV** com o mesmo arquivo | As palavras continuam lá, sem duplicar |
| 33 | Em **Estilo > Revisão**, dite a mesma frase em **Literal**, **Leve** e **Completa** | Literal vem como você falou; as outras limpam cada vez mais |
| 34 | Em **Estilo > Por aplicativo**, crie uma regra para um app e dite nele | A regra vale só ali |
| 35 | Em **Histórico**, busque uma palavra que você ditou hoje | O ditado aparece |
| 36 | Abra um ditado com áudio guardado. Se o texto mudou na revisão, alterne **Revisado** e **Bruto**. Use **Repetir** e **Salvar áudio** | **Revisado** e **Bruto** só aparecem quando os textos diferem. O Prosa refaz o texto e salva o áudio |
| 37 | Apague um item só | Some esse, e os outros ficam |
| 38 | Em **Início**, veja os números e clique em **Fazer cartão > Salvar PNG** | As contagens fazem sentido e a imagem é salva sem nenhum texto seu |

## Parte 6. Microfone, atalhos e queda de internet

| Nº | Faça | Deve acontecer |
|---|---|---|
| 39 | Se o microfone for removível, desconecte-o entre ditados e conecte-o de novo | Confira o aviso ou a mudança de entrada e confirme que volta a gravar com o microfone escolhido |
| 40 | Toque uma música com **Silenciar outros apps enquanto gravo** ligado e dite | A música some ao gravar e volta no fim |
| 41 | Fale baixinho com **Reforçar fala baixa** ligado | O texto ainda sai |
| 42 | Em **Ajustes > Atalhos**, adicione outro atalho para Perguntar, use-o e depois tire | Vale na hora, sem reiniciar, e para de valer ao tirar. O atalho original de **Perguntar** continua funcionando |
| 43 | Adicione um atalho que o Omarchy já usa | O Prosa avisa qual função usa as mesmas teclas. Tire-o em seguida |
| 44 | Com transcrição local e **Literal**, sem regra por aplicativo, desligue a internet e dite | O texto aparece sem depender da rede |
| 45 | Com revisão remota em **Completa**, ainda sem internet, dite uma frase longa. Reconecte a rede | Confira o aviso de falha e a recuperação pelo **Histórico** |
| 46 | Reinicie o computador e dite | Funciona. Com **Abrir o Prosa ao entrar no sistema** ligado, o Prosa já está aberto |

## Parte 7. Opcional: outros modelos

Em **Modelos**, depois de guardar a chave ou entrar na conta, use **Testar** e dite uma vez.

| Nº | Teste | O que conferir |
|---|---|---|
| 47 | Revisão com a assinatura do ChatGPT (Codex) | Confira se o login é reconhecido |
| 48 | Revisão com a assinatura do Google (Antigravity) | Nunca testada |
| 49 | Transcrição ou revisão com chave de API: Groq, OpenAI, Gemini, OpenRouter ou outra | Até agora só foi conferida a recusa de uma chave falsa |
| 50 | Revisão com Ollama, sem internet | Confira se o modelo local responde |

Chave de API é cobrada pelo provedor. Teste só as que você pretende usar. Leia os [avisos sobre assinaturas](INSTALACAO.md#assinaturas) antes de entrar na conta.

## Parte 8. Windows e Mac

No macOS, só a abertura e a resposta a comandos foram confirmadas. Ninguém testou o Prosa manualmente no Windows. Só abra instaladores de origem confiável.

| Nº | Faça | Deve acontecer |
|---|---|---|
| 51 | Instale e abra. O sistema vai alertar, porque o programa não é assinado | Depois de liberado, abre nas boas-vindas |
| 52 | No Mac, autorize **Microfone** e **Acessibilidade** | O Prosa mostra as duas como autorizadas |
| 53 | Baixe o modelo recomendado, configure a revisão e repita os itens 5 a 14 com os atalhos da tabela. No item 6, use dois toques no atalho de ditar | Confira o resultado de cada modo |
| 54 | Repita os itens 16, 18, 36 e 46 | Mesmo resultado |

## Se algo falhar

No Omarchy, encerre com `prosa quit`, rode `prosa 2>&1 | tee ~/prosa.log`, repita o que falhou e guarde o
arquivo `~/prosa.log`. Anote o número do teste, o aplicativo, o resultado e a mensagem de erro. Revise o registro localmente. Não publique chaves, gravações, textos ditados nem dados pessoais.
