# Roteiro de teste

Marque cada item com **ok** ou **falhou**. Quando falhar, anote o número, o programa em que estava e a
mensagem que apareceu; em Histórico, abra o ditado e copie também o erro.

Os atalhos abaixo são estes, no Omarchy: ditar com `Alt direito` (segurar) ou `Alt+Espaço`, perguntar
com `Ctrl+Shift`, traduzir com `Ctrl+Espaço`. Perguntar e traduzir são um toque para começar e outro para
encerrar.

## Novidades do teste 6 (uns 10 minutos)

| Nº | Faça | Deve acontecer |
|---|---|---|
| N1 | Em **Modelos**, na revisão com Claude Code, deixe o campo do modelo vazio (usa o Sonnet) e dite "a reunião vai ser na terça, não, quer dizer, na quarta" | Fica só quarta, e o tempo é parecido com o de antes |
| N2 | Selecione "O Linux 6.1 saiu em ____" num editor, `Ctrl+Shift`, "pesquisa na internet o ano e completa a frase", `Ctrl+Shift` | Avisa que está pesquisando e troca o trecho pela frase completa, com 2022 |
| N3 | `Ctrl+Shift`, "procura padaria no Google Maps", `Ctrl+Shift` | O Maps abre com a busca |
| N4 | Com **Brilho nas bordas** e dois idiomas em **Traduzir para**, comece a traduzir e passe o mouse na cápsula | A cápsula aparece junto do brilho e deixa trocar o idioma |
| N5 | Em **Ajustes > Limite por ditado**, ponha 1 minuto e comece a ditar. Depois volte ao valor de antes | A cápsula mostra o tempo que falta |
| N6 | Dite um nome que sai errado num editor ou no navegador, corrija-o à mão e espere uns segundos em outra janela | Um aviso diz que o nome entrou no dicionário. Em muitos programas isso ainda não funciona: anote em quais |
| N7 | Em **Histórico**, abra um item, selecione uma palavra e clique em **Adicionar ao dicionário** | A palavra aparece em **Dicionário** |
| N8 | Clique no ícone do Prosa na barra | O menu tem **Ajustes**, **Microfone** com a lista e o seu marcado, e a versão `0.1.0-6` |
| N9 | Em **Ajustes > Sobre**, clique em **Relatar um problema** | Abre o GitHub com versão e sistema preenchidos, sem nenhum texto seu |
| N10 | Ligue **Colar várias linhas no terminal** e dite uma lista de três itens no terminal | A lista é colada sem executar. Se alguma linha rodar sozinha, desligue |

## Parte 1. O essencial (uns 15 minutos)

| Nº | Faça | Deve acontecer |
|---|---|---|
| 1 | No terminal, rode `pacman -Q prosa` | Responde `prosa 0.1.0-6` |
| 2 | Rode `prosa` e feche esse terminal | O terminal fica livre, e o Prosa continua aberto depois de fechá-lo |
| 3 | Veja **Modelos** e **Ajustes** | Modelo, microfone e atalhos continuam como você deixou |
| 4 | Em **Modelos > Transcrição > Onde rodar**, procure a RTX 5070 | Ela aparece na lista; deixe em **Automático** |
| 5 | Num editor, segure `Alt direito`, diga "Vamos marcar a reunião para quinta às três da tarde" e solte | O texto entra no campo, certo e pontuado |
| 6 | Repita com `Alt+Espaço`: um toque, fale, outro toque | Mesmo resultado |
| 7 | Fale: "o preço é vinte, não, trinta reais" | Fica só trinta reais |
| 8 | Fale por 1 minuto, sem parar para respirar muito | Nada falta no meio nem no fim, e nenhuma frase se repete |
| 9 | Fale só "E aí?" e, depois, só "Sim, pode ser." | O texto curto aparece quase na hora, sem esperar a IA |
| 10 | Comece a ditar, fique calado e encerre | Aviso de que não houve fala; nada é colado |
| 11 | Comece a ditar e aperte `Esc` | Nada é colado; em Histórico fica um item descartado, com **Repetir** |
| 12 | `Ctrl+Espaço`, fale em português, `Ctrl+Espaço` | O texto sai em inglês |
| 13 | Sem nada selecionado e fora de um campo: `Ctrl+Shift`, "qual é a capital da Austrália?", `Ctrl+Shift` | Um cartão responde Canberra |
| 14 | Selecione um parágrafo num editor, `Ctrl+Shift`, "deixa mais formal", `Ctrl+Shift` | O trecho é trocado pela nova versão |
| 15 | Copie e cole algo com `Ctrl+Shift+C` e `Ctrl+Shift+V` no terminal | Copia e cola; o Prosa não começa a gravar |

Se esta parte passar, dá para usar no dia a dia.

## Parte 2. Onde o texto entra

| Nº | Faça | Deve acontecer |
|---|---|---|
| 16 | Dite no navegador, no terminal e num app de mensagens | O texto entra em todos |
| 17 | No terminal, dite uma lista de três itens | Se o texto tiver mais de uma linha, sai num cartão, para nenhum comando rodar sozinho |
| 18 | Dite e mude de janela antes de o texto sair | Ele não entra na janela errada; aparece num cartão com botão de copiar |
| 19 | Copie uma palavra, dite algo e depois cole com `Ctrl+V` | Cola a palavra que você tinha copiado |
| 20 | Dite num campo de senha, falando uma frase qualquer | O texto não entra no campo. Em alguns programas o Prosa não consegue saber que é senha: anote qual |
| 21 | Com o terminal em foco, aperte `Ctrl+Espaço` | Fica com o terminal; o Prosa não traduz ali |

## Parte 3. Perguntar e traduzir

| Nº | Faça | Deve acontecer |
|---|---|---|
| 22 | Selecione um texto e pergunte "o que isso quer dizer?" | A resposta sai num cartão, e o texto não muda |
| 23 | Com o cursor num campo: "escreve um e-mail pedindo o orçamento" | O rascunho entra no campo |
| 24 | "Procura no YouTube vídeos de café" | O YouTube abre com a busca "vídeos de café" |
| 25 | Pergunte algo de hoje, como a cotação do dólar | Avisa que está pesquisando na web e responde. Precisa de **Buscar na web** ligado em **Modelos** |
| 26 | Em **Ajustes > Traduzir para**, veja a lista. Com **Cápsula**, comece a traduzir, passe o mouse e troque o idioma | A tradução sai no idioma escolhido |

## Parte 4. Aparência

| Nº | Faça | Deve acontecer |
|---|---|---|
| 27 | Em **Ajustes > Aparência e início > Enquanto grava**, teste **Brilho nas bordas**, **Cápsula** e **Faixa** | O brilho segue a voz e é suave; a cápsula fica embaixo; cada modo tem a sua cor |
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
| 36 | Abra um item: alterne **Revisado** e **Bruto**, use **Repetir** e **Salvar áudio** | Mostra as duas versões, refaz o texto e salva o áudio |
| 37 | Apague um item só | Some esse, e os outros ficam |
| 38 | Em **Início**, veja os números e clique em **Fazer cartão > Salvar PNG** | As contagens fazem sentido e a imagem é salva sem nenhum texto seu |

## Parte 6. Microfone, atalhos e queda de internet

| Nº | Faça | Deve acontecer |
|---|---|---|
| 39 | Dite, tire o receptor do microfone sem fio, tente ditar e ligue de novo | Avisa que falta o microfone e volta a funcionar depois |
| 40 | Toque uma música com **Silenciar outros apps enquanto gravo** ligado e dite | A música some ao gravar e volta no fim |
| 41 | Fale baixinho com **Reforçar fala baixa** ligado | O texto ainda sai |
| 42 | Em **Ajustes > Atalhos**, adicione outro atalho para Perguntar, use-o e depois tire | Vale na hora, sem reiniciar, e para de valer ao tirar. `Ctrl+Shift` continua |
| 43 | Adicione um atalho que o Omarchy já usa | O Prosa avisa qual função usa as mesmas teclas. Tire-o em seguida |
| 44 | Em **Literal**, desligue a internet e dite | O texto sai igual: o Whisper roda no computador |
| 45 | Volte para **Completa**, ainda sem internet, e dite | Aviso claro, e o que você falou não se perde |
| 46 | Reinicie o computador e dite | Funciona. Com **Abrir o Prosa ao entrar no sistema** ligado, o Prosa já está aberto |

## Parte 7. Opcional: outros modelos

Em **Modelos**, depois de guardar a chave ou entrar na conta, use **Testar** e dite uma vez.

| Nº | Teste | Situação antes deste roteiro |
|---|---|---|
| 47 | Revisão com a assinatura do ChatGPT (Codex) | Funcionou num Mac |
| 48 | Revisão com a assinatura do Google (Antigravity) | Nunca testada |
| 49 | Transcrição ou revisão com chave de API: Groq, OpenAI, Gemini, OpenRouter ou outra | Nunca testada com chave de verdade |
| 50 | Revisão com Ollama, sem internet | Funcionou num Mac |

Chave de API é cobrada pelo provedor. Teste só as que você pretende usar.

## Parte 8. Windows e Mac

Nenhum dos dois foi testado por uma pessoa.

| Nº | Faça | Deve acontecer |
|---|---|---|
| 51 | Instale e abra. O sistema vai alertar, porque o programa não é assinado | Depois de liberado, abre nas boas-vindas |
| 52 | No Mac, autorize **Microfone** e **Acessibilidade** | O Prosa mostra as duas como autorizadas |
| 53 | Baixe o modelo recomendado e repita os itens 5 a 14 | Mesmo resultado, com os atalhos do sistema: no Mac, `Fn`, `Fn+Espaço` e `Fn+Shift`; no Windows, `Alt direito`, `Alt direito+Espaço` e `Alt direito+Shift` |
| 54 | Repita os itens 16, 18, 36 e 46 | Mesmo resultado |

## Se algo falhar

No Omarchy, encerre com `prosa quit`, rode `prosa 2>&1 | tee ~/prosa.log`, repita o que falhou e guarde o
arquivo `~/prosa.log`. Assim o terminal fica preso ao Prosa de propósito.
