# Evolução do Prosa

Plano de trabalho a partir da versão 0.3.1, em 28/12/2026. O objetivo é diminuir o tempo entre falar e obter o texto correto, preservando o controle sobre os dados. Os números de versão indicam a ordem proposta. Publicação e datas ficam para uma decisão separada.

**27 de 33 itens validados.** Continuam abertos os seis itens que ainda exigem testes com microfones (2.4 e 2.9), duas fontes reais no Mac (4.3), eco em sala (4.4), hardware e Windows (5.1) e o ciclo de instalação no Windows e com os pacotes finais (5.4).

- [x] O usuário concluiu os [sete cenários de uso pessoal da R16 no Omarchy](evidencias/035-r16.md#uso-pessoal-no-omarchy) sem perceber problemas. Esse roteiro cobre parte dos itens 2.4, 2.9, 4.4 e 5.1.

## Correções da [R17](evidencias/036-r17.md)

- [x] [Atualizar o Omarchy para a R17](evidencias/036-r17.md#atualização-local-no-omarchy) e conferir o executável em memória, a integridade dos bancos, os atalhos e a inicialização automática.

Os itens abaixo registram correções e testes automatizados. O aceite de cada plataforma continua na lista de 33 itens.

- [x] **2.4** Impedir que amostras inválidas sejam tratadas como silêncio no fim do ditado.
- [x] **2.9** Calcular o ritmo entre o primeiro e o último bloco de voz, incluindo pausas internas.
- [x] **4.3** Interromper a abertura da captura no Mac se a fonte for encerrada ou substituída.
- [x] **4.4** Reavaliar o eco quando o microfone voltar de silêncio digital e preservar o ajuste durante uma pausa conjunta.
- [x] **5.1** Separar o processo que mantém a cópia do usuário do serviço de inicialização do Prosa no Linux.
- [x] **5.4** Conferir os arquivos auxiliares dos bancos e detectar o Prosa aberto no ensaio do instalador Windows.

## Melhorias adicionais da [R16](evidencias/035-r16.md)

Estes quatro ajustes têm validação automatizada própria. O total de 33 itens segue os critérios originais, que incluem os ensaios físicos.

- [x] [Precisão em português](evidencias/035-precisao.md) — proteger porcentagens inteiras de 0 a 100 durante a revisão e restaurar a grafia de termos técnicos do dicionário em prosa revisada.
- [x] [Primeiro ditado](evidencias/035-inicio.md) — priorizar fala já em espera na abertura da CPU e medir o efeito com Small e Base.
- [x] [Filtro de eco](evidencias/035-eco.md) — atingir 6 dB nas cinco misturas pendentes em cada tamanho de bloco e verificar a voz local em um lote maior.
- [x] [Repetir](evidencias/035-r16.md#repetir-em-português) — investigar e corrigir o desempate numérico observado em CPU e GPU, conferindo a pontuação da frase completa.

## Entregas anteriores

A [validação da R15 no Omarchy](evidencias/034-omarchy.md) confirmou os 25 cenários funcionais no Arch, o ciclo de instalação e reversão em contêiner e o motor em CPU e nas GPUs Intel e NVIDIA. Os testes usaram áudio de referência e uma sessão gráfica isolada. Os seis itens acima permanecem abertos.

A [R15](evidencias/033-revisao.md) protege códigos curtos e porcentagens durante a revisão, mede a grafia exata dos termos e elimina um cálculo repetido no motor local. O ensaio no Mac usou áudios de teste já disponíveis.

A [R14](evidencias/032-windows.md) inclui a comparação da CPU com cada GPU e os instaladores 0.3.0 e 0.3.1 para o Windows Sandbox. O medidor recusa resultados quando o motor muda de dispositivo. Os itens 5.1 e 5.4 ainda dependem de execução nativa.

A [R13](evidencias/031-colagem.md) interrompe a colagem no Mac quando detecta outra cópia ou um formato ilegível. No Arch ARM, a troca manual e a reversão entre duas compilações preservaram os seis arquivos de teste do perfil.

A [R12](evidencias/030-ganho.md) protege as prévias contra mudanças bruscas de volume. Quando o reforço saturaria a voz, a leitura final usa o áudio original. O ensaio com 21 arquivos mede o efeito sobre o texto e o tempo adicional.

A [R11](evidencias/029-windows.md) inclui uma compilação de teste do Prosa para Windows x64, revisão da colagem e verificação de seis arquivos de perfil durante a atualização simulada. O [comparador de microfones](evidencias/ensaio-microfones.md) distingue um corte realmente menor de dois recortes iguais.

A [R10](evidencias/028-cancelamento.md) corrige o tratamento de falhas após cancelamentos e conclui a última fala aceita ao desligar o microfone. Os controles com áudio sintético deixam em aberto a confirmação em ambiente real.

Marcar uma tarefa depois de verificar seu comportamento e registrar a evidência. Uma fase termina quando todos os seus itens estão marcados. Detalhar a especificação de cada entrega antes de começá-la.

[Resumo das entregas 3.3 a 5.5 e validação integrada](evidencias/fases-3-a-5.md) · [Metas medidas e pendências do piloto](evidencias/025-metas.md)

## Premissas

| Decisão | Motivo |
| --- | --- |
| Preservar o modo literal e o limite de palavras sem IA | Quem escolheu transcrição direta continua recebendo o bruto. |
| Usar o aplicativo de destino localmente e respeitar os ajustes de aprendizado e retenção | O dicionário deve funcionar sem enviar novos dados a provedores. |
| Fazer a validação de texto no aparelho | Não acrescentar uma chamada de IA a cada ditado. |
| Manter comandos, perfis pessoais, memórias e integrações sob controle do usuário | Evitar alterações, capturas e envios involuntários. |
| Usar dados de teste públicos ou autorizados | Nenhuma telemetria ou coleção de ditados pessoais por padrão. |

## Fase 1 · Precisão do ditado · 0.4.0

[Especificação 001](../specs/001-precisao.md) · [Resultados dos testes e comparação de áudio](evidencias/001-precisao.md). A memória, a validação da revisão e o motor local podem avançar em paralelo. A integração e os testes conjuntos vêm depois.

- [x] 1.1 Priorizar termos relevantes para o aplicativo, a frequência de correções e o assunto, respeitando o espaço disponível no modelo.
- [x] 1.2 Aprender pares de grafia por aplicativo, tratar conflitos e permitir desfazer ou excluir o aprendizado no dicionário.
- [x] 1.3 Conferir nomes conhecidos, códigos, zeros, números, valores e datas antes de entregar o texto revisado. Preservar o original quando a revisão for insegura.
- [x] 1.4 Usar a confiança local para direcionar a releitura aos trechos duvidosos, sem repetir o ditado inteiro.
- [x] 1.5 Validar os caminhos ao vivo e Repetir, os modos sem revisão e a desativação do aprendizado. Rodar testes com voz real e registrar limites.
- [x] 1.6 Medir a precisão com diferentes sotaques, ruído, frases curtas, termos técnicos e nomes próximos. Comparar com a versão anterior nos mesmos áudios.

[Comparação ampliada da etapa 1.6](evidencias/002-avaliacao.md) · [Critérios verificados](../specs/002-avaliacao.md). As 420 transcrições incluíram 20 falantes com sotaque autodeclarado, quatro vozes do projeto e frases sintéticas. Os 210 pares tiveram texto idêntico nas duas versões. A fase de implementação e o ensaio estão concluídos. As metas do piloto ainda precisam de comprovação.

## Fase 2 · Desempenho e diagnóstico · 0.5.0

[Resumo de causa e efeito, testes e limitações](evidencias/fase-2.md). **7 de 9 itens validados.** A implementação cobre os nove itens. Após o teste de uso no Omarchy, faltam as comparações controladas de captura e perfil por dispositivo. [Roteiro de microfones](evidencias/ensaio-microfones.md) · [Resultados do modelo Preciso](evidencias/preciso.md).

- [x] 2.1 Exibir tempos locais de abertura do microfone, transcrição, revisão, colagem e total, incluindo mediana e percentil 95.
- [x] 2.2 Mostrar RAM, VRAM quando disponível, GPU efetivamente usada, sinal do microfone e frequência de correções. Permitir apagar os dados.
- [x] 2.3 Reaproveitar consultas e tokens do dicionário. Testar invalidação após editar, importar, trocar de app ou modelo e excluir.
- [ ] 2.4 Adaptar a espera de 150 ms ao fim da fala. A [reprodução com voz real](evidencias/005-captura.md) passou. No Omarchy, o usuário não relatou cortes. Falta comparar o fim da fala com a espera fixa de 150 ms no Linux, macOS e Windows.
- [x] 2.5 Calibrar CPU, GPU, modelos instalados e número de threads. Mostrar a recomendação e permitir escolha manual.
- [x] 2.6 Criar perfis Rápido, Equilibrado e Máxima precisão com orçamento de tempo para a leitura inicial e a segunda leitura.
- [x] 2.7 Dispensar revisões redundantes por opção do usuário. Testar a preservação das regras de estilo e formatação.
- [x] 2.8 Adaptar a permanência do modelo na memória ao uso e à memória livre. Respeitar configurações manuais e cancelamento.
- [ ] 2.9 Adaptar pausas, ganho e ritmo por perfil de voz opcional, com redefinição. A [simulação de duas entradas](evidencias/007-preferencias.md) passou. Falta comparar o ganho com e sem reforço e conferir a separação e a redefinição dos perfis ao alternar microfones físicos.

## Fase 3 · Produtividade e personalização · 0.6.0

**6 de 6 itens validados em testes.** O teste de colagem em editores reais está na matriz de 5.1. [Especificação do modo desenvolvedor](../specs/008-desenvolvedor.md) · [Resultados e limites do ensaio de voz](evidencias/008-desenvolvedor.md). Usa o dicionário e a confiança da fase 1. As funções de edição, vocabulário e atalhos podem ser desenvolvidas separadamente.

- [x] 3.1 Oferecer modo desenvolvedor com camelCase, snake_case, PascalCase, caminhos, URLs, símbolos e bibliotecas.
- [x] 3.2 Extrair vocabulário de uma pasta autorizada com prévia, filtros, confirmação e remoção. [Especificação 009](../specs/009-vocabulario.md) · [Testes de privacidade, volume e voz](evidencias/009-vocabulario.md).
- [x] 3.3 Oferecer pacotes opcionais de vocabulário para tecnologia, medicina, direito e engenharia. Permitir desinstalar sem perder termos pessoais. [Critérios](../specs/010-pacotes.md) · [Evidências](evidencias/010-pacotes.md).
- [x] 3.4 Criar comandos explícitos para apagar, substituir, criar lista, abrir parágrafo e desfazer. Garantir que falas comuns permaneçam texto. [Critérios](../specs/011-edicao.md) · [Evidências](evidencias/011-edicao.md).
- [x] 3.5 Criar atalhos de texto locais para assinatura, endereço, respostas e links. Tratar colisões e impedir execução em terminais. [Critérios](../specs/012-atalhos.md) · [Evidências](evidencias/012-atalhos.md).
- [x] 3.6 Destacar palavras incertas e oferecer alternativas e aprendizado com um clique. Testar teclado, acessibilidade e desfazer. [Critérios](../specs/013-incertas.md) · [Evidências](evidencias/013-incertas.md).

## Fase 4 · Assistente · 0.7.0

**5 de 7 itens validados.** Os sete têm implementação e testes automatizados. Faltam o ensaio de isolamento de aplicativos no Mac e a comparação controlada das saídas de áudio. O agrupamento de vozes permanece experimental.

- [x] 4.1 Combinar busca textual e semântica local. Medir acerto das fontes em perguntas com sinônimos e sem resposta. [Critérios](../specs/014-busca.md) · [Evidências](evidencias/014-busca.md).
- [x] 4.2 Vincular cada afirmação a trechos verificáveis e indicar quando fontes faltam ou divergem. [Critérios](../specs/015-fontes.md) · [Evidências](evidencias/015-fontes.md).
- [ ] 4.3 Capturar somente o aplicativo escolhido nos sistemas compatíveis, informando os limites da plataforma. Isolamento implementado no macOS 13+. Passaram 23 controles do detector e sete de abertura e encerramento simulados. A ponte de áudio detectou cinco alterações defeituosas no ensaio simulado. Falta rodar as duas fontes reais. [Critérios](../specs/016-captura-app.md) · [Evidências](evidencias/016-captura-app.md).
- [ ] 4.4 Cancelar eco com alto-falantes e testar conversas simultâneas sem omitir a voz local. A [R8](evidencias/017-eco-r8.md) reduziu o tempo de CPU do filtro em 73,3% no Omarchy e 79,7% no M2. Na [R16](evidencias/035-eco.md), as 36 misturas do lote de referência atingiram 6 dB de redução do erro em ambos os tamanhos de bloco. No lote ampliado de vinte vozes, parte das misturas ficou abaixo da meta. O usuário não relatou problemas de eco no Omarchy. Falta o [ensaio comparativo em sala](evidencias/017-eco-r8.md#roteiro-de-sala-para-fechar-o-item-44). [Critérios](../specs/017-eco.md) · [Evidências](evidencias/017-eco.md).
- [x] 4.5 Validar o agrupamento experimental de vozes e a correção manual de rótulos. Medir confusões e melhorar a separação em falas sobrepostas. [Critérios](../specs/018-vozes.md) · [Evidências](evidencias/018-vozes.md).
- [x] 4.6 Ampliar a consulta atual a até quatro sessões selecionadas com memória opcional por projeto, expiração e exclusão. Relacionar decisões contraditórias às falas originais. [Critérios](../specs/019-memoria.md) · [Evidências](evidencias/019-memoria.md).
- [x] 4.7 Conferir a extração de tarefas no resumo e ligar responsáveis e prazos confirmados às falas de origem. Mostrar prévia e exigir confirmação antes de criar tarefas externas. [Critérios](../specs/020-tarefas.md) · [Evidências](evidencias/020-tarefas.md).

## Fase 5 · Estabilidade e lançamento · 1.0.0

**3 de 5 itens validados.** A [matriz por sistema](evidencias/021-plataformas.md) distingue execução nativa, simulação, compilação cruzada e pendências. Consulte também as [notas de desenvolvimento](novidades/em-desenvolvimento.md).

- [ ] 5.1 Verificar Linux, macOS e Windows em hardware real, com CPU, GPUs disponíveis, microfones, atalhos, foco e colagem. Metal no Mac e Vulkan nas duas GPUs do Omarchy medidos. No Omarchy nativo, o [pacote corrigido](evidencias/021-interrupcao.md) passou em 19/19 casos com editor, áudio e teclado virtuais. Com a [R4 na RTX](evidencias/025-wayland.md#omarchy-com-rtx), o Preciso entregou 114 de 117 ditados no GTK com p95 de 269,02 ms. O Writer passou em sessão isolada. A [R9](evidencias/026-primeiro-ditado.md) prioriza o primeiro ditado durante a abertura na CPU e passou nos 19 testes virtuais do Omarchy e nos 29 casos simultâneos emulados. Os [ensaios dos editores](evidencias/027-editores.md) cobriram o Writer, campos de senha no GTK 4 e controles nativos do Mac. O [aplicativo e o editor do Windows](evidencias/029-windows.md) foram compilados no Mac. O usuário validou o ditado e a colagem na sessão pessoal do Omarchy. Faltam os demais cenários de hardware e foco e a execução nativa no Windows. [Critérios](../specs/021-plataformas.md) · [Evidências](evidencias/021-plataformas.md).
- [x] 5.2 Testar carga contínua, falta de rede, cancelamento, retomada, limpeza de dados, migração e recuperação de falhas. [Critérios](../specs/022-estabilidade.md) · [Evidências](evidencias/022-estabilidade.md).
- [x] 5.3 Revisar acessibilidade, temas, português, inglês e espanhol. Sincronizar documentação, instalação e notas da versão. [Critérios](../specs/023-interface.md) · [Evidências](evidencias/023-interface.md).
- [ ] 5.4 Testar instalação limpa, atualização e reversão dos pacotes. Registrar limitações por plataforma. Ciclos com as distribuições 0.3.0 e 0.3.1 e com as compilações locais para Mac e [Arch x86_64 emulado](evidencias/024-arch-local.md). [NSIS conferidos](evidencias/024-windows.md) e [48 casos recusados na simulação da R17](evidencias/036-r17.md#instaladores-do-windows). Falta executar no Windows e validar os pacotes finais da nova versão. [Critérios](../specs/024-pacotes.md) · [Evidências](evidencias/024-pacotes.md).
- [x] 5.5 Consolidar as evidências das metas e separar a decisão de publicar da validação técnica. O p95 atingiu a meta no ensaio isolado da R4 com RTX. O Preciso reconheceu [960 de 1.000 códigos sintéticos na R6](evidencias/025-releitura.md) no formato esperado. A meta de 995 continua pendente. [Critérios](../specs/025-metas.md) · [Evidências](evidencias/025-metas.md).

## Como medir o resultado

Metas propostas para o piloto. Registrar máquina, sistema, modelo, versão, parâmetros, tamanho da amostra e resultados de cada rodada. Comparar builds de produção na mesma máquina com os mesmos áudios e distinguir a primeira execução das demais.

| Indicador | Alvo | Como conferir |
| --- | --- | --- |
| Tempo do ditado curto local | p95 até 300 ms | Pelo menos 100 falas de até 5 s, modelo aquecido, sem IA, da solicitação de parada à colagem observada. |
| Erros por palavra | Redução relativa de 25% | Comparar substituições, omissões e inserções por palavra de referência com a 0.3.1. Separar bruto e revisado. |
| Códigos e números | Preservar pelo menos 99,5% | Conferir dígitos, ordem, zeros e significado em pelo menos 1.000 ocorrências anotadas. |
| Termos personalizados | Acertar pelo menos 95% | Conferir grafia em contexto e medir também inserções indevidas em frases sem os termos. |
| CPU em falas longas | Redução relativa de 20% | Segundos de CPU por minuto de áudio, mesma carga e modelo, sem piorar a precisão. |
| Silêncio digital | Zero texto inventado | Repetir amostras de silêncio com e sem dicionário. Avaliar ruído em separado. |

## Conclusão de cada entrega

Copiar esta lista para o registro de cada entrega. Um teste unitário aprovado não comprova uma meta de desempenho.

- [ ] Definir um resultado observável para cada requisito, com exemplo de sucesso, erro e limite.
- [ ] Demonstrar que os testes detectam o defeito que pretendem evitar. Corrigir as falhas e executar novamente.
- [ ] Verificar migração e recuperação em dados temporários quando houver mudanças de armazenamento.
- [ ] Executar a suíte de regressão, as verificações estáticas e a compilação. Identificar casos ignorados.
- [ ] Testar os fluxos afetados com áudio, interface e hardware aplicáveis. Registrar as condições e os limites.
- [ ] Solicitar verificação independente, resolver os achados e vincular as evidências ao checklist.
- [ ] Atualizar documentação, traduções e restrições conhecidas antes de fechar a entrega.
