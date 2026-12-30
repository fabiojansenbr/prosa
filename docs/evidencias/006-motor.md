# Calibração, perfis e memória · 2.5, 2.6 e 2.8

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios](../../specs/006-motor.md) · [Corpus](002-avaliacao.md)

## Calibração local

Em 28/12/2026 no Apple M2 com macOS 26.5.2, o teste com Base Q8_0 e diretório temporário encontrou quatro combinações válidas. Mediu, após o aquecimento, a carga sintética de cinco segundos e 20 tokens. Estes valores são de uma rodada com o computador em uso.

| Aparelho efetivo | Threads | Duração em ms |
| --- | --- | ---: |
| Metal Apple M2 | automáticas | 62,46 |
| Metal Apple M2 | 2 | 71,47 |
| CPU | 2 | 137,73 |
| CPU | automáticas | 181,91 |

O resultado só ordena as combinações naquela rodada. Houve variação sob carga, inclusive uma execução separada de CPU acima de seis segundos. Repetir com a máquina livre antes de escolher. O ensaio não mede reconhecimento correto nem o intervalo até a colagem. A seleção permanece manual e não foi alterada no perfil de uso.

Os testes exclusivos de CPU com Base e Small verificaram o bloqueio com reserva ativa, duas contagens de threads e a liberação do motor. A simulação cobre vários modelos, arquivo próprio, falha e troca de dispositivo. O tempo de uma GPU que recorreu à CPU é descartado. Cancelar impede novas combinações e resultados parciais, podendo aguardar a operação nativa em andamento. A ponte simulada cobriu troca de provedor e aplicação explícita sem download.

## Perfis e memória

Os orçamentos de Rápido, Equilibrado e Máxima precisão são 500, 1.000 e 2.000 ms para decisões de leitura e 75, 150 e 300 ms para a releitura de baixa confiança. São parâmetros de decisão. A leitura obrigatória pode demorar mais. O perfil padrão preservou os 210 textos da fase 1 em produção na CPU, com os mesmos hashes das entradas, 105 por modelo. Na amostra fala3 com Small, os três perfis passaram por cancelamento, ditado e repetição integral do áudio. O resultado da repetição foi idêntico.

Em modo adaptativo, dois ditados em até 120 s mantêm o limite com memória normal. Uso esporádico reduz o prazo pela metade respeitando 60 s e o teto manual. Sob pressão, a verificação usa intervalos de até 30 s durante a ociosidade. Zero desliga a liberação. Dados ausentes conservam o limite. O kernel deste Mac retornou nível normal. Os testes usaram pressão simulada. Em Windows e Linux, até 10% disponível indica pressão. As rotinas Windows passaram em compilação isolada. Não houve ensaio de pressão real nem execução nesses dois sistemas.

A leitura de preferências antigas, a serialização e a troca de aparelho, modelo, perfil, limite ou threads estão cobertas por testes. Os controles foram exercitados em português, inglês e espanhol. Em conjunto com as preferências de voz e estilo foram 24 cenários de tela, sem problemas automáticos. Para reproduzir os testes opcionais, definir PROSA_TEST_MODEL com um arquivo Whisper local e executar cada caso em processo próprio.

```sh
cargo test --locked -p prosa-core --lib calibration_real_cpu -- --ignored --test-threads=1 --nocapture
cargo test --locked -p prosa-core --lib calibration_real_devices -- --ignored --test-threads=1 --nocapture
cargo test --locked --release -p prosa-local --lib profiles_keep_speech -- --ignored --test-threads=1
```

Na segunda rodada, com Small na CPU, cada perfil produziu uma prévia antes do cancelamento. Mantivemos um emissor de áudio aberto e conferimos a resposta de cancelamento do próprio motor. A transcrição seguinte e a releitura integral também passaram. O teste impede confundir o encerramento natural do canal com cancelamento.
