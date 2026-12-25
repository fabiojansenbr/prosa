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

É preciso o Omarchy 4.5 ou mais novo e o arquivo do pacote. O Prosa ainda não está no AUR nem em
nenhuma loja: peça o arquivo a quem compilou ou
[compile você mesmo](docs/INSTALACAO.md#compilar-a-partir-do-código).

```bash
sudo pacman -U ./prosa-0.1.0-1-x86_64.pkg.tar.zst
omarchy-install-dictation-prosa
prosa
```

O primeiro comando instala, o segundo faz do Prosa o ditado do Omarchy e o terceiro abre a janela de
boas-vindas, que leva você pelas escolhas. O passo a passo, com o que esperar em cada um, está em
**[docs/INSTALACAO.md](docs/INSTALACAO.md)**.

## Atalhos de fábrica

| | Omarchy | Windows | macOS |
|---|---|---|---|
| Ditar | `Alt direito` segurado, ou `Alt+Espaço` | `Alt direito` | `Fn` |
| Perguntar | `Alt+Shift+Espaço` | `Alt direito+Espaço` | `Fn+Espaço` |
| Traduzir | `Ctrl+Alt+Espaço` | `Alt direito+Shift` | `Fn+Shift` |
| Cancelar | `Esc` | `Esc` | `Esc` |

`Esc` só é do Prosa enquanto ele grava ou escreve. Todos podem ser trocados em **Ajustes**.

## Em que pé está

Versão 0.1.0, em desenvolvimento.

| Sistema | O que já foi visto funcionando | O que falta |
|---|---|---|
| Hyprland | Gravar, transcrever, revisar, colar num terminal e num app GTK, perguntar e repetir pelo histórico. Foi num Arch em contêiner, com um arquivo de áudio no lugar do microfone e um servidor na própria máquina no lugar dos provedores | Um Omarchy instalado de verdade, com microfone, teclado e os provedores reais |
| macOS | A faixa e o cartão na tela | O uso completo, do atalho à colagem |
| Windows | Nada registrado aqui | Tudo: instalador, atalhos e colagem |

As imagens dessas verificações estão em [docs/evidencias](docs/evidencias).

## Para quem programa

- [Compilar a partir do código](docs/INSTALACAO.md#compilar-a-partir-do-código)
- [Arquitetura](docs/ARQUITETURA.md), [contratos internos](docs/CONTRATOS.md) e
  [mapa funcional](docs/MAPA-FUNCIONAL.md)

A licença ainda não foi definida.
