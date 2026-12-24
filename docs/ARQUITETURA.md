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
- Microfone aberto só durante a gravação.

## Identidade
Nome Prosa. Faixa horizontal colada à borda superior, com a onda desenhada como linha de
escrita e o destino do áudio (local ou nuvem) sempre visível. Papel, tinta e açafrão.

## Faixa de gravação: regras de foco no Hyprland
- Não usar a regra de janela `no_focus`: ela também impede clicar nos botões.
- Layer-shell com teclado `none` e região de entrada limitada aos controles visíveis; o resto
  deixa o clique passar para o app de baixo. Superfície destruída ou desmapeada em repouso.
- Clicar em Encerrar ou Cancelar não pode mudar a janela ativa nem mover o cursor.

- Nomes das superfícies: `prosa-faixa` (gravando ou processando; é ela que liga o Esc),
  `prosa-aviso` (erro ou aviso) e `prosa-cartao`.
- O cartão nasce com teclado `none` e só o aceita depois de um clique nele. Gravar o fecha.

## Teste sem microfone nem tela
`PROSA_TEST_WAV=<arquivo>` toma o lugar do microfone, `PROSA_HOME=<pasta absoluta>` isola
configuração, histórico e socket, e `PROSA_HIDDEN=1` abre sem a janela principal.

## Ordem de inserção no Linux
1. Módulo Fcitx5 próprio, quando instalado: confirma que há campo editável e não é de senha
   (etapa posterior; a interface deve funcionar sem ele).
2. Área de transferência e tecla de colar pelo compositor.
3. Cartão copiável.
