# Arquitetura

Internal project notes in Portuguese.

No Rust, o crate `prosa-i18n` usa `t!("texto em português")` com os catálogos `textos/en.json` e `textos/es.json`.
Na interface, `ui/src/lib/texto.ts` fornece `t('...')` e consulta os catálogos em `ui/src/textos/`.

- **Rust** em tudo que roda em segundo plano; **Tauri 2** só para desenhar as janelas.
- `prosa-core`: áudio, sessão, provedores, prompts, histórico. Sem interface nem SO.
- `prosa-local`: Whisper dentro do processo. Abre o modelo, acompanha a fala e transcreve o WAV.
- `prosa` (app): janela principal, faixa de gravação, bandeja, inserção de texto por SO.
- O mesmo executável é a CLI. `prosa start|stop|toggle [ditar|perguntar|traduzir]` e `prosa cancel`
  falam com a instância aberta por socket local. Nos pacotes Linux, `/usr/bin/prosa` é um
  binário só da CLI, que responde sem carregar o GTK e passa a vez a `/usr/lib/prosa/prosa`.

## Omarchy / Hyprland
- Backend de ditado oficial do Omarchy: `omarchy-dictation-prosa` aceita `start`, `stop` e
  `toggle`; `~/.config/prosa/shortcuts.lua` traz perguntar, traduzir e cancelar.
- Configuração do Hyprland 0.57 é Lua. Nada de `bindr` nem `hyprctl keyword`.
- Faixa de gravação em layer-shell com teclado `none`: aparece sobre tudo, em todas as áreas
  de trabalho, e nunca tira o foco do campo.
- Inserção: guarda a área de transferência, `wl-copy --sensitive` por stdin, tecla de colar
  enviada pelo compositor (Ctrl+Shift+V em terminais), restaura. `wtype` só como reserva.
- O endereço da janela de origem é guardado no início e conferido antes de colar. Se mudou ou
  sumiu, o texto vai para um cartão copiável, nunca se perde.
- Num terminal, texto com mais de uma linha vai para o cartão, salvo com `terminal_lines` ligado, e trocar a seleção não é
  oferecido: cada linha colada poderia ser executada sem Enter. O Prosa preserva tabulações e quebras de linha
  e remove os demais caracteres de controle.
- O microfone só fica aberto durante a gravação ou o teste de microfone.
- Mudo dos outros apps: o que foi silenciado é anotado antes, em `prosa-mudos.json`. Se o `pactl` não
  responder na hora de devolver, há novas tentativas; se nenhuma der certo, a gravação ou a abertura
  seguinte devolve. O que o usuário já tinha silenciado não é tocado. Na abertura isso segue em outra
  thread, e uma gravação que silencie algo nesse meio-tempo assume a anotação e a devolução.

## Identidade
Nome Prosa. O que aparece enquanto grava é escolhido em `indicator`: `glow`, `pill` ou `bar`.
- `glow` (`glow.rs`, padrão no Linux): quatro superfícies layer-shell desenhadas com cairo, sem WebKit nem
  placa de vídeo, que não recebem cliques. A de cima se chama `prosa-faixa`, que é o que liga o Esc no
  Hyprland; as outras, `prosa-brilho`. A cápsula acompanha o brilho no último minuto e ao traduzir
  com mais de um idioma de destino. Sem layer-shell, vale a cápsula.
- `pill` (padrão nos outros): a mesma janela da faixa, transparente, no lado de `pill_edge`. A cápsula inteira
  recebe o mouse, e só com ele por cima mostra os botões. Avisos e erros do `glow` também saem nela.
  Com `pill_free`, ela é arrastada e reaparece onde foi solta (`pill_spot`). A janela é bem mais larga que a
  cápsula, então as duas seguem a mesma proporção: a 30% da tela, a janela fica a 30% do espaço que lhe sobra e
  a página desenha a cápsula a 30% da janela (evento `spot`). Assim ela alcança todas as bordas sem que a janela
  saia da tela. No Wayland sem layer-shell o app não sabe onde a janela está: arrasta, mas não guarda.
- `bar`: a faixa larga, descrita a seguir. É a única com o texto parcial e o destino.

As cores de cada modo estão em `glow::colors` e em `modeColors`, de `paleta.ts`; mude as duas juntas.

Faixa horizontal no alto ou no pé da tela (`strip_edge`), ao lado da barra do sistema, com a onda desenhada como linha de
escrita e o destino sempre visível: o do áudio enquanto grava e, enquanto escreve, também o do texto.
Papel, tinta e açafrão.

## O que sai do computador
- Ditado literal não vai à IA, nem depois: cada item guarda o nível que valeu, e o aprendizado de
  estilo só usa os revisados, de apps que não são literais hoje.
- "Local" se decide pelo servidor do endereço lido como URL (`stt::is_loopback`, e `address.ts` na
  interface), nunca comparando texto. Endereço com usuário ou senha é recusado ao salvar e ao usar.
- Chave para `http://` fora deste computador pede confirmação na interface.
- Com retenção "nunca", a contagem de uso só é gravada depois da entrega.

## Transcrição neste computador

O microfone abre sem esperar pelo modelo. A captura guarda o áudio em mono a 16 kHz e troca
amostras inválidas por silêncio. Quando o motor fica pronto, recebe o que já foi gravado,
mesmo se a pessoa já soltou a tecla. A captura entrega o restante em blocos. O texto parcial
só aparece na faixa da gravação que o produziu.

O ditado conserva o modelo e os provedores de áudio e texto escolhidos no início. A reserva
do modelo impede que ele seja apagado durante o uso. A troca em segundo plano espera o fim
do pedido. Se a leitura ao vivo falhar, o Prosa tenta o WAV inteiro com o mesmo provedor.
Cancelar ou detectar silêncio encerra a tentativa. Repetir no histórico usa as preferências
atuais e o WAV guardado, ou o texto já transcrito quando não há áudio.

A abertura e o aquecimento rodam fora da interface. O estado tem uma trava separada.
O app confere a cada segundo se o motor mudou de aparelho ou soltou a memória por
inatividade. O próximo uso abre e aquece o modelo de novo.

Só a instância que ganhou a trava do app cuida do arquivo `prosa-placa`, na pasta de dados.
Ele cobre a consulta ao driver, a abertura na placa e as transcrições nela. A última operação
o apaga. Ao sair, inclusive por sinal de fim de sessão, o Prosa limpa a marca desta execução
e espera a abertura em curso. Se encontrar uma marca ao iniciar, usa o processador sem
consultar o driver até a pessoa pedir outra tentativa. Um encerramento forçado durante o
uso da placa também pode deixar a marca.

Os modelos ficam em `modelos`, na pasta de dados. Há um download por vez. Antes dele o app
confere o espaço livre, descontando o que já chegou em `.part`. O arquivo só recebe o nome
final depois da conferência do SHA-256.

## Quem segura a gravação
- Só soltar o atalho que segura a gravação a encerra. Um segundo atalho nos primeiros 500 ms troca o modo e
  passa a segurar; depois disso não faz nada, menos o de ditar, que encerra os outros modos.
- Quem decide é só `Session`. O `Matcher` avisa o apertar e o soltar de cada combinação, mesmo com duas
  valendo ao mesmo tempo ("Fn" e "Fn+Espaço"), e nunca descarta a primeira.
- No Hyprland, `prosa stop ditar` é o soltar daquele atalho e `prosa stop` encerra o que houver. Um `toggle`
  que troca o modo no começo deixa a gravação nas mãos livres: ninguém segura um comando.

## Faixa de gravação: regras de foco no Hyprland
- Não usar a regra de janela `no_focus`: ela também impede clicar nos botões.
- Layer-shell com teclado `none` e região de entrada limitada aos controles visíveis; o resto
  deixa o clique passar para o app de baixo. Superfície destruída ou desmapeada em repouso.
- Clicar em Encerrar ou Cancelar não pode mudar a janela ativa nem mover o cursor.
- A posição usa o espaço que as barras reservam no compositor; nenhuma altura fica escrita no código.
- O WebKit só prepara o desenho com a janela na tela. Por isso a faixa nasce com um pixel visível, a
  página ensaia a cena de gravação e chama `strip_painted`, que a esconde (limite de 20 s).
- Uma faixa pedida antes disso espera e aparece já desenhada; o microfone abre na hora e não espera. Até
  lá o Esc ainda não cancela no Hyprland, que o liga pela faixa; `prosa cancel` sim. Fora do layer-shell
  não há como preparar sem mostrar: a faixa espera só a página avisar, com `strip_ready`, que já recebe
  eventos, não ensaia, e a primeira ainda pode aparecer vazia por um instante.
- O fundo das janelas e o primeiro quadro das páginas já saem no tema ativo: o Rust o entrega em `tema.js`,
  que roda antes da página. O fundo muda junto com o tema.

- Nomes das superfícies: `prosa-faixa` (gravando ou processando; é ela que liga o Esc),
  `prosa-aviso` (erro ou aviso) e `prosa-cartao`.
- O cartão nasce com teclado `none` e só o aceita depois de um clique nele. Gravar o fecha.

## Teste sem microfone nem tela
`PROSA_TEST_WAV=<arquivo>` toma o lugar do microfone, `PROSA_HOME=<pasta absoluta>` isola
configuração, histórico e socket, e `PROSA_HIDDEN=1` abre sem a janela principal.

## Inserção no Linux
1. Pergunta o tipo do campo em foco, no início e de novo antes da tecla (`linux/field.rs`). Senha,
   botão e campo só de leitura recusam a colagem; sem resposta, cola.
2. Área de transferência e tecla de colar pelo compositor. Se o conteúdo anterior não puder ser
   guardado, não cola.
3. Cartão copiável.

Quem informa o campo de senha, medido em 25/12/2026:

| App | Padrão do Omarchy (Fcitx5 aberto) | Com a acessibilidade da sessão ligada |
|---|---|---|
| GTK 3 e 4 | sim | sim |
| Chromium, Electron | sim | sim |
| Firefox, Qt | não | sim |
| Terminais (sudo, ssh) | não | não |

No GTK 4, um campo comum com o texto oculto só é notado depois da primeira letra.

**Módulo próprio do Fcitx5: adiado.** O Fcitx5 sem módulo já informa o campo de senha, que era o
principal motivo. O ganho restante seria inserir sem passar pela área de transferência, ao custo de
um componente em C++ carregado dentro do método de entrada do usuário.
