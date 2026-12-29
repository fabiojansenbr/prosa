# R9 · Primeiro ditado durante a abertura do modelo

29/12/2026 · [Checklist](../PRD-evolucao-do-prosa.md) · [Medições](026-primeiro-ditado.json) · [Teste de abertura](../../crates/prosa-core/tests/primeiro_ditado.rs)

## O que mudou

O Prosa podia aceitar uma gravação enquanto ainda preparava o modelo local. A primeira transcrição aguardava o fim das três leituras de aquecimento de cinco segundos de áudio cada. O tempo de processamento dessas leituras varia com a máquina e a carga. Na R8, a primeira edição por voz chegou a exceder a espera de 45 s do ensaio em Arch emulado.

Na R9, o [motor local](../../crates/prosa-local/src/engine.rs) termina pelo menos uma leitura para preparar a CPU e estimar o custo. Ao fim da primeira e da segunda, a [ponte com o aplicativo](../../crates/prosa-core/src/local.rs) indica se há um ditado reservado. Quando a CPU é o dispositivo primário, o motor pode então liberar o ditado. Uma leitura já iniciada sempre termina. O modelo e a configuração de qualidade permanecem os mesmos.

- A abertura abreviada não fornece medição estável. A sugestão de usar um modelo mais leve por lentidão fica indisponível até uma nova abertura completa.
- Sem ditado em espera, o aquecimento segue até a terceira medição. A GPU, o processador que assumiu após falha da GPU nessa abertura e a calibração explícita preservam o ciclo completo.
- Se a proteção após queda anterior já escolheu a CPU como dispositivo primário, vale a mesma prioridade da CPU escolhida manualmente.
- A estimativa inicial pode afetar quando o motor decide reler o áudio. A comparação de textos vale para os clipes avaliados. A mudança não garante prazos em máquinas sobrecarregadas.

## Omarchy nativo

Intel Core Ultra 9 275HX, Linux x86_64, Rust 1.101.0, Small Q8_0, português do Brasil e duas threads de CPU. A cópia de `prosa-core` disponível era anterior à R8 e falhou na conferência de hash. O controle usou apenas `prosa-local` em uma cópia descartável com 15 hashes conferidos. Não inclui o ciclo de gravação, a seleção do campo ou a colagem.

Cada rodada abriu um motor R9 novo e transcreveu [fala3.wav](../../crates/prosa-local/tests/audio/fala3.wav) de uma só vez. A alternância foi ABBA BAAB. A usa `warm_up()` e B usa `warm_up_until(|| true)`. Em B as quatro chamadas retornaram `None`. Os tempos são medianas acumuladas desde o começo da abertura.

| Até a conclusão de | A · completo | B · fala aguardando |
| --- | ---: | ---: |
| Carga do modelo | 2.867,47 ms | 2.865,27 ms |
| Aquecimento | 4.778,45 ms | 3.507,31 ms |
| Primeiro texto | 5.413,97 ms | 4.138,44 ms |

A redução da mediana até o primeiro texto foi de **1,28 s (23,56%)**. As oito transcrições produziram “A Sicília é a maior ilha do mar Mediterrâneo.”

No segundo controle, cada um dos quatro WAVs de [modelo.rs](../../crates/prosa-local/tests/modelo.rs) foi o primeiro ditado de dois motores novos, alternando AB e BA. O áudio entrou em blocos de 320 amostras sem pausa. Os textos coincidiram inclusive na pontuação. Em cada condição houve uma diferença em 36 palavras (2,78%), com “4” no lugar de “quatro”. Também passaram a recuperação de falha simulada do Vulkan na CPU e o cancelamento seguido de outro ditado. O teste de falha começou na GPU Vulkan0.

Em seguida, o Omarchy recebeu uma cópia integral da R9. A soma SHA-256 do arquivo de compilação conferiu com a do Mac. O teste de integração em `prosa-core` abriu o modelo em 3,54 s e terminou o primeiro texto em 4,19 s, idêntico ao segundo. Essa rodada mede a integração sem passar pela interface.

## Apple M2

O ensaio de integração usa o mesmo [WAV](../../crates/prosa-local/tests/audio/fala3.wav), português, CPU e duas threads. Um processo novo inicia a abertura, aguarda o aviso e reserva o primeiro ditado. Depois da abertura, envia o áudio em blocos de 320 amostras sem pausa. Compara o texto com uma segunda transcrição. O relógio até o primeiro texto inclui a abertura. O custo de CPU do processo inclui também o segundo ditado e a finalização. A ordem em cada modelo é R8, R9, R9, R8, R9, R8, R8, R9.

A primeira série ocorreu com compilações e testes concorrentes. Com Base, a mediana até o texto foi de 4,68 s na R8 e 5,91 s na R9. Com Small, passou de 8,16 s para 9,77 s. A carga oscilou entre rodadas e a R9 foi mais lenta nas duas medianas. As oito execuções do Base trocaram “Sicília” por “cicilha”. As oito do Small acertaram a frase. Repetir fielmente um resultado não garante a grafia correta.

Repetimos as 16 execuções depois do fim das compilações nativas do Mac. O Docker ainda ocupava parte dos núcleos e houve verificação dos instaladores em paralelo. As medianas desta série foram as seguintes.

| Modelo | Primeiro texto R8 | Primeiro texto R9 | CPU do processo R8 | CPU do processo R9 |
| --- | ---: | ---: | ---: | ---: |
| Base Q8_0 | 2,91 s | 2,08 s | 3,69 s | 2,78 s |
| Small Q8_0 | 7,62 s | 4,97 s | 9,38 s | 7,22 s |

As 16 transcrições repetiram os resultados de ortografia da primeira série. A inversão entre séries mostra por que se deve registrar a carga da máquina e separar o tempo total do consumo de CPU. Há apenas quatro observações por combinação em cada série. Os [dados brutos](026-primeiro-ditado.json) incluem também os testes preliminares usados para conferir os dois binários e detectar o erro de grafia do Base.

Depois da recuperação do Docker, repetimos a série sem as compilações e os ensaios de instalação do Mac. Os dois binários foram os mesmos, conferidos por SHA-256.

| Modelo | Primeiro texto R8 | Primeiro texto R9 | CPU do processo R8 | CPU do processo R9 |
| --- | ---: | ---: | ---: | ---: |
| Base Q8_0 | 895 ms | 727 ms | 1.823 ms | 1.499 ms |
| Small Q8_0 | 2.815 ms | 2.263 ms | 5.831 ms | 4.719 ms |

Com a carga menor, o primeiro texto do Small chegou 552 ms antes, uma redução de 19,6%. Os textos de cada modelo coincidiram nas três séries.

Os testes locais de `prosa-core` e `prosa-local` passaram em 284 casos, com 35 ignorados pela execução padrão. A formatação e o Clippy passaram. Além do teste de abertura, executamos cinco opcionais de `modelo.rs` com Small. Passaram os testes de recuperação e nova tentativa de GPU, cancelamento seguido de ditado, desligamento com remetente de áudio ativo e transcrição de arquivo e fluxo. Na máquina sob carga, uma leitura do fluxo levou 20 s depois da fala. Esse teste valida as palavras e não estabelece limite de latência.

## Edição em Arch x86_64 emulado

No Apple M2, o ensaio usa três contêineres sem rede e áudio virtual. Dois executam 11 casos essenciais com Base, um no PipeWire (CPUs 2–5) e outro no PulseAudio (0–1). O terceiro executa sete casos com Small e três comandos sintetizados no PipeWire (6–7). São duas threads por motor. O prazo para voltar ao estado ocioso após `stop` segue em 45 s.

A [rodada anterior da R8](017-eco-r8.md) passou em cinco de sete casos com Small. Na reprodução com o pacote e o roteiro originais passaram os 22 casos com Base e quatro dos sete com Small. A edição excedeu 45 s e desfazer encontrou o conteúdo inicial incorreto. A expansão do atalho foi reconhecida, mas o Prosa recusou a colagem ao não conseguir confirmar o campo ou a seleção. O registro não permite apontar a causa da recusa. As proteções de foco foram mantidas.

Uma coleta adicional da R8 com instrumentos de medida, simultânea às compilações, foi interrompida por indisponibilidade do Docker. A consulta de estado seguinte excedeu os 6 s permitidos por invocação do cliente. A última consulta bem-sucedida ainda indicava processamento. O tempo parcial de 23,07 s não é uma latência de conclusão.

O [roteiro atualizado](../../scripts/e2e-linux/README.md#comandos-locais-e-edição) mede do retorno de `stop` até observar `idle` ou encerrar a espera. O campo GTK e o histórico são conferidos depois. Se editar falhar, a suíte continua reprovada e identifica desfazer como não executado por dependência. O roteiro registra a posição da seleção no início e no fim sem reproduzir conteúdo nesses registros.

O primeiro registro de seleção relatou uma faixa vazia após selecionar o campo inteiro. No Omarchy em Sway privado e GTK 4.24.2, `select_region(0,8)` deixou a posição em 8. A propriedade `selection-bound` devolveu 8 no `Gtk.Entry` e 0 no `Gtk.Text`. A consulta `get_selection_bounds()` devolveu a faixa correta nos dois. O roteiro passou a usar essa consulta e, quando não há seleção, a própria posição do cursor.

Com o pacote nativo da R9 no emulador, **passaram os 29 casos simultâneos**. A edição voltou a `idle` em 34,09 s e desfazer em 4,53 s. O GTK e o histórico confirmaram “Vou amanhã” e depois “Vou hoje”. A seleção inicial foi de 0 a 8 e depois de 0 a 10. Nenhum comando acionou o revisor. O ensaio usou as mesmas imagens, modelos, áudios, divisão de CPUs, duas threads por motor e prazo de espera. Após o episódio de falta de memória, cada contêiner da R9 foi limitado a 1.320 MiB e não havia compilação concorrente. Em ensaios separados, a captura se recuperou de uma interrupção tanto no PipeWire quanto no PulseAudio. A primeira edição continua lenta sob emulação. Uma única repetição bem-sucedida não descarta novos atrasos.

## Edição no Omarchy nativo

O mesmo pacote x86_64 passou em **19 de 19 casos** em contêineres descartáveis com Sway e PipeWire 1.6.12 virtual. Os sete comandos com Small e os 11 casos essenciais com Base rodaram simultaneamente, nas CPUs 2–3 e 6–7, respectivamente, com duas threads por motor. A regressão de interrupção retomou a captura na mesma thread e no mesmo descritor.

| Caso com Small | De `stop` até `idle` |
| --- | ---: |
| Editar | 564,90 ms |
| Desfazer | 213,77 ms |
| Trocar seleção | 129,19 ms |
| Trocar janela | 173,98 ms |
| Trocar campo | 129,25 ms |
| Atalho em terminal | 218,70 ms |
| Atalho em campo editável | 258,26 ms |

O GTK confirmou os intervalos de seleção esperados e a recusa dos comandos com destino incorreto. Cada duração representa uma observação. Nos ditados com Base, a taxa de erro por palavra variou entre 11,1% e 44,4%. A aprovação do fluxo confirma o destino e o conteúdo da colagem em relação ao histórico. Faltam validar a sessão pessoal, os aplicativos reais e os microfones.

## Verificações da distribuição

Em Arch ARM o pacote passou em 530 testes, com 57 ignorados e nenhuma falha. A instalação no contêiner de compilação conferiu 34 entradas. Passaram os 11 casos essenciais em Sway com PipeWire e áudio virtual. Na retomada do Docker, confirmamos a recuperação da captura após uma interrupção no mesmo descritor e a integridade da colagem. O script auxiliar teve um erro de sintaxe após gravar as saídas. Conferimos os registros e os códigos de saída dos testes separadamente. Também passaram 11 verificações de sessão, cinco de colagem, duas de privacidade e a repetição do primeiro ditado com Base e Small. A transcrição de “Sicília” teve o mesmo erro no Base. O teste com comandos no ARM ficou fora desta rodada. As medições de CPU no Mac e no Omarchy usaram modelos reais com arquivos de teste.

A VM do Docker ficou sem memória durante a compilação x86_64 emulada e o sistema encerrou o compilador. Os três contêineres de teste da R8 foram encerrados e a comunicação com o Docker voltou sem reinício. Para a R9 x86_64 utilizamos a compilação nativa do Omarchy. O primeiro teste de proxy nesse ambiente falhou porque faltava resolver `localhost`. O ajuste ficou restrito ao ambiente de teste e a repetição completa passou com 530 aprovações, 57 testes ignorados por padrão e nenhuma exclusão. O pacote foi montado com npm e cabeçalhos SPIR-V temporários. Houve aviso sobre a lista de espelhos ao gerar o `.BUILDINFO`, que contém 1.170 registros de pacotes. Conferimos a arquitetura, a versão e as somas internas de `.MTREE`. O pacote passou no ciclo isolado de instalação, atualização, recusas e reversão.

Os quatro arquivos do Mac passaram pela conferência de arquitetura, assinaturas locais e integridade dos DMGs. O teste usou Apple Silicon diretamente e Intel via Rosetta no mesmo M2. A troca em perfil sintético recusou arquivo truncado e preservou o perfil de R8 para R9 e de volta à R8. A verificação das assinaturas de distribuição usou a 0.3.0 e a 0.3.1 publicadas. A R9 tem assinatura ad hoc e não foi notarizada.

O [relatório dos pacotes](025-pacotes-r9.json) separa os ambientes. Nenhuma rodada ativou o microfone físico ou substituiu a instalação de uso diário.

## Como repetir a comparação no Mac ou no Linux

Use duas cópias temporárias da árvore R9. Na cópia A, aplique o [patch da R8](026-base-r8.patch) para restaurar somente os dois arquivos de produção. O novo teste fica idêntico nas duas cópias. A partir da pasta que contém as cópias `A` e `B`, execute em Bash com o modelo local indicado em `PROSA_TEST_MODEL`.

```bash
set -eu
(cd A && patch -p1 < docs/evidencias/026-base-r8.patch)
for pasta in A B; do
  (cd "$pasta" && cargo test --release --locked -p prosa-core \
    --test primeiro_ditado --no-run --message-format=json) > "$pasta.jsonl"
  python3 - "$pasta" <<'PY'
import json, shutil, sys
nome = sys.argv[1]
with open(nome + ".jsonl") as f:
    arquivos = [r["executable"] for r in map(json.loads, f)
                if r.get("executable") and r["target"]["name"] == "primeiro_ditado"]
[binario] = arquivos
shutil.copy2(binario, nome + ".bin")
PY
done
python3 B/scripts/medir-primeiro-ditado.py A.bin B.bin "$PROSA_TEST_MODEL"
```

O [comparador](../../scripts/medir-primeiro-ditado.py) recusa o teste ausente, uma execução com erro ou a divergência de texto. A conferência com a referência ignora caixa e pontuação e registra separadamente uma grafia incorreta mesmo que ela se repita.
