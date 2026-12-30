# Diagnóstico local · 2.1 e 2.2

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios](../../specs/003-diagnostico.md) · [Contrato](../CONTRATOS.md)

Em 28/12/2026, no Apple M2 com macOS 26.5.2, os testes de distribuição em ordem inversa de 1 a 20 ms devolveram 10,5 ms de mediana e 19 ms no p95. A revisão com IA teve só dez amostras. A janela descartou os registros excedentes e as respectivas observações. Limpar invalidou uma coleta em curso, uma edição atrasada e respostas antigas da interface.

A coleta nasce no ditado ao vivo. Somente o retorno de colagem bem-sucedida registra os tempos. Os testes cobrem cartão, erro, cancelamento e modos excluídos. Repetir não cria a coleta. O total começa no pedido de parada e termina no retorno da colagem. A medição não comprova o tempo que o aplicativo de destino leva para desenhar o texto. O sinal usa a raiz da média dos quadrados do áudio recebido antes do reforço.

A frequência de correção é a fração de campos observados com pelo menos uma correção reconhecida. Só há observação com o aprendizado habilitado e com leitura estável do campo. Uma palavra já presente também conta. O teste de grafia diferencia texto inalterado, primeira inclusão e correção repetida. O cálculo de diferenças é compartilhado pelo diagnóstico e pelo dicionário.

- Conferimos RAM do processo no macOS. O teste de GPU exclui memória unificada, processador e placa indisponível. Só aparece a capacidade dedicada conhecida. As rotinas Windows de leitura de memória passaram por compilação isolada para x86_64-pc-windows-msvc. Ainda não houve execução nativa em Windows ou Linux.
- Os fluxos Chromium com ponte simulada conferem dados, limpeza, ausência de histórico e leituras atrasadas. A inspeção de 12 telas de diagnóstico nos três idiomas apontou zero problemas automáticos de acessibilidade, console, rede ou rolagem.
- A janela em memória guarda números e indicadores. Não há gravação do diagnóstico, telemetria ou alteração no esquema do histórico. A janela principal é a única com permissão para ler e apagar as medições.

Para reproduzir, execute os comandos da especificação e filtre também por `diagnostic` nos testes de prosa. As distribuições usam tempos conhecidos, sem alegar que a meta de p95 foi atingida.

Na segunda rodada, o relógio do teste passou a fixar 11 ms na abertura, 20 ms na transcrição, início da colagem 41 ms após a parada e retorno aos 48 ms. O teste exige 7 ms de colagem e 48 ms de espera total separadamente.
