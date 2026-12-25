# Arquitetura

- **Rust** em tudo que roda em segundo plano; **Tauri 2** só para desenhar as janelas.
- `prosa-core`: áudio, sessão, provedores, prompts, histórico. Sem interface nem SO.
- `prosa` (app): janela principal, faixa de gravação, bandeja, inserção de texto por SO.
- O mesmo executável é a CLI: `prosa start|stop|toggle|cancel [ditar|perguntar|traduzir]`
  fala com a instância aberta por socket local. Nos pacotes Linux, `/usr/bin/prosa` é um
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
- Num terminal, texto com mais de uma linha vai sempre para o cartão, e trocar a seleção não é
  oferecido: cada linha colada poderia ser executada sem Enter. De todo texto inserido saem os
  caracteres de controle.
- Microfone aberto só durante a gravação.
- Mudo dos outros apps: o que foi silenciado é anotado antes, em `prosa-mudos.json`. Se o `pactl` não
  responder na hora de devolver, há novas tentativas; se nenhuma der certo, a gravação ou a abertura
  seguinte devolve. O que o usuário já tinha silenciado não é tocado.

## Identidade
Nome Prosa. Faixa horizontal no alto ou no pé da tela (`strip_edge`), ao lado da barra do sistema, com a onda desenhada como linha de
escrita e o destino sempre visível: o do áudio enquanto grava e, enquanto escreve, também o do texto.
Papel, tinta e açafrão.

## O que sai do computador
- Ditado literal não vai à IA, nem depois: cada item guarda o nível que valeu, e o aprendizado de
  estilo só usa os revisados, de apps que não são literais hoje.
- "Local" se decide pelo servidor do endereço lido como URL (`stt::is_loopback`, e `address.ts` na
  interface), nunca comparando texto. Endereço com usuário ou senha é recusado ao salvar e ao usar.
- Chave para `http://` fora deste computador pede confirmação na interface.
- Com retenção "nunca", a contagem de uso só é gravada depois da entrega.

## Faixa de gravação: regras de foco no Hyprland
- Não usar a regra de janela `no_focus`: ela também impede clicar nos botões.
- Layer-shell com teclado `none` e região de entrada limitada aos controles visíveis; o resto
  deixa o clique passar para o app de baixo. Superfície destruída ou desmapeada em repouso.
- Clicar em Encerrar ou Cancelar não pode mudar a janela ativa nem mover o cursor.
- A posição usa o espaço que as barras reservam no compositor; nenhuma altura fica escrita no código.
- O WebKit só prepara o desenho com a janela na tela. Por isso a faixa passa a abertura com um pixel
  visível, a página ensaia a cena de gravação e chama `strip_painted`, que a esconde (limite de 20 s).
  Sem o ensaio, a primeira faixa depois do login ficava vazia por vários segundos.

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
