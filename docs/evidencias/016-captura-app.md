# 016 — Captura por aplicativo

[Critérios do item 4.3](../../specs/016-captura-app.md) · 28 e 29/12/2026 · macOS arm64 e detector x86_64 via Rosetta · ensaio sintético sem abrir aplicativos de áudio, iniciar captura ou acessar o microfone.

## Comportamento e limites

- **AC-016-01.** A opção “Ouvir apenas um aplicativo” aparece com a fonte nativa do macOS 13 ou superior. Só nesse modo a janela principal solicita a lista local de aplicativos regulares abertos. O menu usa o nome e o PID para distinguir homônimos. Não há coleta de títulos de janelas nem gravação da lista. Nenhuma fonte desse tipo é selecionada automaticamente.
- **AC-016-02.** Início e retomada resolvem novamente o PID e o instante de lançamento. A ponte nativa confere a instância e procura o PID e o identificador do pacote no conteúdo compartilhável. O filtro de inclusão recebe um único aplicativo e nenhuma janela de exceção. O Prosa registra apenas a saída de áudio. Se o aplicativo fechar, a notificação de término sinaliza falha e os blocos tardios são ignorados. Permissão recusada, ausência no conteúdo compartilhável e troca de instância exigem nova tentativa. Só a escolha explícita da fonte de sistema pelo protocolo usa o filtro geral.
- **AC-016-03.** O [ScreenCaptureKit filtra áudio por aplicativo](https://developer.apple.com/videos/play/wwdc2022/10155/), incluindo outras abas e janelas. A lista inicial do AppKit pode conter um aplicativo que o ScreenCaptureKit não permite compartilhar. O microfone opcional da reunião continua independente e pode captar som ambiente. No Linux os monitores de saída e no Windows o loopback do dispositivo continuam abrangendo a saída completa. A interface informa esses limites em português, inglês e espanhol.

## Verificação

- **AC-016-04.** A prova em Objective-C usou processos fictícios com o mesmo nome, PID divergente, pacote divergente, data ausente, identidade do próprio processo, encerramento e lista vazia. Passou com avisos tratados como erros. Numa cópia temporária, trocar a conjunção por disjunção entre PID e pacote fez a prova falhar. O código original passou.
- Os 13 testes dos três arquivos da interface passaram, incluindo seleção automática, isolamento dos modos, saída desconectada, reinício com mesmo PID e verificação dos catálogos. Após a integração das traduções e dos ajustes paralelos, o verificador do Svelte terminou com zero erros e zero avisos.
- A notificação sintética de encerramento de outro processo foi ignorada. A do processo escolhido marcou falha. Os dois testes Rust do módulo macOS passaram isoladamente e no binário de testes integrado, cobrindo a seleção exata, a rejeição de identificadores inválidos e o descarte de callbacks após uma falha. A prova do monitor ativo com tabela sintética também passou. A primeira compilação encontrou um erro de tipo na busca em desenvolvimento. Depois da correção paralela, usei diretamente o binário de testes recém-compilado no workspace e cancelei a espera redundante pelo bloqueio do Cargo.
- Não foram executadas as provas ignoradas de dispositivos físicos, nem o fluxo interativo de permissões. O ensaio sintético verifica a decisão de seleção e as reações a falhas. Ainda falta comprovar o isolamento acústico com duas reproduções simultâneas, inclusive ao pausar, retomar, encerrar e reabrir o aplicativo escolhido.

## Revisão da fila de entrada · AC-016-05

A revisão encontrou uma janela de até uma rodada de 50 ms em que o Assistente encaminhava blocos antes de consultar a fase, o microfone e a falha da fonte. Agora a captura verifica a sessão antes de drenar a fila. Cada abertura recebe uma permissão própria. O comando de desligar o microfone revoga apenas essa entrada. Pausa, encerramento e cancelamento revogam ambas. O callback e a retirada de cada bloco conferem a permissão, o bloqueio de tela e a falha da fonte.

O corte é lógico no momento da revogação. A liberação física do dispositivo pode ocorrer na próxima rodada. Os blocos ainda na fila de entrada são descartados para a fonte revogada. Um bloco já aceito antes do corte pode concluir o envio aos dois destinos. O encerramento conserva a escrita final do áudio aceito e a conclusão do trabalho de transcrição. A permissão de captura é independente do cancelamento da transcrição.

Os dois testes da fila e os dois testes da ponte Rust do macOS passaram juntos em um executável isolado. A prova intercala a revogação entre duas retiradas da mesma rodada e verifica também os callbacks posteriores. Com o microfone desligado, o bloco do aplicativo continua disponível. Encerramento, falha e bloqueio interrompem ambas as entradas.

Em uma cópia temporária retirei apenas o filtro de saída da fila. Os dois testes falharam como esperado. Um liberou indevidamente o segundo bloco de microfone e o outro liberou um bloco da saída após o encerramento.

## Falha de microfone durante o desligamento · AC-016-05

Um erro tardio do microfone usava o mesmo indicador de falha da saída e podia interromper a captura do aplicativo. Agora cada abertura registra o estado do microfone separadamente. Desligá-lo invalida tanto um erro ainda pendente quanto os callbacks que chegarem depois. O áudio do aplicativo continua na fila. Uma falha real da saída permanece registrada mesmo que o usuário desligue o microfone.

Se a sessão já recebeu a falha enquanto o microfone estava ativo, ela interrompe a captura e informa que o microfone está indisponível. A revogação posterior não reabre uma captura encerrada.

Os quatro testes isolados da fila passaram. Duas cópias temporárias verificaram a sensibilidade das regressões. Voltar a compartilhar o indicador de falha fez um teste falhar. Manter um erro pendente depois da revogação fez dois testes falharem.

Em um segundo executável isolado no macOS, os oito testes de entrada e da ponte Rust passaram, incluindo os quatro da fila. A prova chamou o mesmo callback usado pelo CPAL com erros sintéticos de dispositivo indisponível e de prioridade em tempo real recusada. A recusa de prioridade manteve as duas fontes ativas. Uma tentativa de acessar o dispositivo físico faria o teste falhar. O ensaio não mede o tempo de fechamento do dispositivo.

## Reprodução local

```sh
out=$(mktemp -d)
rustc --edition 2021 --test crates/prosa/src/assistant/input/queue.rs -o "$out/fila" && "$out/fila"
xcrun clang -mmacosx-version-min=13.0 -fobjc-arc -fblocks -Wall -Wextra -Werror \
  crates/prosa/macos/tests/escuta.m -framework AppKit -framework ScreenCaptureKit \
  -framework CoreMedia -o "$out/escuta" && "$out/escuta"
CARGO_BUILD_JOBS=2 cargo test --offline -p prosa --bin prosa assistant::macos::
CARGO_BUILD_JOBS=2 cargo test --offline -p prosa --bin prosa assistant::input::
cd ui
npm test -- src/lib/assistant-source.test.ts src/lib/assistant.test.ts src/lib/texto.test.ts
npm run check
```

## Ensaio de isolamento entre dois aplicativos · AC-016-04

**Pendente a reprodução simultânea no Mac.** A partir da raiz do repositório, com macOS 13 ou posterior e ferramentas de desenvolvimento do Xcode, o [comando padrão](../../crates/prosa/macos/tests/isolamento.sh) testa a seleção de processos, a ponte de áudio, a [abertura simulada](../../crates/prosa/macos/tests/abertura.m) e o [detector](../../crates/prosa/macos/tests/isolamento.m) com dados sintéticos. Compila dois aplicativos temporários com identificadores diferentes e confere as assinaturas locais. Não inicia os aplicativos, não consulta permissões e não captura áudio.

```sh
bash crates/prosa/macos/tests/isolamento.sh
```

A [prova do ciclo de captura](../../crates/prosa/macos/tests/ciclo.m) chamou as funções de abertura e fechamento da ponte de produção com dois processos fictícios de mesmo nome e pacote. Usou blocos PCM em memória do CoreMedia e a configuração real de áudio mono a 16 kHz. Substituiu a consulta de aplicativos, as notificações, os filtros e os fluxos de captura por objetos locais. Conferiu a composição do filtro de inclusão, o encaminhamento de cada bloco e a rejeição de blocos marcados como vídeo. Fechar e reabrir a primeira fonte preservou a segunda. A prova também cobriu notificações de término, reutilização de PID, fonte ausente, erros de abertura e respostas tardias após a pausa. A saída completa só foi solicitada no controle explícito correspondente.

Em cinco cópias temporárias, a prova falhou ao introduzir separadamente cada defeito. A versão original voltou a passar.

- Substituir a inclusão de um aplicativo pela saída completa.
- Manter o contexto dos callbacks depois de fechar a captura.
- Reutilizar a seleção antiga após reiniciar o processo com o mesmo PID.
- Ignorar o erro de consulta do conteúdo disponível.
- Deixar uma captura iniciar após o fechamento sem interrompê-la novamente.

O Clang não apontou problemas na análise estática da ponte simulada e do detector. Ambos passaram com AddressSanitizer e UndefinedBehaviorSanitizer. O script passou no ShellCheck. Os objetos simulados validam os pedidos feitos ao sistema e a reação às respostas. O isolamento realizado pelo ScreenCaptureKit só pode ser confirmado com áudio real dos dois aplicativos.

Na primeira rodada, o detector passou nos 11 casos offline, com avisos de compilação tratados como erros. Aceitou o tom isolado e vazamento de 3% em amplitude. Rejeitou 3,5%, mistura em partes iguais, fonte trocada, outro tom forte, silêncio, sinal fraco, amostra inválida, sequência incompleta e falha tardia. Em uma cópia temporária, permitir vazamento de até 100% fez a prova falhar. A versão original voltou a passar.

No macOS 26.5.2 arm64, a análise estática do Clang não apontou problemas nos dois arquivos Objective-C do ensaio. A prova offline passou também com AddressSanitizer e UndefinedBehaviorSanitizer. Argumentos inválidos retornaram código 2 e a prova original de seleção por processo passou novamente.

### Vazamento breve e atraso de entrega em 29/12/2026

O ensaio anterior aprovou as duas direções quando o outro tom vazava com 20% da amplitude do escolhido nos últimos 20 ms. Na janela de 200 ms, o detector mediu apenas 2% (−34 dB). A janela de 20 ms revelou os 20% (−14 dB) e a prova recusou a mistura. Ajustamos as frequências para que os dois tons completem ciclos inteiros na janela menor. Os novos casos cobrem um vazamento no fim e outro dividido entre duas janelas.

O ensaio também podia aceitar duas rajadas separadas que entregassem todo o áudio aos 1,60 s e 2,24 s. Agora cada janela deve chegar até 500 ms antes ou depois do instante esperado para seu fim. Os três controles de tempo aceitam a entrega regular e recusam cada uma das duas rajadas. Esse critério aproxima a simultaneidade pela chegada dos blocos. A tolerância ainda admite atrasos ou rajadas menores, e a medição por janela pode diluir vazamentos mais breves.

O detector passou nos 16 controles offline, inclusive com AddressSanitizer e UndefinedBehaviorSanitizer. A análise estática do Clang e o ShellCheck passaram. Em cópias temporárias, voltar a janelas de 200 ms ou conferir o horário apenas na última janela fez a prova falhar em cada caso. A ponte de produção permaneceu igual.

Uma segunda revisão encontrou pausas de um segundo que ainda passavam na tolerância de cada janela. No primeiro caso, 50 janelas chegaram aos 0,50 s e 50 aos 1,50 s. No segundo, chegaram 25 aos 0,01 s, 50 aos 1,01 s e 25 aos 2,01 s. Em uma cópia temporária, a verificação anterior aprovou as duas sequências. Agora o intervalo entre conclusões de janelas também tem limite de 500 ms, incluindo a primeira desde o início da medição. O detector recusou as duas sequências e aceitou grupos regulares de cinco janelas a cada 100 ms. O total passou a **19 controles do detector**.

### Abertura e encerramento em 29/12/2026

A ponte exige PID e data de lançamento para distinguir instâncias. O cabeçalho `NSRunningApplication.h` do SDK local informa que `launchDate` fica indisponível para aplicativos iniciados fora do LaunchServices. O ensaio antes executava diretamente o binário via `NSTask`. Agora pede uma nova instância de cada pacote temporário ao `NSWorkspace`, confere caminho, identificador e data e espera até três segundos por abertura. Uma instância inesperada não é usada nem encerrada.

Os aplicativos aguardam um sinal na pasta temporária. O ensaio só libera o som após o início das duas capturas. Remover o sinal revoga a reprodução, inclusive se o aplicativo abrir atrasado. O ensaio encerra as instâncias identificadas mesmo após falha, força a saída se o pedido normal não funcionar e exige confirmação de encerramento para aprovar. Cada gerador também mantém o limite independente de 20 segundos.

Os **sete controles de abertura simulada** cobriram erro de abertura, início e encerramento normais, encerramento forçado, caminho ou identificador divergente, data ausente e conclusão após o prazo. Esses sete controles e os 19 do detector passaram no roteiro padrão e com AddressSanitizer e UndefinedBehaviorSanitizer. O ShellCheck e a análise estática do Clang passaram. Em uma cópia temporária do temporizador, objetos fictícios também confirmaram cinco situações de reprodução, com sinal ausente na chegada, espera, liberação sem repetição, erro de início e revogação. Nenhum aplicativo de áudio foi iniciado nessa verificação. O fluxo real de abertura e captura ainda depende do ensaio autorizado.

### Vazamento entre blocos em 29/12/2026

O detector aceitava um vazamento de 5% da amplitude por 20 ms se metade do pulso caísse em cada bloco. Medimos 2,50% nas duas direções (−32,04 e −32,03 dB), abaixo do limite de 3,16%. O [detector corrigido](../../crates/prosa/macos/tests/isolamento.m) mede os 5% (−26,02 dB) nas duas direções e rejeita a mistura.

Agora a análise de energia avança uma amostra por vez, mantendo as últimas 320 amostras de cada fonte em memória. Em dois segundos, são 31.681 janelas de 20 ms por fonte. Os 100 blocos de tempo continuam determinando os prazos de entrega. A mudança se limita ao ensaio. Vazamentos mais curtos que 20 ms ainda podem ser diluídos na medição.

Os quatro controles adicionais cobrem o pulso dividido nas duas direções e pulsos de 3% e 3,2% com início 73 amostras após o limite de um bloco. O detector anterior falhou nessa prova. O corrigido passou nos **23 controles** em arm64 e x86_64 via Rosetta. Uma cópia temporária que media somente ao fim de cada bloco voltou a falhar. A análise estática do Clang passou. O detector, as provas da ponte e os sete controles de abertura passaram também com AddressSanitizer e UndefinedBehaviorSanitizer em arm64.

Para repetir a verificação ampliada na raiz do repositório, use o comando abaixo. Ele testa em memória 320 posições de início, dois sentidos e três amplitudes de vazamento, sempre com duração de 20 ms. Os **1.920 casos** passaram, com aceitação apenas dos pulsos de 3%.

```sh
(
  set -eu
  cd crates/prosa/macos/tests
  out=$(mktemp -d)
  trap 'rm -rf "$out"' EXIT
  xcrun clang -x objective-c -I. -mmacosx-version-min=13.0 -O2 -fobjc-arc -fblocks \
    -Wall -Wextra -Werror -DTOM_A=1000 -DTOM_B=1550 -framework AppKit \
    -framework CoreMedia -framework ScreenCaptureKit -framework CoreGraphics \
    -o "$out/varredura" - <<'EOF'
#define main detector_main
#import "isolamento.m"
#undef main
int main(void) {
    @autoreleasepool {
        double leak[] = {.0006, .00064, .001};
        int total = 0;
        for (int rev = 0; rev < 2; rev++)
            for (int i = 0; i < length; i++)
                for (int j = 0; j < 3; j++) {
                    int start = rate + i;
                    if (!syntheticRange(rev ? TOM_B : TOM_A, rev ? TOM_A : TOM_B,
                            .02, leak[j], 0, length * windows, 0, j == 0,
                            start, start + length)) return 1;
                    total++;
                }
        printf("%d casos aprovados.\n", total);
    }
    return 0;
}
EOF
  "$out/varredura"
)
```

### Consulta sem captura

```sh
bash crates/prosa/macos/tests/isolamento.sh --verificar
```

Esta opção consulta apenas `CGPreflightScreenCaptureAccess()`. Retorna 0 quando a permissão prévia está presente e 3 quando está ausente. Não pede acesso nem inicia aplicativos de teste. A verificação retornou **3** em 28 e 29/12/2026. O ensaio ao vivo não foi iniciado. A combinação de `--verificar` com `--ao-vivo` foi recusada com código 2.

### Reprodução autorizada

**Somente no ensaio futuro, com autorização e na presença da pessoa responsável pelo Mac**, feche outras fontes de som e conteúdo sensível, reduza o volume antes do teste e deixe a sessão desbloqueada em uma mesa visível. Use uma saída local estável e um terminal que já tenha permissão para captura de tela e áudio do sistema. A verificação prévia negativa cancela o ensaio antes de abrir os aplicativos. Se o macOS exibir uma confirmação adicional, siga a decisão da pessoa responsável. A autorização do terminal não valida a do Prosa instalado.

```sh
bash crates/prosa/macos/tests/isolamento.sh --ao-vivo
```

- O modo ao vivo repete a prova offline e abre dois aplicativos de teste, cada um com uma janela e um [tom contínuo](../../crates/prosa/macos/tests/tom.m) de pico 0,02. A emite 1.000 Hz e B, 1.550 Hz. Cada processo tem limite próprio de 20 segundos. O script remove os pacotes temporários ao sair.
- A ferramenta usa duas instâncias da [ponte de produção](../../crates/prosa/macos/escuta.m) com os respectivos processos e instantes de lançamento. Nunca solicita o filtro de saída completa. Não abre microfone, não salva amostras em disco e só imprime medidas e estados. Se o filtro falhar, até sons de outros aplicativos podem chegar ao detector em memória.
- Após ambas as capturas iniciarem e os tons estabilizarem por 500 ms, cada uma deve fornecer 100 blocos de 20 ms a 16 kHz. O relógio monotônico de chegada dos blocos mede a tolerância de 500 ms por bloco a partir do início comum e o intervalo máximo de 500 ms entre blocos concluídos. O centésimo bloco deve chegar entre 1,5 e 2,5 segundos. A prova não compara os horários originais das amostras.
- Em **cada janela deslizante de 20 ms**, o tom escolhido deve ter amplitude de pico de pelo menos 0,002 e representar pelo menos 90% da energia. O outro tom deve ficar pelo menos 30 dB abaixo do selecionado, ou cerca de 3,16% em amplitude. Esses limites são critérios do ensaio. Falha de abertura, atraso, fonte encerrada ou qualquer janela fora dos limites impede a aprovação.

Para registrar a prova física, anotar versão do macOS, dispositivo de saída, duração, resultado final e medidas por tom. Uma falha por falta de sinal ou incompatibilidade com duas capturas simultâneas deixa o isolamento inconclusivo. O ensaio mede dois tons pela ponte nativa. Continuam pendentes os fluxos da interface, pausa e retomada, encerramento e reabertura da fonte e recusa de permissão no Prosa.

## Checklist

- [x] Definir um resultado observável para cada requisito, com exemplo de sucesso, erro e limite.
- [x] Demonstrar que os testes detectam o defeito que pretendem evitar. Corrigir as falhas e executar novamente.
- [x] Verificar migração e recuperação em dados temporários quando houver mudanças de armazenamento. Não houve mudanças de armazenamento.
- [x] Executar a suíte de regressão, as verificações estáticas e a compilação. Identificar casos ignorados.
- [x] Validar as janelas deslizantes com os 23 controles do detector e a varredura de 1.920 casos sintéticos.
- [x] [Concluir a fala já aceita ao desligar o microfone](028-cancelamento.md), sem aceitar novas amostras dele, interromper o áudio do sistema ou reter uma fala descartada.
- [ ] Confirmar o isolamento nas duas direções com duas reproduções reais simultâneas e registrar as medidas por tom.
- [ ] Conferir na interface do Prosa a seleção, pausa, retomada, encerramento e reabertura da fonte e recusa de permissão.
- [x] Solicitar verificação independente, resolver os achados e vincular as evidências ao checklist.
- [x] Atualizar documentação, traduções e restrições conhecidas antes de fechar a entrega.

[Resultados da integração e verificações pendentes](fases-3-a-5.md)
