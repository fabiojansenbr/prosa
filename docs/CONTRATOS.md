# Contratos internos

Assinaturas que os módulos precisam expor. Tudo síncrono; quem chama usa threads.

## prosa_core::stt
`Request { wav: &[u8], hints: &[String], languages: &[String] }`
`transcribe(cfg: &SttConfig, key: Option<&str>, req: &Request, cancel: &AtomicBool) -> Result<String>`
`default_model(SttKind) -> &'static str` · `is_loopback(url) -> bool`: o servidor é esta máquina
Local: com `base_url` desta máquina usa esse whisper-server; com `local_model_path`, o whisper-cli; sem
nenhum dos dois, procura um whisper-server na porta 8080.

## prosa_core::config
`Config::rule_for(app)` · `Config::cleanup_for(app) -> Cleanup`: o nível da regra do app, senão o geral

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
`clean(text) -> String`: sem caracteres de controle; todo texto a inserir passa por aqui ou por `tidy`
`needs_card(text, &Target) -> bool`: mais de uma linha num terminal
`tidy(text, &Config) -> String` · `learned_words(inserted, edited) -> Vec<(String, String)>`

## prosa_core::store (SQLite)
`Store::open(path)`; histórico (inserir, listar com filtro e busca, atualizar, apagar, apagar tudo,
expurgo por retenção), dicionário (CRUD, CSV, lote), estilo e estatísticas.
`Entry.cleanup: Option<Cleanup>`: nível que valeu no ditado; `None` nos outros modos e em itens antigos.
`style_samples(limit) -> Vec<Entry>`: ditados já revisados pela IA. O aprendizado de estilo só usa estes,
menos os de apps que hoje são literais.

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
Eventos: `state{phase,mode,elapsed_ms,remaining_ms,where,text_where}` `level{rms}` `card{title,source,body,markdown}` `notice{text,undo}` `error{kind,detail,entry}`
`where` é o destino do áudio e `text_where` o do texto: `local`, o identificador do provedor ou, no texto
literal, vazio. `card.markdown` é `true` nas respostas; sem ele, `body` é exibido e copiado como está.
`set_config` e todo uso de um provedor recusam endereço com usuário ou senha.

## Ligações obrigatórias entre `prosa` e `prosa-platform`
Pedidas pela correção de macOS e Windows. Quem integra confere cada uma antes de empacotar e
apaga esta seção quando todas estiverem no código com teste.

- [ ] `prosa_platform::keys::set_recording(bool)`: `true` em `App::recording()` e
      `phase != Phase::Idle` em `App::set_phase()`. Todo caminho de volta ao repouso (cancelar,
      erro, pânico, encerramento) passa `false`; senão o Esc continua retido nos outros apps.
- [ ] `--hidden` sozinho na linha de comando: abre só na bandeja, como `PROSA_HIDDEN=1`. Com o
      Prosa já aberto, não mostra a janela. Sem isso, iniciar com o Windows termina em erro de uso.
- [ ] macOS, no `setup` do Tauri: `hidden || prosa_platform::macos::launched_at_login()`.
- [ ] `Target.id` no macOS é `<pid>:<janela>`; nada pode ler o campo como PID puro.
- [ ] `recover_audio()` roda na abertura, antes de qualquer gravação.

## SEGUNDA LEVA DE CORREÇÕES: EM ANDAMENTO
Dois agentes estão corrigindo `crates/prosa-core`, `crates/prosa` e `ui` (ruído tratado como
fala, privacidade do nível literal, colagem em terminal, proxy local). Quem for verificar e
empacotar: comece pelo que não depende desses arquivos e só gere os pacotes finais quando o
arquivo `docs/.leva2-concluida` existir (confira a cada poucos minutos, por até 60 min). Depois
rode de novo todos os testes, inclua essas correções na verificação e apague esta seção e o arquivo.
