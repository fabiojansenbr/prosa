# 5.2 · Estabilidade do núcleo

[Plano](../PRD-evolucao-do-prosa.md) · [Critérios de aceite](../../specs/022-estabilidade.md) · [Testes de integração](../../crates/prosa-core/tests/estabilidade.rs) · [Seleção executável](../../scripts/estabilidade.py)

## Resultado no macOS em 28/12/2026

**29 testes aprovados após a revisão**, sem falhas nem casos ignorados na seleção de `python3 scripts/estabilidade.py --core`. A compilação levou 33,29 s com a espera pelo diretório de artefatos. Os 11 testes de integração levaram 15,34 s e os 18 testes da biblioteca levaram 0,74 s. A rodada confirmou a migração 4 → 8, a recuperação nas duas janelas de interrupção, a proteção de referências equivalentes e as mesmas contagens nos 600 ciclos. A formatação Rust e a verificação de espaços passaram.

A revisão final concentrou-se em `prosa-core`. Os nove testes de `prosa-local` foram executados nas rodadas anteriores. A regressão geral pertence à validação conjunta.

### Rodadas anteriores à revisão

Na seleção original, 23 testes passaram, sem falhas ou casos ignorados. O comando único confirmou os cinco testes novos e os 18 existentes, incluindo as duas cargas optativas. Os resultados da primeira rodada por grupos usaram os binários disponíveis das bibliotecas e uma compilação nova do alvo de integração. O comando único recompilou os três alvos juntos e reproduziu as contagens.

A compilação inicial do alvo de integração levou 4 min 59 s e a do comando único levou 1 min 56 s. Esses tempos incluem a espera pelo diretório compartilhado de artefatos. A tabela registra apenas os tempos do executor Rust, com outras compilações na máquina.

| Grupo | Aprovados por rodada | Primeira execução | Comando único |
| --- | ---: | ---: | ---: |
| Integração `estabilidade` | 5 | 19,69 s | 16,23 s |
| Biblioteca `prosa-core` | 9 | 0,63 s | 0,62 s |
| Biblioteca `prosa-local` | 9 | 95,56 s | 41,72 s |

Na execução isolada dos cinco testes novos, o Python mediu 16,82 s de CPU em modo usuário e 0,22 s em modo sistema. O pico residente dos processos filhos foi de 18,25 MiB (19.136.512 bytes). A medição usou `resource.getrusage(resource.RUSAGE_CHILDREN)` em um processo Python novo que chamou apenas a seleção e a execução do binário de integração já compilado. Não inclui o Cargo.

## Achados da revisão e controles negativos

- **Exclusão interrompida.** Antes da correção, um gatilho `BEFORE DELETE` com `RAISE(ABORT)` na segunda linha devolveu o histórico ao estado inicial, mas o teste não encontrou `segundo.wav`. Agora o [armazenamento](../../crates/prosa-core/src/store.rs) move cada WAV sem outras referências para um nome temporário na própria pasta de áudio e só o descarta após o COMMIT. Se o SQL falha, a reversão devolve os arquivos aos nomes originais. O novo teste compara os três arquivos byte a byte e todas as linhas. Também injeta uma violação de chave estrangeira adiada até o COMMIT e repete a limpeza depois de retirar o impedimento.
- **Falha de arquivo.** Antes, o teste pulava as verificações quando o usuário conseguia gravar em uma pasta sem permissão de escrita. Agora um arquivo comum ocupa o lugar da pasta de um WAV. O erro reverte apenas a exclusão daquela linha mediante um ponto de salvamento do SQLite. A outra linha e seu áudio devem sair. Corrigido o caminho, é possível excluir a linha restante. O teste não depende de privilégios nem de regras de permissão Unix.
- **Base futura.** O teste falhou antes da correção porque o diário passou de `DELETE` para `WAL`, a permissão de `0640` para `0600`, os bytes mudaram e surgiu a pasta `audio`. O Prosa passou a consultar a versão em modo somente leitura antes de iniciar a preparação. Confere a versão novamente na transação de migração, com trava de escrita.
- **Subprocesso.** A execução direta anterior com `PROSA_TEST_CRASH_022=1` herdada saiu com código 73 e criou `falha.db`, WAL, SHM e pasta de áudio no diretório de trabalho do teste. A reprodução ocorreu em diretório descartável. Agora um segundo filtro exato passado pelo processo pai identifica o filho. O script injeta a variável antiga e verifica que o banco de falha não aparece na raiz da execução.

### Reabertura após interrupção da exclusão

A migração 8 cria `pending_audio`. O diário guarda apenas o ID da linha e 16 bytes aleatórios gerados pelo SQLite. O nome temporário usa esse identificador em hexadecimal. A reserva é confirmada antes de mover os áudios. A recuperação usa uma transação de escrita imediata e consulta apenas o diário do banco aberto. Não percorre as gravações nem apaga arquivos só por seguirem o padrão de nomes.

O ensaio reproduz os estados intermediários em uma base temporária. Um subprocesso reserva e renomeia dois WAVs e sai com código 73 antes ou depois do COMMIT. Antes, o SQLite reverte as exclusões e o Prosa restaura os arquivos nos caminhos das linhas originais. Depois, as linhas estão ausentes e o Prosa descarta os arquivos reservados. A segunda abertura mantém os resultados, o diário fica vazio, um arquivo de controle com nome semelhante permanece e outro banco que compartilha a pasta não interfere.

Um destino ocupado, um caminho para fora da pasta ou um link no lugar do arquivo pendente causa erro de armazenamento. A cópia pendente fica disponível para repetir a recuperação após corrigir o conflito. Os testes conferem os bytes originais e a preservação de arquivos externos. O ensaio simula o encerramento do processo, sem corte físico de energia.

### Referências compartilhadas

A comparação anterior usava a grafia do caminho. O mesmo WAV podia aparecer como `comum.wav`, `./comum.wav` e caminho absoluto. A nova contagem usa componentes de caminho e as formas lógica e física da pasta de áudio. Uma consulta reúne as referências do histórico inteiro por lote, inclusive as linhas que continuam no banco. A regressão cobre a remoção parcial, a troca de grafia em uma atualização, o modo sem retenção e a exclusão conjunta das três referências.

## Reprodução

Na raiz do projeto, com Python 3, Cargo, ferramentas nativas e dependências já disponíveis no cache local, use este comando para repetir a revisão do núcleo.

```sh
python3 scripts/estabilidade.py --core
```

Para incluir os nove casos da biblioteca `prosa-local`, execute o script sem o filtro.

```sh
python3 scripts/estabilidade.py
```

O script compila os alvos de teste das bibliotecas selecionadas e o teste de integração `estabilidade`. Usa `--locked --offline`, dois trabalhos de compilação e uma thread do executor de testes. A listagem e a execução têm, cada uma, prazo de 120 s por binário. Em Unix, cada processo de teste recebe no máximo 60 s de CPU e 64 descritores abertos. Esses limites não se aplicam à compilação. Os pedidos HTTP são locais, em portas efêmeras de 127.0.0.1, com variáveis de proxy removidas dos processos de teste. O script confere os nomes antes de executar os casos. Em uma verificação negativa, acrescentar o nome inexistente `controle_inexistente` à seleção em memória interrompeu a rodada antes dos testes.

## Ambiente e alcance

Mac mini com Apple M2, 24 GiB, macOS 26.5.2 arm64, Rust 1.95.0 e Python 3.14.6. Árvore de desenvolvimento sobre `4b1c99e`, versão declarada 0.3.1, perfil de teste sem otimizações Rust. Os arquivos ficam em diretórios temporários. O único áudio gravado usado na nova bateria é [fala3.wav](../../crates/prosa-local/tests/audio/fala3.wav), mono PCM de 16 bits, 16 kHz, 82.944 amostras.

O sinal entra em tempo simulado. As janelas processam PCM real e o histórico recebe texto sintético. O teste de rede chama o cliente de transcrição com um servidor local e coordena as gravações pela API pública do banco. Não abrange a orquestração da interface, a inferência de um modelo ou o envio a um provedor externo. Nenhum microfone, dado pessoal, download oficial, instalação ou publicação entrou no ensaio. Não houve limite físico de RAM, corte de energia ou desconexão do sistema. A rodada não mede latência de ditado, consumo de uma sessão com modelo nem precisão. Windows, Linux, hardware e regressão geral ficam fora deste recorte.

## Cenários

- **Carga contínua.** A [janela](../../crates/prosa-local/src/window.rs) recebeu 7.200 segundos de sinal sintético com pausas. Produziu mais de 600 cortes e manteve o buffer abaixo de 21 segundos. Em outro caso, 120 segundos sem pausa mantiveram o buffer abaixo de dez segundos. A integração enviou 600 repetições do WAV de 5,184 s, com dois segundos de silêncio após cada uma, em blocos de até 800 amostras. Foram 4.310,4 s de entrada, 1.200 prévias, 600 trechos finais e 1.989.820 ms de trechos confirmados. O maior trecho emitido teve 56.640 amostras. Após reabrir, o histórico continha as 600 entradas em ordem e 1.200 palavras sintéticas. A expiração removeu 300 registros e a limpeza retirou os 300 restantes sem alterar o total de sessões.
- **Rede, cancelamento e retomada.** O servidor lê e compara o WAV em três pedidos. Encerra a primeira conexão antes da resposta. O teste grava a falha e reabre a base. Cancela a segunda chamada depois de receber o arquivo inteiro. Só libera a resposta atrasada quando o terceiro pedido já chegou. A busca precisa devolver o mesmo ID com o texto novo, e repetir a atualização não pode duplicar as duas palavras ou a sessão. Os testes existentes cobrem recusa de conexão, tempo esgotado, cancelamento durante a captura, processamento e revisão.
- **Downloads.** O [servidor de teste](../../crates/prosa-local/src/download.rs) interrompe a transferência após dez bytes. A retomada pede a partir desse ponto, confere a soma e só então renomeia o arquivo. Há controles para servidor sem suporte a intervalos, página de login, resposta danificada, arquivo corrompido e cancelamento com transferência parada.
- **Limpeza.** O prazo de um dia elimina o registro um milissegundo mais antigo e mantém o registro no limite. O áudio compartilhado sobrevive até a última referência. O modo sem retenção descarta o WAV imediatamente. A limpeza repetida preserva o arquivo de controle fora da pasta de áudio e quatro contagens anônimas. A busca de um marcador em bytes nos arquivos do banco, incluindo WAL quando presente, tem controle positivo antes da limpeza. Os [casos existentes](../../crates/prosa-core/src/store.rs) cobrem dicionário, estilo e a falha na exclusão de um áudio com caminho inválido.
- **Migração.** O esquema 4 da versão 0.3.1 migrou até a versão 8, incluindo os pacotes e as palavras incertas da migração 7. O teste começa com uma colisão proposital de índice na migração 6. A abertura deve falhar, mantendo a versão 4 sem a tabela de correções nem a coluna de importação. Retirado o obstáculo, duas aberturas conferem histórico, áudio, estilo, palavra pessoal, contagem e ausência de pacotes ativos e de palavras incertas no item antigo. Uma versão futura precisa ser rejeitada sem mudar o texto nem o número de versão.
- **Recuperação.** Um subprocesso encerra com código 73, sem fechar as conexões, enquanto altera texto, apaga contagens e cria uma tabela na mesma transação. O teste exige WAL não vazio, `integrity_check` igual a `ok`, dados confirmados intactos e ausência da tabela incompleta. Um gatilho aborta outra inserção depois de atualizar as estatísticas. A contagem só pode aumentar quando a inserção for repetida sem o gatilho.

[Resultados da integração e verificações pendentes](fases-3-a-5.md)
