# R15 · Testes autônomos no Omarchy

[Plano](../PRD-evolucao-do-prosa.md) · [Entrega no Mac](033-revisao.md) · [Matriz por plataforma](021-plataformas.md)

Em 29/12/2026, repetimos no Omarchy os ensaios que dispensam a presença de quem usa o computador. As entradas vieram de WAVs públicos e de sinais sintéticos. Esta execução não exige ditado ao vivo nem permissão para gravar o ambiente.

## Preparação

O primeiro envio do código foi interrompido. O arquivo incompleto foi descartado como fonte de compilação. Para reaproveitar a R9, separamos 110 arquivos novos ou alterados e um manifesto de toda a R15. A remontagem no Mac reproduziu os 1.437 arquivos da distribuição, inclusive as permissões. O subconjunto enviado para o teste isolado de eco foi conferido contra a mesma versão.

| Arquivo | SHA-256 |
| --- | --- |
| Fontes da R15 | `4cc2fb71a258afe32f13ce692707f38849ecca4bfa0dec35604eb29ea887fe85` |
| Diferenças e manifesto | `fb95dadadd39e627503b1e365d77b5fe5e55fe6cfd197ff3978420fba4224126` |
| Subconjunto de eco e gravações | `42a1385dc97626b47637fe8d1e8112986ec378b5fddfe1a03207ded68899c836` |

## Áudio e fim de fala

- [x] **Eco e ganho** — 14 testes de eco e 4 de ganho passaram com os módulos de produção. Uma resposta local de 250 ms chegou à janela da reunião no ensaio com voz sobreposta.
- [x] **Segmentação e janela** — 6 testes do segmentador e 8 da janela passaram. O último processou 7.200 blocos de um segundo em memória. É uma simulação acelerada de duas horas.
- [x] **Fim de fala** — 8 testes adicionais de pausa e fechamento passaram com adaptadores de áudio mono a 16 kHz. Esse ensaio não inclui o atraso de um microfone físico.

Os dois primeiros grupos totalizam 32 testes. A primeira tentativa isolada dependia de um adaptador e excluía o teste da resposta curta. Repetimos os testes com os módulos de produção de [eco](../../crates/prosa/src/assistant/echo.rs), [ganho](../../crates/prosa/src/capture/gain.rs), [segmentação](../../crates/prosa-local/src/segment.rs) e [janela](../../crates/prosa-local/src/window.rs). As contagens acima evitam somar duas vezes os mesmos casos.

### Qualidade do filtro de eco

O [medidor](../../scripts/medir-eco.py) processou os quatro WAVs públicos em pares com dois tamanhos de bloco. No Omarchy foram 16 rodadas com duas compilações da mesma fonte. A saída PCM f32 em ordem little-endian teve SHA-256 `555b8fd60ce19b2b926a9eab7ec62392ff7eac5e90faf54468c8d144fd0ace3a`. Esse valor coincide com a conferência atual no Mac e com a [referência da R8](017-eco-r8.json).

| Bloco | Pares sem eco preservados | Misturas que reduziram o erro em pelo menos 6 dB |
| --- | ---: | ---: |
| 320 amostras | 12 de 12 | 31 de 36 |
| 800 amostras | 12 de 12 | 31 de 36 |

As 16 rodadas repetem as mesmas entradas para verificar a estabilidade. Cinco misturas por tamanho de bloco ficaram abaixo do limite de 6 dB. Essa limitação já aparecia na [R8](017-eco-r8.md). A reprodução na raiz do projeto usa o comando abaixo.

```sh
python3 -B scripts/medir-eco.py crates/prosa/src/assistant/echo.rs
```

## Aviso anterior do Xvfb

Na R9, o registro de execução de `xvfb-run` para testar a seleção de texto no GTK mostra que o Xvfb abortou e gerou um despejo de memória. O comando terminou às 00h44min32s de 29/12/2026, no fuso UTC−3. O aviso do sistema registrou o encerramento às 00h44min29s. O ensaio seguinte usou Sway sem tela física, com Xwayland desabilitado. A consulta de metadados do sistema confirmou que o PID 960652 no computador correspondia ao PID 13 no ambiente isolado, o mesmo processo identificado no log do teste GTK da R9. O diretório de trabalho era o da compilação do Prosa. O processo que falhou era o servidor gráfico virtual auxiliar. A causa interna do aborto não foi determinada.

## Pacote Arch x86_64 e edição

O Omarchy conferiu os 1.437 arquivos por SHA-256 e modo. O pacote de desenvolvimento tem 17.807.497 bytes e SHA-256 `f82e3e019729ca62fdf1ebfed48958ec6b8177412ad2b22dea895c72b6fc8669`. O aplicativo e a CLI identificaram a versão interna 0.3.1.

O [ensaio de ponta a ponta](../../scripts/e2e-linux/README.md) usou contêineres descartáveis, Sway sem tela, Xwayland desabilitado, PipeWire isolado e gravações de teste. Os atalhos e as colagens ocorreram dentro da sessão de teste.

| Etapa | Casos aprovados |
| --- | ---: |
| Comandos, edição, atalhos e foco | 7 de 7 |
| Retomada da captura após interrupção | 1 de 1 |
| Proteção de campos | 4 de 4 |
| Fluxos essenciais de colagem e áudio | 11 de 11 |
| Bandeja | 2 de 2 |

Foram 25 de 25. A regressão de interrupção retomou a espera na mesma thread e com o mesmo descritor. A colagem funcionou em GTK e no terminal `foot`. O agente não encontrou novos despejos de memória na rodada e encerrou os contêineres. No Mac, passaram os 23 testes Python dos roteiros Linux e os 3 da avaliação de eco.

A aprovação funcional cobre a entrega do resultado ao destino esperado. Nos casos de reconhecimento medidos pelo roteiro, a taxa de erro por palavra variou entre 11,1% e 44,4%. Esse intervalo por caso não representa uma média de precisão do usuário.

## Instalação e reversão

- [x] Instalar a R15 em contêiner Arch x86_64 descartável, remover e reinstalar.
- [x] Conferir o inventário de 16 arquivos e as 34 entradas registradas pelo pacman.
- [x] Substituir a R9 pela R15 via pacman e retornar à R9. As três amostras de perfil, configuração, banco de dados e atalhos, permaneceram idênticas byte a byte.
- [x] Confirmar a recusa de arquivo trocado após a verificação e de tentativa de instalar a mesma versão pelo instalador.
- [x] Remover o contêiner e conferir a ausência de novo despejo de memória relacionado ao ensaio.

As duas compilações declaram `0.3.1-1`. A comprovação da troca foi feita pelos hashes dos aplicativos. Esse ciclo manual deixa em aberto a atualização automática entre versões distintas e a validação dos pacotes finais.

| Artefato | SHA-256 |
| --- | --- |
| Pacote Arch R9 | `2e0ed4112c524234c2a211219322f4b9604e1b54e6ab28a09a87f4df2b19d481` |
| Aplicativo R9 | `24ae1678d348706bcce27867c37146ae2fc6f0e79f43a84e371b49ec82d697f7` |
| Aplicativo R15 | `9bb4978561bdd2714c873e7ef02a764eae8d351dc88a7df304e4469c3cf61377` |
| CLI de ambas as compilações | `3a7a3ddbd9dd1728fba3f2ea2a2497d81d476ef237ae0393b46f3cd146806f6d` |

## Motor local

A compilação nativa usou Small Q8_0, SHA-256 `49c8fb02b65e6049d5fa6c04f81f53b867b5ec9540406812c643f177317f779f`. O executável de avaliação tem SHA-256 `6b17d3af9fe1375d811f55bcc5ee9498afcc48325858b9463dfbc0baa3d8dcfc`.

- [x] Passaram 61 testes padrão do motor, 16 de proteção de dados e precisão numérica, 9 execuções com modelo (três por dispositivo), uma de perfis, uma do primeiro ditado e uma de detecção de idioma. As 89 execuções incluem verificações que também aparecem nos ensaios isolados de áudio.
- [x] O teste de detecção de idioma passou em 2,29 s. A consulta final aos registros do sistema não encontrou novos despejos de memória relacionados aos testes.
- [x] O teste de perfis excedeu o prazo durante uma compilação concorrente. Passou em 18,79 s na repetição isolada. O primeiro ditado em CPU terminou em 4,41 s desde o início da abertura e coincidiu com o segundo.
- [x] Foram 36 leituras com o dispositivo confirmado. Cada combinação de dispositivo e modo usou quatro WAVs públicos, um silêncio e uma repetição da primeira frase. As seis leituras de silêncio ficaram vazias. A repetição de cada frase coincidiu com a primeira leitura no mesmo modo e dispositivo.

| Dispositivo confirmado | Ditado normal | Repetir |
| --- | ---: | ---: |
| CPU | 440,09 ms | 2.188,86 ms |
| Intel Graphics ARL via Vulkan | 446,75 ms | 1.500,05 ms |
| GeForce RTX 5070 Laptop via Vulkan | 54,93 ms | 59,22 ms |

As medianas consideram somente os quatro WAVs de fala em cada modo no [avaliador](../../crates/prosa-local/examples/avaliar.rs), com o modelo aquecido. Os tempos não incluem abertura, captura, revisão ou colagem. A amostra é pequena e não estabelece o p95 de uso cotidiano. As transcrições normais coincidiram entre dispositivos. No modo Repetir, a primeira frase veio com “quatro” e ponto final na CPU e “4” e interrogação nas duas GPUs.

## Limites do checklist

Os itens 2.4 e 2.9 ainda exigem microfones físicos. O item 4.3 depende de duas fontes reais no Mac e o 4.4, de fala e eco em sala. Os itens 5.1 e 5.4 continuam abertos pelos testes de uso físico, Windows e pacotes finais. O ensaio do Omarchy não alterou a instalação pessoal do Prosa.
