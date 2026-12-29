# Contratos internos

Internal project notes in Portuguese.

Assinaturas que os módulos precisam expor. Tudo síncrono; quem chama usa threads.

## prosa_core::stt
`Request { wav: &[u8], hints: &[String], languages: &[String] }`
`transcribe(cfg: &SttConfig, key: Option<&str>, req: &Request, cancel: &AtomicBool) -> Result<String>`
`default_model(SttKind) -> &'static str` · `is_loopback(url) -> bool`: o servidor é esta máquina

No modo local, `local_model_path` tem preferência. Sem arquivo próprio, vale o `id` de
`stt.model` se o modelo estiver instalado, ou o primeiro instalado na ordem do catálogo.
Sem modelo, o app pede que a pessoa baixe ou escolha um. O endereço de configurações
locais antigas é ignorado. O áudio fica neste computador.

## prosa_core::local
`set_dir(pasta, avisar)` uma vez, depois da trava de instância. `prepare(&stt)` abre e aquece
o modelo ou devolve a memória na nuvem. Devolve `false` para tentar depois se houver reserva.
`reserve(&mut stt)` fixa o modelo do pedido até a reserva sair de uso.
`Live::start(&stt, palavras, parcial, cancelar)` recebe a gravação por `feeder()`.
`stt::finish_live` devolve o texto final. Descartar o fluxo cancela.
Ao ditar, a thread de transcrição espera até 80 ms pela janela identificada no início, sem bloquear o microfone. Sem resposta usa a ordem global. `stt::clean_hints` limita a lista a 100 entradas válidas. O filtro de eco de `stt::finish_live` recebe a lista na mesma ordem usada pelo motor. No Whisper local cabem até 140 tokens de dicionário.
Com detecção automática, o Whisper escolhe o idioma antes de aplicar o dicionário.
Ao repetir um áudio pelo Histórico, `stt::retranscribe` usa a janela completa do modelo
local. A captura ao vivo e as reuniões continuam usando a janela ajustada à duração do trecho.
`stt.local_device` vazio escolhe automaticamente, `cpu` usa só o processador.
`stt.local_idle_minutes` começa em 30 e zero mantém o modelo aberto.
`live_text` começa desligado.

## prosa_core::config
`Config::rule_for(app)` · `Config::cleanup_for(app) -> Cleanup`: o nível da regra do app, senão o geral

## prosa_core::llm
`Prompt { system: String, user: String, web_search: bool }`
`complete(cfg: &LlmConfig, key: Option<&str>, p: &Prompt, cancel: &AtomicBool) -> Result<String>`
`default_model(LlmKind) -> &'static str` · `cli_status(LlmKind) -> CliStatus { installed, logged_in: Option<bool>, path }`
`answer(cfg, key, prompt, cancel, on_search: &dyn Fn(bool)) -> Result<Reply>`: como `complete`, com as
fontes. `on_search` só é chamado quando o provedor avisa que começou ou terminou uma busca.

## prosa_core::text (puro, sem rede)
`text::ready_as_spoken(raw, ctx)`: até `Config::short_words` palavras na transcrição, o ditado sai sem revisão em todos os apps, inclusive ao repetir pelo histórico. Zero desativa o limite. A contagem usa `store::count_words`.
`Context { target: &Target, words: &[String], style: &str, cfg: &Config }`
Com `Config::developer_mode` ativo, o ditado e a repetição chamam `text::developer_text(raw, words)` depois das exceções Literal e de ditados curtos e antes das correções aprendidas. A opção começa desligada. Uma troca durante a gravação deixa aquele ditado literal. A formatação não se aplica a Perguntar ou Traduzir.

O retorno `None` mantém a revisão habitual. Uma instrução reconhecida devolve `Some` com o texto formatado ou, se inválida, a fala higienizada. O único destino é a escrita de texto. Mantemos `Entry.raw`, salvamos o resultado em `Entry.text` e marcamos `cleanup = verbatim` para excluir a amostra do aprendizado de estilo. A opção não altera o provedor de voz. [Critérios e limitações](evidencias/008-desenvolvedor.md).

`dictate_prompt(raw, &Context) -> Option<Prompt>` (`None` = literal)
`translate_prompt(raw, lang, &Context) -> Prompt`
`ask_prompt(raw, selection: Option<&str>, found: Option<&str>, &Context) -> Prompt`
`parse_ask(reply, selection: Option<&str>, &Context) -> AskOutcome { Replace(String), Insert(String), Answer(String), Open(String), Search }`
`category(&Target) -> &str` · `style_prompt(samples, current, &Config) -> Prompt`
`clean(text) -> String` preserva tabulações e quebras de linha e remove os demais caracteres de controle. Todo texto a inserir passa por aqui ou por `tidy`.
`needs_card(text, &Target, &Config) -> bool` devolve `true` se o destino é um terminal, o texto tem quebra de linha e `!cfg.terminal_lines`.
`tidy(text, &Config) -> String` · `learned_words(inserted, edited) -> Vec<(String, String)>`

## prosa_core::store (SQLite)
`Store::open(path)`; histórico (inserir, listar com filtro e busca, atualizar, apagar, apagar tudo,
expurgo por retenção), dicionário (CRUD, CSV, lote), estilo e estatísticas.
`Entry.cleanup: Option<Cleanup>`: nível que valeu no ditado, ou `verbatim` se a revisão foi pulada ou rejeitada; `None` nos outros modos e em itens antigos.
`style_samples(after, limit, accept) -> Result<Vec<Entry>>` devolve ditados revisados pela IA com ID maior
que `after`. O filtro de categoria e de apps hoje literais vem antes do limite.

A migração 5 cria `corrections`. `Store::learn_correction` conta uma observação por par e ditado, sem distinguir caixa ou composição Unicode. Apagar ou editar uma palavra remove as associações correspondentes. Os vínculos pertencem ao dicionário e não ao histórico. Desligar o aprendizado ou usar retenção Nunca suspende a gravação e o uso de vínculos. Os termos globais continuam disponíveis.

`Store::vocabulary` ordena por correspondência de termo inteiro no título autorizado, contagem de correções no app e recência. A lista de dicas não inclui o título nem a grafia ouvida. A revisão do ditado pode aplicar um par após duas observações no mesmo app se não houver outro destino ou nome em conflito. A transcrição bruta continua intacta. O modo literal e o limite sem IA pulam a substituição.

`text::review_is_safe` verifica os termos conhecidos e os dados numéricos reconhecidos depois de `tidy`. Quando a conferência falha, o resultado é o bruto higienizado com `cleanup = verbatim`, excluído do aprendizado de estilo. É uma conferência lexical. Não comprova equivalência de sentido nem corrige dados já transcritos incorretamente.

### Origem das palavras de projeto

A [migração 6](../crates/prosa-core/src/store.rs) acrescenta `words.project_batch INTEGER` com índice parcial para valores não nulos. As palavras anteriores ficam com `NULL` e preservam a origem e as correções. `WordSource` e `WordFilter` aceitam `project`. O filtro `manual` exclui os termos ainda vinculados a uma importação de pasta.

- [`Store::project_known`](../crates/prosa-core/src/store/project.rs) consulta as chaves de todas as origens. A prévia e a gravação comparam grafias normalizadas em NFC e convertidas para minúsculas.
- `Store::project_import` insere e vincula as palavras em uma única transação imediata. Só as novas recebem o ID da primeira linha inserida no lote. O banco ignora duplicatas, inclusive palavras adicionadas entre a prévia e a confirmação. A inserção em ordem inversa mantém a prioridade da prévia quando o vocabulário é lido do mais recente ao mais antigo.
- `Store::project_batches` agrupa as palavras ainda vinculadas. Editar uma palavra a torna manual e limpa o vínculo. Apagar e recriar a mesma grafia gera outra linha. O ID do lote continua válido para as palavras restantes, mesmo se a primeira sair do lote. Lotes vazios desaparecem.
- `Store::project_remove` apaga somente as linhas que ainda têm o ID informado. As correções dessas linhas saem em cascata. Repetir a remoção devolve zero. A inclusão e a remoção invalidam o vocabulário em memória quando alteram o banco.

### Pacotes, incerteza e comandos locais

A migração 7 cria `word_packs(topic, lang)` e acrescenta `history.uncertain`, uma lista de índices inicialmente vazia. Selecionar ou remover um [pacote](evidencias/010-pacotes.md) preserva o dicionário pessoal. A [revisão de palavras incertas](evidencias/013-incertas.md) altera o resultado e seus índices em transação. O áudio e o bruto são preservados.

A migração 8 registra em `pending_audio` o ID e um identificador temporário por áudio em exclusão. A [recuperação de exclusões](evidencias/022-estabilidade.md) verifica o estado da linha na reabertura e após a transação, sem guardar texto ou caminho no diário.

O histórico calcula `local_command` ao listar entradas. [Edições](evidencias/011-edicao.md) e [atalhos](evidencias/012-atalhos.md) reconhecidos não podem ser repetidos. O resultado desses comandos só entra no histórico depois da confirmação da colagem. O arquivo local de atalhos é independente do histórico.

## prosa_core::platform::Platform (acréscimos com implementação padrão)
`editing_field` retorna identidade, início e seleção verificados por acessibilidade. Para ações locais o chamador passa o estado esperado a `insert_checked`. O adaptador consulta `field_matches` após preparar a colagem. Uma leitura indisponível ou divergente bloqueia a ação. `insert` continua disponível para a colagem comum sem exigir esse estado.

`field_text(&Target) -> Result<Option<String>>`: conteúdo do campo, para aprender correções
`shutdown(&self)`: devolve o sistema como estava antes de sair
`recover_audio(&self)`: desfaz o mudo que uma queda deixou nos outros apps; roda na abertura, antes de
qualquer gravação, na thread que atende os atalhos: o que puder demorar segue em outra, sem atrapalhar uma
gravação que comece enquanto isso

## prosa_core::session
`Session::handle(Event, agora_ms) -> Action`. `Event::from(HotkeyEvent)` para o teclado e `cli::Request::event`
para a linha de comando. `Stop(Some(modo))` é o soltar daquele atalho; `Stop(None)` encerra o que houver.

`insert(&Target, text, cancel: &AtomicBool) -> Result<Delivery>` confere o campo e o cancelamento logo antes da
tecla de colar, e devolve `Err(Error::Cancelled)` se foi cancelado. `Target.id` é opaco: no macOS é
`<pid>:<janela>`, e nada fora de `macos.rs` pode ler o campo como PID.

## IPC da interface (comandos Tauri, JSON em snake_case)
`get_config` `set_config{config}` `get_status` `toggle{mode}` `cancel` `set_translate_target{lang}`
`strip_controls{controls}` (áreas da faixa que recebem cliques) `strip_drag{origin, pill}` (arrasta a cápsula livre) `strip_ready` (a faixa já recebe eventos; devolve se deve ensaiar) `strip_painted` (a faixa já desenhou uma vez; ver ARQUITETURA)
`system_theme` (cores do tema do Omarchy, ou nulo; o evento de mesmo nome avisa a troca)
`history_list{filter,query,offset}` `history_delete{ids}` `history_clear` `history_retry{id}` `history_export_audio{id}`
`words_list{filter,query}` `word_add{word}` `word_update{id,word}` `words_delete{ids}` `words_import{csv}`
`stats` `style_get` `style_reset` `microphones` `mic_test{on}` `permissions` `request_permissions`
`set_key{provider,key}` `has_key{provider}` (servidor próprio: `custom_stt` e `custom_llm`, cada chave presa ao endereço) `test_stt` `test_llm` `cli_status{kind}` `copy{text}` `omarchy_setup`
`open_url{url}` `save_file{name,base64}` (pergunta onde salvar; o WebView não baixa arquivos sozinho)
Tipos de cada argumento e resposta: `ui/src/lib/api.ts`. `get_status` devolve também o último `card`.
Eventos: `state{phase,mode,language,elapsed_ms,remaining_ms,where,text_where}` `level{rms,open}` `card{title,source,body,markdown}` `notice{text,undo}` `error{kind,detail,entry}`
`state.language` é o idioma de destino escolhido para a gravação ou `null`. `level.open` indica se o microfone já abriu.
O evento `card` envia `null` ao fechar o cartão.
`where` é o destino do áudio e `text_where` o do texto: `local`, o identificador do provedor ou, no texto
literal, vazio. `card.markdown` é `true` nas respostas; sem ele, `body` é exibido e copiado como está.
`set_config` e todo uso de um provedor recusam endereço com usuário ou senha.

### Vocabulário de uma pasta

Os [cinco comandos](../crates/prosa/src/project_words.rs) são exclusivos da [janela principal](../crates/prosa/capabilities/principal.json). A [interface](../ui/src/components/Vocabulario.svelte) inicia uma leitura local por escolha explícita. A pasta não fica vinculada ao aplicativo.

1. `project_words_pick()` abre o seletor nativo sem aceitar um caminho da interface. Cancelar devolve `null`. A prévia contém `{token, name, files, limited, existing, terms}`. A janela recebe apenas o nome final da pasta, a quantidade de arquivos analisados, os indicadores de limite e de termos já conhecidos e as sugestões. Cada sugestão traz `{word, kind, count}`, com tipo `identifier` ou `library` e contagem de ocorrências reconhecidas. A busca e os filtros operam sobre essa lista.
2. `project_words_discard{token}` descarta somente a prévia correspondente. Outra escolha, mesmo se cancelada, invalida a anterior. Fechar ou recarregar a janela também invalida a prévia, inclusive uma leitura ainda em andamento.
3. `project_words_apply{token,words}` consome a prévia atual uma única vez, mesmo em caso de erro. Exige uma seleção não vazia, sem repetições e com as grafias exatas da prévia. A confirmação usa a ordem original das sugestões sem reler a pasta. Devolve `{added, skipped}`.
4. `project_words_list()` devolve os lotes recentes primeiro, cada um com `{id, count, examples}` e até três exemplos. Após confirmação na interface, `project_words_remove{id}` devolve a quantidade de palavras removidas.

A [leitura](../crates/prosa-core/src/project_words.rs) usa apenas as regras locais de `.gitignore`, `.ignore` e `.git/info/exclude` dentro da pasta escolhida. Uma regra local ilegível ou inválida interrompe a preparação para proteger o conteúdo que ela poderia excluir. A varredura percorre até 20 níveis e conta até 30 mil entradas antes de filtrar, inclusive ocultas e ignoradas. O limite é de 1.800 arquivos de código e 256 KiB por arquivo. Os 16 MiB de leitura total incluem as regras. A extração considera até 10 mil termos distintos, exclui os já conhecidos e oferece até 300 sugestões por frequência decrescente, com desempate pela grafia. `limited` sinaliza que a prévia pode ser parcial.

Os filtros de ocultos, dependências, links, binários e possíveis segredos são preventivos. A detecção de dados sensíveis é heurística. O processo guarda em memória a geração e as grafias permitidas até consumir ou descartar a prévia. O banco não recebe o caminho, o nome da pasta nem o conteúdo dos arquivos. A confirmação grava os termos aprovados no dicionário geral. Eles podem ser usados em outros aplicativos e enviados aos provedores de transcrição ou revisão configurados, respeitando os mesmos limites das demais palavras.

### Modelos locais

- `local_status` devolve `models`, `devices`, `device` (id em uso ou nulo), `ready` (aberto e
  aquecido), `opening`, `pending` (a troca de modelo ou aparelho aguarda o fim do ditado),
  `free` (bytes disponíveis ou nulo), `fell_back` (placa bloqueada após
  queda), `error` (mensagem de abertura ou nulo), `lighter` (id mais leve ou nulo) e `instant`
  (`installed, size, partial` do modelo das legendas instantâneas do Assistente, os três arquivos somados).
  Só há sugestão se o teste de cinco segundos levar mais de 700 ms e houver alternativa.
- Cada modelo tem `id, name, note, size, memory, licence, installed, partial, recommended, chosen`.
  `partial` indica quantos bytes de um download interrompido já estão no disco.
  Cada aparelho tem `id, name`. Os tamanhos estão em bytes.
- `local_download{id}` termina depois da conferência. `local_download_cancel` preserva a parte
  recebida. `local_delete{id}` recusa apagar durante o uso, a abertura ou um download.
  `local_retry_gpu` libera a placa e tenta abrir de novo conforme os ajustes.
- `instant_download` baixa e confere os três arquivos do modelo das legendas instantâneas e é
  exclusivo da [janela principal](../crates/prosa/capabilities/principal.json). Usa a mesma trava,
  e `local_download_cancel` também o interrompe. O evento `download` leva `id: "tinyasr"`.
- O evento `local` sem dados pede nova consulta. `download{id,done,total}` informa bytes.
  `partial{text}` traz uma prévia que pode mudar e nunca é inserida no campo.

## Diagnóstico e ajustes de desempenho

- `diagnostics` lê e `diagnostics_clear` apaga a janela dos 100 últimos ditados colados na sessão. Cada etapa retorna `count`, `median_ms` e `p95_ms` (posto superior). Valores ausentes são nulos. A revisão só entra se foi chamada. O total vai do pedido de parada ao retorno da colagem. A abertura ocorre antes, e a transcrição mede o tempo restante. Somar as colunas não reproduz o total.
- `signal_db` é o nível do último ditado. `observed` conta observações de edição concluídas e `corrected` as que renderam uma correção de grafia. A RAM é a do processo. A VRAM é a capacidade dedicada do dispositivo em uso quando conhecida. Limpar invalida ditados e observações em curso. O diagnóstico não recebe conteúdo de janelas, frases ou áudio.
- A lista de termos do último aplicativo é reutilizada sob a trava do banco. Escritas locais invalidam a lista e o PRAGMA data_version identifica escritas de outra conexão. A prioridade por título é recalculada. O motor mantém os tokens da última lista exata de termos, sem a fala anterior. O contexto e os limites são aplicados por chamada.
- O fim da captura só pode antecipar a margem de 150 ms com silêncio e blocos regulares de baixa latência. Uma amostra de voz ou atraso restaura a margem enquanto a captura está aberta. A análise conjunta de voz e ganho usa os mesmos limites do modo sem adaptação.
- `local_calibrate` compara as combinações locais e devolve linhas com `model`, `device`, `name`, `threads` e `ms`, em ordem crescente. Modelo vazio identifica arquivo próprio. A seleção só muda por salvamento explícito. `local_calibrate_cancel` descarta as medições quando a operação nativa devolve o controle. Uma reserva de ditado tem prioridade sobre as próximas combinações.
- Em `stt`, `local_threads` usa 0 para automático e até 16 para a escolha manual. `local_profile` aceita fast, balanced (padrão) e accurate. `local_adaptive_idle` permite liberar antes do limite manual. Um limite zero desliga a liberação por ociosidade. Mudanças efetivas nesses parâmetros invalidam o motor aberto.
- `skip_ready` permite entregar uma frase simples sem revisão leve. O registro fica literal e não ensina estilo. `voice_profile` permite adaptar o ganho e a espera por entrada selecionada na sessão. `voice_profile_reset` e a desativação descartam medidas e invalidam atualizações atrasadas. As três opções booleanas novas começam desligadas. Os cinco novos comandos pertencem somente à janela principal.
