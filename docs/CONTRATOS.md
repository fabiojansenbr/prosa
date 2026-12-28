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
`Entry.cleanup: Option<Cleanup>`: nível que valeu no ditado, ou `verbatim` se ele era curto e saiu sem a IA; `None` nos outros modos e em itens antigos.
`style_samples(after, limit, accept) -> Result<Vec<Entry>>` devolve ditados revisados pela IA com ID maior
que `after`. O filtro de categoria e de apps hoje literais vem antes do limite.

## prosa_core::platform::Platform (acréscimos com implementação padrão)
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

### Modelos locais

- `local_status` devolve `models`, `devices`, `device` (id em uso ou nulo), `ready` (aberto e
  aquecido), `opening`, `pending` (a troca de modelo ou aparelho aguarda o fim do ditado),
  `free` (bytes disponíveis ou nulo), `fell_back` (placa bloqueada após
  queda), `error` (mensagem de abertura ou nulo) e `lighter` (id mais leve ou nulo).
  Só há sugestão se o teste de cinco segundos levar mais de 700 ms e houver alternativa.
- Cada modelo tem `id, name, note, size, memory, licence, installed, partial, recommended, chosen`.
  `partial` indica quantos bytes de um download interrompido já estão no disco.
  Cada aparelho tem `id, name`. Os tamanhos estão em bytes.
- `local_download{id}` termina depois da conferência. `local_download_cancel` preserva a parte
  recebida. `local_delete{id}` recusa apagar durante o uso, a abertura ou um download.
  `local_retry_gpu` libera a placa e tenta abrir de novo conforme os ajustes.
- O evento `local` sem dados pede nova consulta. `download{id,done,total}` informa bytes.
  `partial{text}` traz uma prévia que pode mudar e nunca é inserida no campo.
