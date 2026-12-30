---
status: done
depends: [001, 004, 009]
---

# 022 — Estabilidade do núcleo

Item [5.2 do plano](../docs/PRD-evolucao-do-prosa.md). A rodada usa apenas arquivos de teste, diretórios temporários e servidores em 127.0.0.1. Não depende de credenciais, modelos instalados, microfone, interface ou acesso à internet.

## Critérios de aceite

- **AC-022-01 · Carga contínua.** Alimentar a janela com duas horas de sinal simulado, conferindo cortes e o limite interno de amostras. Repetir um WAV do projeto em blocos, com prévias e pausas, e gravar o resultado de cada ciclo no histórico. Conferir contagens, busca, duração, tamanho da janela e descarte por retenção. Executar em série com orçamento de CPU, descritores e tempo de parede.
- **AC-022-02 · Rede e retomada.** Interromper a conexão local durante a transcrição. O erro precisa ser de rede e o WAV deve permanecer disponível no histórico após reabrir o banco. Repetir com resposta válida, conferir o áudio recebido e atualizar o mesmo item uma única vez nas estatísticas. Validar também indisponibilidade, tempo esgotado e recuperação de download parcial com e sem suporte a intervalos.
- **AC-022-03 · Cancelamento.** Descartar captura e processamento, interromper um pedido pendente e iniciar outro com sucesso. A resposta atrasada não pode virar resultado do novo pedido. Cancelar download com servidor parado preservando o fragmento.
- **AC-022-04 · Limpeza.** Conferir o limite exato da retenção, áudio compartilhado por caminhos relativos, absolutos e com `./`, gravação com retenção desativada e limpeza repetida. Verificar remoção do texto no SQLite e no WAL sem leitores concorrentes, preservação de contagens anônimas e de arquivos fora da pasta de áudio. Ao falhar o segundo DELETE ou o COMMIT, manter todas as linhas e os WAVs do lote. Diante de um caminho de áudio inválido, preservar a linha correspondente, excluir as demais e permitir nova tentativa sem depender de permissões do usuário.
- **AC-022-05 · Migração.** Criar uma base da versão 0.3.1 (esquema 4) com registros. Forçar falha depois de uma alteração de esquema e verificar reversão integral. Remover o obstáculo e conferir os dados e a versão após duas aberturas. Rejeitar uma base futura em modo DELETE sem mudar bytes, permissões ou modo de diário e sem criar a pasta de áudio. Descobrir o esquema atual em um banco novo.
- **AC-022-06 · Recuperação.** Simular encerramento de um processo com transação pendente em WAL. Isolar o subprocesso mesmo com a variável `PROSA_TEST_CRASH_022` herdada. Preservar somente os dados confirmados, verificar a integridade e voltar a gravar. Cobrir falha na limpeza e arquivos de modelo danificados. Simular queda com WAVs renomeados antes e depois do COMMIT. A reabertura deve restaurar ou descartar somente arquivos identificados pelo próprio banco. Preservar arquivos alheios, recusar links e destinos ocupados e permitir nova tentativa.

## Checklist

- [x] Executar os cenários e registrar controles que detectam falhas.
- [x] Conferir migração e recuperação em dados temporários.
- [x] Registrar ambiente, amostra, limites, comandos e casos excluídos.
- [x] Integrar a regressão geral e a revisão independente da entrega.

[Registro da rodada](../docs/evidencias/022-estabilidade.md)
