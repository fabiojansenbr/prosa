//! Linha de comando e a conversa com a instância aberta: um pedido por linha, uma resposta.
//! Nada daqui inicia a interface, para a CLI voltar em poucos milissegundos.
use crate::paths;
use interprocess::local_socket::{prelude::*, Listener, ListenerOptions, Name, Stream};
use prosa_core::session::{Event, Mode};
use prosa_i18n::{nt, text};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::ExitCode,
    thread,
    time::Duration,
};

const USAGE: &str = nt!("\
Uso: prosa [comando]

  start|toggle [ditar|perguntar|traduzir]        grava; sem o modo, dita
  start|toggle traduzir [idioma]                 usa um idioma de Traduzir para, como en
  stop [ditar|perguntar|traduzir]                encerra; com o modo, só a gravação dele
  cancel                                         descarta a gravação ou o processamento
  status [--json]                                estado atual, para barras
  show                                           abre a janela
  quit                                           encerra o Prosa

Sem comando, abre o Prosa.");

/// Abre só na bandeja. É como o sistema chama o Prosa ao entrar na sessão.
pub const HIDDEN: &str = "--hidden";
const CLOSED: &str = nt!("O Prosa não está aberto.");
const TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Assistant,
    Start(Mode),
    /// Com modo, só a gravação dele: é o soltar daquele atalho.
    Stop(Option<Mode>),
    Toggle(Mode),
    Translate {
        toggle: bool,
        lang: String,
    },
    Cancel,
    Status {
        json: bool,
    },
    Show,
    Quit,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Open,
    Send(Request),
    Help,
    Version,
}

impl Command {
    /// `None` para argumentos que não existem.
    pub fn parse<S: AsRef<str>>(args: &[S]) -> Option<Self> {
        let args: Vec<_> = args.iter().map(AsRef::as_ref).collect();
        Some(match args[..] {
            [] | [HIDDEN] => Self::Open,
            ["-h" | "--help" | "help"] => Self::Help,
            ["-V" | "--version"] => Self::Version,
            _ => Self::Send(Request::parse(&args)?),
        })
    }
}

fn mode(name: &str) -> Option<Mode> {
    Some(match name {
        "ditar" | "dictate" | "dictar" => Mode::Dictate,
        "perguntar" | "ask" | "preguntar" => Mode::Ask,
        "traduzir" | "translate" | "traducir" => Mode::Translate,
        _ => return None,
    })
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Dictate => "ditar",
        Mode::Ask => "perguntar",
        Mode::Translate => "traduzir",
    }
}

impl Request {
    fn parse(words: &[&str]) -> Option<Self> {
        Some(match words {
            ["start"] => Self::Start(Mode::Dictate),
            ["start", m] => Self::Start(mode(m)?),
            ["toggle"] => Self::Toggle(Mode::Dictate),
            ["toggle", m] => Self::Toggle(mode(m)?),
            [verb @ ("start" | "toggle"), what, lang]
                if mode(what) == Some(Mode::Translate)
                    && !lang.is_empty()
                    && lang.len() <= 64
                    && lang.split('-').all(|part| {
                        !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric())
                    }) =>
            {
                Self::Translate {
                    toggle: *verb == "toggle",
                    lang: (*lang).into(),
                }
            }
            ["stop"] => Self::Stop(None),
            ["stop", m] => Self::Stop(Some(mode(m)?)),
            ["cancel"] => Self::Cancel,
            ["status"] => Self::Status { json: false },
            ["status", "--json"] => Self::Status { json: true },
            ["assistant" | "assistente" | "asistente"] => Self::Assistant,
            ["show"] => Self::Show,
            ["quit"] => Self::Quit,
            _ => return None,
        })
    }

    fn line(&self) -> String {
        match self {
            Self::Start(m) => format!("start {}", mode_name(*m)),
            Self::Stop(None) => "stop".into(),
            Self::Stop(Some(m)) => format!("stop {}", mode_name(*m)),
            Self::Toggle(m) => format!("toggle {}", mode_name(*m)),
            Self::Translate { toggle, lang } => {
                let verb = if *toggle { "toggle" } else { "start" };
                format!("{verb} traduzir {lang}")
            }
            Self::Cancel => "cancel".into(),
            Self::Status { json: false } => "status".into(),
            Self::Status { json: true } => "status --json".into(),
            Self::Assistant => "assistant".into(),
            Self::Show => "show".into(),
            Self::Quit => "quit".into(),
        }
    }

    /// O que o pedido faz com a gravação; `None` para os que não mexem nela.
    pub fn event(&self) -> Option<Event> {
        Some(match self {
            Self::Assistant => Event::Assistant,
            Self::Start(m) => Event::Press(*m),
            Self::Stop(m) => Event::Stop(*m),
            Self::Toggle(m) => Event::Toggle(*m),
            Self::Translate { toggle: true, .. } => Event::Toggle(Mode::Translate),
            Self::Translate { toggle: false, .. } => Event::Press(Mode::Translate),
            Self::Cancel => Event::Cancel,
            Self::Status { .. } | Self::Show | Self::Quit => return None,
        })
    }
}

/// `None` quando os argumentos pedem para abrir o app.
pub fn run(args: &[String]) -> Option<ExitCode> {
    let command = Command::parse(args);
    if command == Some(Command::Open) {
        return None;
    }
    #[cfg(windows)]
    prosa_platform::windows::attach_console();
    Some(match command {
        Some(Command::Help) => {
            println!("{}", text(USAGE));
            ExitCode::SUCCESS
        }
        Some(Command::Version) => {
            println!("prosa {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(Command::Send(request)) => match send(&request) {
            Ok(reply) => {
                if !reply.is_empty() {
                    println!("{reply}");
                }
                ExitCode::SUCCESS
            }
            // Barras consultam o tempo todo; app fechado é um estado, não uma falha.
            Err(_) if request == (Request::Status { json: true }) => {
                println!(
                    r#"{{"phase":"closed","text":"","class":"closed","tooltip":"{}"}}"#,
                    text(CLOSED)
                );
                ExitCode::SUCCESS
            }
            Err(e) if e.kind() == io::ErrorKind::InvalidInput => {
                eprintln!("{e}");
                ExitCode::from(2)
            }
            Err(_) => {
                eprintln!("{}", text(CLOSED));
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("{}", text(USAGE));
            ExitCode::from(2)
        }
    })
}

pub fn send(request: &Request) -> io::Result<String> {
    talk(paths::socket()?, request)
}

fn talk(socket: Name, request: &Request) -> io::Result<String> {
    let mut stream = Stream::connect(socket)?;
    let _ = stream.set_recv_timeout(Some(TIMEOUT));
    stream.write_all(format!("{}\n", request.line()).as_bytes())?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply)?;
    match reply.trim_end().split_once(' ') {
        Some(("erro", text)) => Err(io::Error::new(io::ErrorKind::InvalidInput, text.to_owned())),
        Some(("ok", text)) => Ok(text.into()),
        None if reply.starts_with("ok") => Ok(String::new()),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}

/// Só a instância que tem a trava chama isto; um socket no caminho é sobra de uma queda.
pub fn serve(
    handle: impl Fn(Request) -> Result<String, &'static str> + Send + Sync + Clone + 'static,
) -> io::Result<()> {
    #[cfg(unix)]
    let _ = std::fs::remove_file(paths::socket_file());
    let listener = ListenerOptions::new()
        .name(paths::socket()?)
        .create_sync()?;
    // O macOS não aceita definir a permissão ao criar o socket.
    #[cfg(unix)]
    std::fs::set_permissions(paths::socket_file(), PermissionsExt::from_mode(0o600))?;
    listen(listener, handle)
}

fn listen(
    listener: Listener,
    handle: impl Fn(Request) -> Result<String, &'static str> + Send + Sync + Clone + 'static,
) -> io::Result<()> {
    thread::Builder::new()
        .name("prosa-cli".into())
        .spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else {
                    thread::sleep(Duration::from_millis(50));
                    continue;
                };
                let handle = handle.clone();
                thread::spawn(move || answer(stream, handle));
            }
        })?;
    Ok(())
}

fn answer(mut stream: Stream, handle: impl Fn(Request) -> Result<String, &'static str>) {
    let _ = stream.set_recv_timeout(Some(TIMEOUT));
    let mut line = String::new();
    if BufReader::new((&mut stream).take(200))
        .read_line(&mut line)
        .is_err()
    {
        return;
    }
    let words: Vec<_> = line.split_whitespace().collect();
    let reply = match Request::parse(&words) {
        Some(request) => match handle(request) {
            Ok(text) => format!("ok {text}\n"),
            Err(text) => format!("erro {text}\n"),
        },
        None => "erro\n".into(),
    };
    let _ = stream.write_all(reply.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn asks_the_open_instance() {
        use interprocess::local_socket::{GenericFilePath, ToFsName};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s");
        let name = || path.clone().to_fs_name::<GenericFilePath>().unwrap();
        assert!(talk(name(), &Request::Cancel).is_err());
        let listener = ListenerOptions::new().name(name()).create_sync().unwrap();
        listen(listener, |request| match request {
            Request::Status { .. } => Ok("gravando agora".into()),
            Request::Translate { .. } => Err("Idioma indisponível"),
            _ => Ok(String::new()),
        })
        .unwrap();
        let translate = Request::parse(&["toggle", "traduzir", "en"]).unwrap();
        assert_eq!(
            talk(name(), &translate).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        let status = Request::Status { json: false };
        assert_eq!(talk(name(), &status).unwrap(), "gravando agora");
        assert_eq!(talk(name(), &Request::Cancel).unwrap(), "");
    }

    #[test]
    fn arguments() {
        let parse = |line: &str| Command::parse(&line.split_whitespace().collect::<Vec<_>>());
        assert_eq!(parse(""), Some(Command::Open));
        assert_eq!(parse("--hidden"), Some(Command::Open));
        assert_eq!(
            parse("toggle"),
            Some(Command::Send(Request::Toggle(Mode::Dictate)))
        );
        assert_eq!(
            parse("start perguntar"),
            Some(Command::Send(Request::Start(Mode::Ask)))
        );
        for (line, mode) in [("stop", None), ("stop ditar", Some(Mode::Dictate))] {
            assert_eq!(parse(line), Some(Command::Send(Request::Stop(mode))));
        }
        for wrong in [
            "gravar",
            "toggle voar",
            "toggle ditar en",
            "start perguntar en",
            "stop traduzir en",
            "toggle traduzir en es",
            "start traduzir pt--BR",
            "cancel ditar",
            "status --xml",
            "--hidden status",
        ] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn translation_shortcuts_keep_the_language() {
        for (verb, code, event) in [
            ("toggle", "en", Event::Toggle(Mode::Translate)),
            ("start", "pt-BR", Event::Press(Mode::Translate)),
        ] {
            let request = Request::parse(&[verb, "traduzir", code]).unwrap();
            for name in ["translate", "traducir"] {
                assert_eq!(Request::parse(&[verb, name, code]).as_ref(), Some(&request));
            }
            assert_eq!(request.event(), Some(event));
            assert_eq!(request.line(), format!("{verb} traduzir {code}"));
        }
        assert!(Request::parse(&["toggle", "traduzir", "en\nquit"]).is_none());
    }

    /// O caminho do Hyprland: cada aperto e cada soltar chega como uma linha de comando.
    #[test]
    fn only_the_held_shortcut_ends_a_long_dictation() {
        use prosa_core::session::{Action, Session, State};
        let play = |lines: &[(&str, u64)]| {
            let mut session = Session::new(300, 900_000);
            let mut done = vec![];
            for &(line, at) in lines {
                let words: Vec<_> = line.split_whitespace().collect();
                let event = Request::parse(&words).unwrap().event().unwrap();
                match session.handle(event, at) {
                    Action::None => {}
                    action => done.push((action, at)),
                }
            }
            (done, session.state)
        };
        use Action::*;
        use Mode::*;
        // Alt direito segurado; no meio da fala, os atalhos de perguntar e de traduzir.
        let (done, _) = play(&[
            ("start ditar", 0),
            ("toggle perguntar", 11_000),
            ("toggle traduzir", 12_000),
            ("start perguntar", 13_000),
            ("stop perguntar", 14_000),
            ("stop ditar", 40_000),
        ]);
        assert_eq!(done, [(Start(Dictate), 0), (Finish(Dictate), 40_000)]);
        // Cedo, o segundo atalho ainda troca o modo, e soltar o primeiro não o encerra.
        let (done, _) = play(&[
            ("start ditar", 0),
            ("toggle perguntar", 200),
            ("stop ditar", 900),
            ("toggle perguntar", 9_000),
        ]);
        let want = [(Start(Dictate), 0), (Start(Ask), 200), (Finish(Ask), 9_000)];
        assert_eq!(done, want);
        // Ditar encerra os outros modos, e nas mãos livres qualquer atalho encerra.
        for lines in [
            [("start perguntar", 0), ("start ditar", 9_000)],
            [("start perguntar", 0), ("toggle ditar", 9_000)],
            [("toggle perguntar", 0), ("start ditar", 9_000)],
            [("toggle perguntar", 0), ("toggle traduzir", 9_000)],
        ] {
            let want = [(Start(Ask), 0), (Finish(Ask), 9_000)];
            assert_eq!(play(&lines).0, want, "{lines:?}");
        }
        // O `stop` do soltar se perdeu: o próprio atalho, de novo, ou `prosa stop` encerram.
        for end in ["toggle ditar", "stop", "stop ditar"] {
            let (done, state) = play(&[("start ditar", 0), ("start ditar", 9_000), (end, 9_500)]);
            assert_eq!(done.last(), Some(&(Finish(Dictate), 9_500)), "{end}");
            assert_eq!(state, State::Processing { mode: Dictate });
        }
    }

    #[test]
    fn requests_survive_the_wire() {
        for request in [
            Request::Start(Mode::Translate),
            Request::Stop(None),
            Request::Stop(Some(Mode::Ask)),
            Request::Toggle(Mode::Ask),
            Request::Cancel,
            Request::Status { json: true },
            Request::Status { json: false },
            Request::Show,
            Request::Quit,
        ] {
            let line = request.line();
            let words: Vec<_> = line.split_whitespace().collect();
            assert_eq!(Request::parse(&words), Some(request));
        }
    }
}
