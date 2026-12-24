# Contratos internos

Assinaturas que os módulos precisam expor. Tudo síncrono; quem chama usa threads.

## prosa_core::stt
`Request { wav: &[u8], hints: &[String], languages: &[String] }`
`transcribe(cfg: &SttConfig, key: Option<&str>, req: &Request, cancel: &AtomicBool) -> Result<String>`
`default_model(SttKind) -> &'static str`

## prosa_core::llm
`Prompt { system: String, user: String, web_search: bool }`
`complete(cfg: &LlmConfig, key: Option<&str>, p: &Prompt, cancel: &AtomicBool) -> Result<String>`
`default_model(LlmKind) -> &'static str` · `cli_status(LlmKind) -> CliStatus { installed, logged_in: Option<bool>, path }`
`answer(...)`: como `complete`, com as fontes da busca

## prosa_core::text (puro, sem rede)
`Context { target: &Target, words: &[String], style: &str, cfg: &Config }`
`dictate_prompt(raw, &Context) -> Option<Prompt>` (`None` = literal)
`translate_prompt(raw, lang, &Context) -> Prompt`
`ask_prompt(raw, selection: Option<&str>, &Context) -> Prompt`
`parse_ask(reply, selection: Option<&str>, &Context) -> AskOutcome { Replace(String), Insert(String), Answer(String), Open(String) }`
`category(&Target) -> &str` · `style_prompt(samples, current, &Config) -> Prompt`
`tidy(text, &Config) -> String` · `learned_words(inserted, edited) -> Vec<(String, String)>`

## prosa_core::store (SQLite)
`Store::open(path)`; histórico (inserir, listar com filtro e busca, atualizar, apagar, apagar tudo,
expurgo por retenção), dicionário (CRUD, CSV, lote), estilo e estatísticas.

## prosa_core::platform::Platform (acréscimos com implementação padrão)
`field_text(&Target) -> Result<Option<String>>`: conteúdo do campo, para aprender correções
`shutdown(&self)`: devolve o sistema como estava antes de sair

## IPC da interface (comandos Tauri, JSON em snake_case)
`get_config` `set_config{config}` `get_status` `toggle{mode}` `cancel` `set_translate_target{lang}`
`strip_controls{controls}` (áreas da faixa que recebem cliques)
`history_list{filter,query,offset}` `history_delete{ids}` `history_clear` `history_retry{id}` `history_export_audio{id}`
`words_list{filter,query}` `word_add{word}` `word_update{id,word}` `words_delete{ids}` `words_import{csv}`
`stats` `style_get` `style_reset` `microphones` `mic_test{on}` `permissions` `request_permissions`
`set_key{provider,key}` `has_key{provider}` `test_stt` `test_llm` `cli_status{kind}` `copy{text}` `omarchy_setup`
`open_url{url}` `save_file{name,base64}` (pergunta onde salvar; o WebView não baixa arquivos sozinho)
Tipos de cada argumento e resposta: `ui/src/lib/api.ts`. `get_status` devolve também o último `card`.
Eventos: `state{phase,mode,elapsed_ms,remaining_ms,where}` `level{rms}` `card{title,source,body}` `notice{text,undo}` `error{kind,detail}`
