# 5.1 e 5.5 · Confirmação da cópia no Wayland

[Checklist](../PRD-evolucao-do-prosa.md) · [Referência de latência](025-colagem.md#preciso-na-rtx-até-o-editor) · [Como reproduzir](../../scripts/e2e-linux/README.md#cópia-concorrente-no-wayland)

## O que a revisão r4 altera

Após o `wl-copy`, o Prosa esperava 60 ms antes de tentar colar. Se
outro processo assumisse a área de transferência, o aplicativo de
destino poderia receber outro texto. No [caminho de Linux](../../crates/prosa-platform/src/linux.rs),
Sway e Hyprland agora leem o conteúdo oferecido pelo compositor. A leitura
é limitada ao tamanho em bytes do ditado mais um byte, para detectar
também uma cópia maior com o mesmo prefixo. Exigimos sucesso do comando e
igualdade exata. O teto de 600 ms vale para a tentativa de confirmação.
Quando os bytes chegam antes, a verificação termina imediatamente.

Se a leitura falhar ou o conteúdo mudar, o Prosa não envia a tecla.
O Hyprland repete a confirmação ao aguardar modificadores e ao recorrer
ao `wtype`. Continuam valendo os controles de cancelamento, janela,
campo, senha e seleção. A restauração exige uma leitura bem-sucedida
que ainda corresponda ao ditado. No X11 os 60 ms foram mantidos.

Não há operação atômica entre conferir a cópia e o destino consumi-la.
Uma troca após a última confirmação continua possível. Uma cópia nova com
bytes idênticos é indistinguível pelo conteúdo.

## Testes da camada de plataforma em 29/12/2026

- No Sway virtual em Arch x86_64 emulado, 60 escritas com acentos, emoji
  e quebra de linha, seguidas de duas leituras cada, deram 120 respostas
  idênticas. Esse teste verificou os utilitários Wayland.
- Compilamos em Arch ARM duas cópias da biblioteca de plataforma com os
  mesmos testes e o motor local em CPU. Um comando de teste no processo
  filho substituiu o ditado por texto de outro aplicativo com o mesmo
  prefixo. O teste falhou na implementação anterior na asserção de
  recusa. Na nova, a cópia concorrente ficou intacta e o terminal recebeu
  somente a colagem de controle posterior.
- Passaram 13 testes gráficos e de áudio em Sway e PipeWire isolados,
  incluindo cinco colagens consecutivas, preservação de imagens, formatos
  múltiplos, senha, troca de foco, cancelamento e restauração.
- O [controle de modificadores](../../scripts/e2e-linux/confirmar_colagem.py)
  passou nos cinco casos. Houve entrega com nova confirmação após soltar
  o modificador. Houve recusa na troca antes da nova tentativa, na troca
  antes do caminho alternativo via `wtype`, na leitura com bytes idênticos
  e código de erro e na leitura bloqueada. O `hyprctl` foi simulado,
  os utilitários de cópia e o terminal eram reais. O teste do Lua com
  teclado físico no Hyprland continua pendente.
- Clippy passou para a plataforma no Mac e no laboratório ARM. No Mac,
  passaram 55 testes de tradução e plataforma. Um teste ficou ignorado.

## Pacotes de desenvolvimento

Recompilamos os dois pacotes de Linux em contêineres locais. O código dos
aplicativos para macOS permanece igual ao da r3. Comparamos o arquivo
`linux.rs` final com ambas as árvores de compilação e os pacotes de
validação com os arquivos gerados pelo `makepkg`.

| Arch no M2 | Suíte padrão | Ignorados | Excluídos | Teste do aplicativo instalado |
| --- | ---: | ---: | ---: | --- |
| ARM | 523 aprovados | 56 | 0 | 12/12 com PipeWire |
| x86_64 emulado | 522 aprovados | 56 | 1 | 19/19 com PipeWire e 12/12 com PulseAudio |

No x86_64, excluímos `linux::tests::missing_programs_are_named` pelo
[problema de emulação](024-arch-local.md). No ARM, o pacote de teste usa
otimização 1 e LTO desligado. A suíte padrão não executa automaticamente
os testes gráficos. Nas três configurações passaram os 11 casos essenciais
e a retomada depois de uma interrupção induzida na captura. O PipeWire em
x86_64 também passou em sete casos de edição, desfazer, troca de seleção,
campo e janela, atalho em terminal e expansão de texto. Os testes conferem
que o editor recebeu o texto esperado do aplicativo, que pode conter erros
de reconhecimento.

Repetimos com o executável de testes da compilação ARM final os 11 testes
de sessão que não exigem Zenity e os cinco controles de modificadores.
Todos passaram. Os dois casos com Zenity passaram no laboratório ARM
separado. A verificação de pacotes no Arch x86_64 emulado também confirmou
instalação, atualização, recusas e reversão. As versões de desenvolvimento
mantêm a numeração da 0.3.1. O ciclo não substitui a validação de uma
publicação assinada com novo número de versão.

[Resultados por pacote e hashes dos registros](025-pacotes-r4.json)

## Omarchy com RTX

Em 29/12/2026, o Preciso atingiu o limite de 300 ms no p95 da R4
neste ambiente. O p95 caiu 18,1% em relação à R2. A quantidade de
frases sem erro permaneceu igual. As 63 chegaram dentro do prazo na R4.

| Medida | [R2](025-omarchy-rtx.json) | [R4](025-omarchy-rtx-r4.json) |
| --- | ---: | ---: |
| Entregas em 117 tentativas | 114 | 114 |
| Entregas em até 300 ms | 72 | 114 |
| Frases sem erro em até 300 ms | 39 | 63 |
| Mediana geral | 295,85 ms | 234,38 ms |
| p95 geral, posição 112 | 328,35 ms | 269,02 ms |
| p95 das entregas | 326,03 ms | 267,06 ms |
| Máximo das entregas | 337,73 ms | 276,76 ms |
| Erros em 456 palavras | 123 (26,97%) | 121 (26,54%) |
| Frases sem erro de palavra | 63 | 63 |

- Mesma [medição até a mudança do campo GTK](025-colagem.md#chegada-ao-destino)
  desde o comando de parada. Omarchy x86_64, RTX 5070 Laptop como única GPU
  visível, Vulkan0 confirmado, quatro threads, Large V3 Turbo Q8_0, português
  literal e sem dicas. Sway com Pixman, PipeWire 1.6.12 e entrada virtual
  isolados com Bubblewrap. O ensaio não mede o microfone nem a sessão pessoal.
- Três rodadas na mesma ordem embaralhada com semente 42, com 11 gravações
  humanas públicas e 28 sintéticas por rodada. Excluímos o aquecimento
  de 1.753 ms. A R4 entregou 38 de 39 no prazo em cada rodada. Das 114
  entregas pareadas, 110 ficaram mais rápidas. A redução mediana foi
  60,32 ms. A comparação cobre uma execução de cada versão nesse ambiente.
- As falhas ocupam os últimos lugares no cálculo do p95. O roteiro terminou
  com código 1 pelas três omissões de `cv9353`. Em todas houve sinal por
  1,90 s e a mensagem “Não ouvi nenhuma fala”. As seis palavras por vez
  contam como 18 erros. Os três registros de `whisper_encode: failed to eval`
  não permitem atribuir a causa. Só uma saída bruta mudou, em `cv9226`,
  de cinco para três erros. A diferença não comprova melhora de precisão.
- O verificador de integridade retornou 0 com o manifesto e o JSONL no
  Omarchy. Para recalcular os indicadores e conferir o pacote desta revisão,
  execute na raiz do projeto com o caminho do pacote em `PACOTE_R4`.

```sh
python3 -B scripts/e2e-linux/verificar_omarchy.py docs/evidencias/025-omarchy-rtx-r4.json --pacote "$PACOTE_R4"
```

### LibreOffice Writer

Em execução separada no mesmo ambiente isolado com Vulkan0, o Writer
aceitou a substituição de uma seleção por ditado. O conteúdo salvo
coincidiu com o histórico. O desfazer nativo, o cancelamento e a proteção
ao trocar de janela passaram. O roteiro retornou 0 com 36 avisos de
`getText()` e dois de escala do GTK. O SHA-256 do JSONL do Writer foi
`1ee8fdf27f82c86010a7053a3b35e52cf9314616548653965d1cb65d11336c06`.
