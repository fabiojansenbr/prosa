# Fim da captura e ganho · 2.4

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios](../../specs/005-captura.md)

Em 28/12/2026, no macOS com Apple M2, os testes reproduziram blocos temporizados e arquivos reais do projeto. A captura exige pelo menos 200 ms de silêncio recente, pico inferior a 0,001, blocos regulares, variação de até 8 ms e latência informada de até 20 ms para considerar a espera menor. A margem curta cobre pelo menos dois intervalos e 50 ms. Atrasos, perdas ou retorno da fala preservam a proteção.

- Em fala3.wav, soltar aos 3.850 ms com entrega atrasada preservou as 64.000 amostras até 4.000 ms. Em fala4.wav, soltar aos 3.800 ms já em silêncio preservou as 62.400 amostras até 3.900 ms. As asserções conferem o áudio, além do instante de corte.
- Antes da implementação, dois testes de encurtamento falharam. Depois, 18 testes de captura passaram. Também há cobertura de tranco, atraso do dispositivo compensado uma vez, perda, fala tardia e dados insuficientes.
- Os dez testes de áudio passaram. `single_measurement_preserves_trim_gain_and_wav` compara a análise conjunta com o cálculo anterior em voz normal, voz baixa, ruído e silêncio. Confere as amostras, o ganho e os bytes do WAV.

```sh
cargo test --locked -p prosa --bin prosa capture::
cargo test --locked -p prosa-core --lib audio::
```

**Comparação física pendente.** O [teste de uso da R16 no Omarchy](035-r16.md#uso-pessoal-no-omarchy) não revelou cortes perceptíveis ao usuário. Em macOS, Linux e Windows, gravar as mesmas frases soltando o atalho na última sílaba e após silêncio, incluir blocos atrasados, comparar a última palavra e o fim do WAV com a margem anterior de 150 ms. Qualquer corte mantém o item aberto.
