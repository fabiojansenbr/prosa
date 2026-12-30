# R12 · Mudanças rápidas de volume no ditado

[Plano](../PRD-evolucao-do-prosa.md) · [Comparador de microfones](ensaio-microfones.md) · [Decisões e resultados](030-ganho.json) · [Tempos por gravação](030-tempos.json)

Uma voz baixa pode ensinar ao Prosa um ganho alto. Se a fala seguinte for mais forte, o ganho anterior pode distorcer o som antes da transcrição. Com [fala3.wav](../../crates/prosa-local/tests/audio/fala3.wav) e ganho de 3,10×, a R11 cortava 2.131 amostras e ainda podia aproveitar o texto ao vivo.

- **Prévia** → Ao atingir o limite de amplitude, o [controle de ganho](../../crates/prosa/src/capture/gain.rs) reduz o reforço para deixar margem de 5% quando possível. Mantém o ajuste por 100 ms e depois dobra o ganho a cada meio segundo até o valor solicitado. Um novo pico pode reduzir o ganho novamente. O controle preserva o nível original como mínimo e não corrige uma entrada já saturada.
- **Texto final** → Se o ganho inicial acima de 1× levaria alguma amostra ao limite, o [ditado](../../crates/prosa/src/pipeline.rs) usa a gravação original com o volume calculado sobre a fala inteira. A verificação inclui picos antes do recorte e funciona mesmo quando o modelo abre depois da captura. A regra anterior de divergência de volume continua valendo. As duas condições juntas provocam uma única releitura.
- **Custo** → O [motor](../../crates/prosa-local/src/engine.rs) recebe diretamente o bloco já preparado. Isso elimina uma cópia do áudio amplificado. A verificação final pode percorrer a gravação e a releitura toma tempo. Com ganho neutro a verificação de picos é dispensada.
- **Gravação e perfil** → O ajuste da prévia só modifica a cópia enviada ao motor. As escutas F e A continuam usando os cortes originais. A tecla T permite conferir o tratamento aplicado à prévia.

## Comparação controlada

Em 29/12/2026, usamos os 20 áudios de falantes do [ensaio de precisão](002-avaliacao.md) e a frase de teste sobre a Sicília. São 138 palavras em 21 arquivos mono de 16 kHz, com 1.678.464 amostras. Testamos os modelos Base e Small Q8_0 em CPU, em português, sem dicas. Os ganhos foram impostos para simular uma mudança brusca de voz.

O primeiro protótipo reduzia picos na prévia e mantinha o texto ao vivo. A 3,10×, o Base passou de 62 para 68 erros. Descartamos essa estratégia. A versão abaixo preserva as prévias e decide se deve reler o original ao fechar o ditado.

| Ganho | Amostras que passavam do limite na R11 | Arquivos relidos na R11 → R12 | Erros Base R11 → R12 | Erros Small R11 → R12 |
| --- | ---: | ---: | ---: | ---: |
| 2,05× | 2.918 | 0 → 12 | 64 → 59 | 42 → 42 |
| 3,10× | 11.333 | 0 → 19 | 62 → 58 | 43 → 43 |
| 5,20× | 41.018 | 21 → 21 | 58 → 58 | 43 → 43 |

Nas 63 combinações, a R11 saturava 55.269 amostras de 5.035.392. A R12 não acrescentou saturação. Nos 11 casos sem picos, o áudio permaneceu idêntico à R11 byte a byte. O processamento dos arquivos inteiros coincidiu com o de sete divisões em blocos, incluindo blocos irregulares e de uma única amostra.

Os totais combinam as decisões do código com transcrições de WAVs inteiros. Para o caminho ao vivo, o ensaio reproduziu o sinal enviado em blocos de 800 amostras e codificou em PCM16. Na releitura, usou o recorte de `speech_with_gain` e `encode_wav`. A [avaliação](../../scripts/avaliar-precisao.py) conta inserções, omissões e substituições. O resultado estima a mudança de texto nas condições testadas. A temporização das prévias, o vocabulário pessoal e a colagem precisam de ensaios próprios.

Os ganhos de 5,20× já levavam à releitura dos 21 arquivos na R11. A melhora na prévia não altera esses totais. A 3,10× houve um erro adicional do Base em cv9226. No Small, a melhora de uma palavra em cv9292 compensou uma piora em cv9452 em ambos os ganhos menores. O conjunto é pequeno e foi usado para escolher a estratégia. A tabela seguinte usa outras três gravações, separadas antes da validação complementar.

### Três frases fora do conjunto inicial

Usamos [fala1, fala2 e fala4](../../crates/prosa-local/tests/audio), com 27 palavras de referência e os mesmos três ganhos. As [48 transcrições](030-complementar.json) correspondem a 24 arquivos processados em dois modelos. As nove combinações de áudio e ganho ficaram sem novas saturações.

| Ganho | Amostras saturadas R11 → R12 | Erros Base R11 → R12 | Erros Small R11 → R12 |
| --- | ---: | ---: | ---: |
| 2,05× | 922 → 0 | 8 → 4 | 1 → 2 |
| 3,10× | 3.383 → 0 | 6 → 4 | 1 → 2 |
| 5,20× | 11.320 → 0 | 4 → 4 | 2 → 2 |

**Regressão observada.** No Small, a releitura da quarta frase trocou “centro” por “sêntimo” nos dois ganhos menores. No Base, a segunda frase teve um erro a mais a 3,10×. A proteção reduziu a saturação, mas a precisão variou por modelo e por fala. Os resultados justificam manter a versão em avaliação antes de considerar uma atualização geral.

### Custo da prévia

Em um ensaio separado no M2, medimos a preparação do som e a passagem por um canal Rust no mesmo processo, sem Whisper nem dispositivo de áudio. Usamos `fala3.wav`, blocos de 800 amostras (50 ms) e 41 rodadas após dez de aquecimento, alternando a ordem das versões. Cada rodada percorreu o áudio 16 vezes. A mediana do tempo médio por bloco inclui a verificação final de picos diluída nesses blocos.

| Sinal | R11 | R12 |
| --- | ---: | ---: |
| Ganho neutro | 0,199 µs | 0,203 µs |
| Fala a 25% da amplitude e ganho de 3,10× | 0,183 µs | 1,099 µs |
| Fala original e ganho de 3,10× | 0,185 µs | 1,109 µs |

Mesmo eliminando uma cópia, o cálculo para proteger os picos custou cerca de 0,9 µs a mais por bloco amplificado. Havia outras compilações em andamento. A diferença de tempo mais relevante para o usuário é a de uma transcrição adicional.

### Tempo de um passe adicional

No Apple M2, com o motor aquecido e um passe por arquivo e modelo, medimos o tempo de transcrição apenas dos arquivos que precisariam da nova releitura.

| Ganho | Arquivos | Mediana Base | Máximo Base | Mediana Small | Máximo Small |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2,05× | 12 | 71 ms | 196 ms | 195 ms | 454 ms |
| 3,10× | 19 | 63 ms | 370 ms | 189 ms | 533 ms |

O máximo coincide com o percentil 95 pela ordem superior nesses dois grupos. O tempo até a colagem e a frequência real de releitura em uso diário permanecem em aberto. O perfil continua opcional.

## Como verificar

Na raiz do repositório, com as dependências em cache, execute

```sh
cargo test --locked --offline -p prosa-local --lib
cargo test --locked --offline -p prosa --bin prosa --features ensaio-microfones
PROSA_TEST_MODEL=/caminho/ggml-small-q8_0.bin cargo test --locked --offline -p prosa --bin prosa --features ensaio-microfones what_the_microphone_hears_reaches_the_model_even_if_it_opens_late -- --ignored --test-threads=1
```

O último teste usa uma gravação do repositório com o reconhecedor aberto no início, durante e depois da fala, com e sem reforço. A validação com microfones físicos de 2.4 e 2.9 continua pendente.

### Conferências da entrega

- No Mac, a suíte do aplicativo passou em 188 testes com os recursos padrão e em 193 com o comparador ligado, incluindo os mesmos 188. Três ficaram ignorados em cada rodada. A biblioteca local passou em 58, com quatro ignorados. O Clippy passou nos dois pacotes com avisos tratados como erros. O teste opcional de abertura antecipada e tardia passou nas seis combinações com Base e novamente com Small. Na CPU, o Small também passou em quatro testes de cancelamento, releitura, ditado contínuo e ausência de fala.
- No comparador, dois valores de amplitude 0,25 com ganho de 4× chegam exatamente ao limite e dois de 0,4 o ultrapassam. A primeira expectativa de teste só contava os dois últimos. Corrigimos a expectativa para quatro e repetimos a suíte. A única mudança depois do início das compilações foi nesse teste opcional, excluído do aplicativo distribuído.
- O aplicativo Windows x64 foi recompilado com CPU e Vulkan pelo [processo da R11](029-windows.md). O executável inclui 1.577 dos 1.580 módulos de shader da biblioteca, com as mesmas três exclusões da R11. A inspeção verificou o formato PE x64, a DLL do WebView2 e as importações de sistema. A montagem de ambientes de teste em PowerShell no Mac passou nos dois modos, incluindo dez recusas. A execução nativa em Windows e o ciclo do instalador NSIS seguem pendentes.
- No Mac, conferimos a assinatura local, a arquitetura, o mínimo macOS 13 e a integridade dos dois DMGs e das cópias do aplicativo. As distribuições assinadas de 0.3.0 e 0.3.1 passaram na atualização e reversão nas duas arquiteturas. As compilações locais foram testadas à parte, com a variante Intel sob Rosetta.
- No Arch ARM, a suíte padrão passou com 541 testes e 57 ignorados. O teste adicional de captura e perfil passou com 29 testes. O caso dependente de modelo passou separadamente com Small. As verificações cobriram 34 arquivos instalados, 11 cenários em Sway e a retomada da leitura interrompida. O primeiro ditado chegou ao editor com Base e Small. O Base errou “Sicília”. Houve oito avisos de escala GTK na sessão virtual. Os testes usaram CPU, sem GPU nem microfone físico.
- No Arch x86_64 emulado no Mac, o pacote passou na instalação, atualização, verificação de recusas e reversão. A suíte passou com 540 testes, 57 ignorados e um filtrado. O [empacotamento sob Rosetta](../../scripts/pacotes) exclui `linux::tests::missing_programs_are_named`. Esse teste passou no ARM. O executável extraído correspondeu à compilação após a remoção dos símbolos. O Omarchy ficou offline antes da transferência dos fontes da R12.
- O pacote x86_64 instalado passou nos [25 cenários em Sway](030-pacotes.json). Foram 11 essenciais, uma interrupção com retomada no mesmo descritor, sete de comandos de voz, quatro de proteção de campos e dois da bandeja. O relatório inclui as somas dos dez arquivos binários e pacotes para teste.

### Dois ditados na mesma sessão

Nos [dois ensaios com o pacote ARM](030-ditados.json), uma gravação baixa foi seguida pela mesma frase no volume original, com o modelo Base, prévia e reforço ativos e perfil adaptativo desligado. Em cada sessão, cancelamos um terceiro ditado. Usamos um editor GTK em Sway isolado.

| Fonte | Ganho calculado na fala baixa | Ganho da segunda fala | Amostras que saturariam com o ganho anterior |
| --- | ---: | ---: | ---: |
| PipeWire virtual a 48 kHz | 3,169× | 1,000× | 2.212 |
| Arquivo direto a 16 kHz | 3,100× | 1,000× | 2.131 |

As quatro colagens coincidiram com o histórico e preservaram “mar Mediterrâneo”. O Base escreveu “cília” em vez de “Sicília”. Os dois cancelamentos deixaram o editor intacto. Os quatro WAVs salvos coincidiram byte a byte com o áudio reconstruído e não apresentaram saturação. Esses arquivos já passam pelo ajuste de volume da fala inteira. O ensaio do aplicativo confirma a integridade da gravação e da entrega. A decisão de reler o áudio foi verificada separadamente pelo código, pois o aplicativo não expõe esse evento. Houve dois avisos GTK de escala por sessão.
