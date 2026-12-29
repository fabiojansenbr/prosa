# 5.5 · Metas do piloto

[Plano e indicadores](../PRD-evolucao-do-prosa.md) · [Critérios](../../specs/025-metas.md) · [Matriz por sistema](021-plataformas.md)

**Decisão técnica em 29/12/2026.** Manter a versão em desenvolvimento. Os dados atuais não justificam recomendar a publicação da versão 1.0.0.

A [R15](033-revisao.md) acrescentou uma contagem com grafia exata. Com as dez dicas, o Small preservou 15 das 20 grafias originais e 13 das 20 com ruído. A comparação de CPU entre R14 e R15 continuou inconclusiva. As referências históricas da tabela abaixo foram mantidas.

| Indicador | Resultado observado | Situação |
| --- | --- | --- |
| p95 até 300 ms | [117 tentativas por modelo no Linux virtual sob carga](025-colagem.md). Base entregou 85 e Small entregou 108. Apenas 10 e 9 respectivamente chegaram em até 300 ms. No [Omarchy em CPU](025-colagem.md#repetição-no-omarchy-com-a-correção-de-captura), foram 61 e 42 em até 300 ms nas 117 tentativas de cada modelo com a correção de captura. [Na RTX do Omarchy até o GTK](025-wayland.md#omarchy-com-rtx), o Preciso passou de 72 para 114 entregas em até 300 ms nas 117 tentativas. O p95 caiu de 328,35 ms para 269,02 ms. | Meta atingida na R4 com RTX em sessão isolada. Falta medir no desktop de uso com microfone físico. |
| 25% menos erros por palavra | [210 pares de transcrições brutas](002-avaliacao.md) coincidiram com a 0.3.1. Nas vozes humanas limpas, 38 erros em 165 palavras no Small e 69 no Base. | Redução observada de 0% naquele ensaio. A repetição com o motor atual confirmou os 210 pares. Falta avaliar o efeito da revisão. |
| 99,5% de códigos e números preservados | Nos mesmos mil áudios sintéticos, o Preciso passou de [938 na R5](025-codigos.md) para [960 na R6](025-releitura.md) no formato esperado. O [filtro de revisão](../../crates/prosa-core/tests/precisao_numerica.rs) passou também nos 1.000 pares de controle de códigos, lotes, valores e datas. | 96% no reconhecimento de códigos em arquivo inteiro. Abaixo da meta de 995 acertos. Faltam voz real e os demais tipos de número desde o áudio. |
| 95% dos termos personalizados | No [ensaio com quatro listas no M2](025-dicionario.md), Small e Preciso acertaram 16 de 20 termos sintéticos originais com as dez dicas. Sem dicas, acertaram 12 e 11 respectivamente. | Abaixo dos 19 de 20 necessários. Falta medir o vocabulário de uso real. |
| 20% menos CPU em áudio longo | Sem compilações simultâneas, o Small consumiu 28,43 s de CPU por minuto de áudio, contra 28,63 s na 0.3.1. | Redução de 0,68% nessa rodada. Não atingiu a meta. Repetir com mais falas independentes. |
| Zero texto em silêncio digital | As 16 leituras de controle ficaram vazias. | Aprovado na amostra descrita abaixo. Também passaram os [16 controles por modelo](025-omissoes.md) de silêncio, estalos e ruído. Falta silêncio acústico real. |

O [ensaio de eco da R8](017-eco-r8.md) mede o custo do filtro de reuniões isolado. O ganho nessa etapa não comprova redução de CPU na transcrição de áudio longo.

## Comparação com a 0.3.1

Recompilamos o avaliador em modo de produção com os recursos padrão. Antes da transcrição conferimos cada SHA-256 com o manifesto do [ensaio 002](002-avaliacao.md). As 105 entradas por modelo foram processadas novamente com as mesmas dez dicas, no Apple M2 em CPU. A comparação exata com as saídas arquivadas da 0.3.1, em ordem, encontrou zero diferenças com Small Q8_0 e zero com Base Q8_0. Isso permite reutilizar a contagem de erros daquele ensaio. A transcrição bruta não exercita as sugestões do histórico nem a correção aprendida.

O [ensaio de CPU em Unix](../../scripts/medir-cpu.py) concatena os quatro WAVs públicos do projeto, em sequência de 1 a 4 repetida cinco vezes, total de 101,4 segundos. Compara os executáveis em ordem anterior, atual, atual, anterior. Cada processo carrega e aquece o modelo e transcreve o mesmo arquivo inteiro em português, sem dicas. A medição soma CPU de usuário e sistema de cada processo filho e divide pelos minutos do WAV. O script só calcula a variação quando os textos coincidem. Use o executável anterior preparado conforme o ensaio 002.

```sh
cargo build --locked --release -p prosa-local --example avaliar
python3 scripts/medir-cpu.py --antes "$AVALIADOR_031" --depois target/release/examples/avaliar --modelo "$PROSA_TEST_MODEL"
```

[Resultados e hashes das duas rodadas](025-cpu.json). No Apple M2, Small Q8_0 e threads automáticas, as oito saídas tiveram o mesmo texto. Na primeira rodada, com compilações simultâneas, a média passou de 29,21 para 31,91 segundos de CPU por minuto de áudio, aumento de 9,22%. Na segunda, após o fim das compilações, a média passou de 28,63 para 28,43. Outros testes ainda estavam em execução. A variação entre rodadas supera o ganho da segunda. A amostra não comprova melhora sustentada nem isola o efeito da carga. O controle do medidor foi exercitado com saídas iguais, diferentes e vazias.

## Controles adicionais

- **Números.** No M2, teste Rust em modo de depuração, sem IA nem áudio. São 250 códigos com perda de zero inicial, 250 lotes com dígitos trocados, 250 valores com centavos invertidos e 250 datas com dia e mês trocados. Cada original tem um controle positivo com ponto final e uma mutação que deve ser recusada. Os mesmos 1.000 originais foram usados em Leve e Completa. Para repetir, execute `cargo test --locked -p prosa-core --test precisao_numerica`.
- **Silêncio.** No M2, [avaliador local](../../crates/prosa-local/examples/avaliar.rs) recompilado em modo de produção, português, CPU, Small Q8_0. Quatro WAVs mono com amostras PCM de 16 bits zeradas a 16 kHz e durações de 0,5, 2, 5 e 15 segundos. Repetir o lote duas vezes sem dicas e duas com `--palavras Prosa,Rust,Sarah,Omarchy`. O avaliador converte ausência de fala em texto vazio e encerra em outros erros.

A [instalação e reversão](024-pacotes.md), os ensaios físicos e a revisão manual de acessibilidade continuam separados da decisão de publicar. Os números das fases indicam a ordem planejada e não alteram a versão dos pacotes.
