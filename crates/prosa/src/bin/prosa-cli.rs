//! O comando `prosa` do pacote Linux. Cada atalho do Hyprland abre um processo, e só carregar o
//! WebKit e o GTK custaria uns 25 ms por tecla; este não liga nenhum dos dois. Sem argumentos,
//! dá lugar ao app.
#[allow(dead_code)]
#[path = "../cli.rs"]
mod cli;
#[allow(dead_code)]
#[path = "../paths.rs"]
mod paths;

use prosa_i18n::t;
use std::{env, process::ExitCode};

/// O processo continua se chamando `prosa`, que é por onde os scripts do Omarchy o procuram.
#[cfg(unix)]
const APP: &str = "../lib/prosa/prosa";

fn main() -> ExitCode {
    paths::load_language();
    let args: Vec<String> = env::args().skip(1).collect();
    cli::run(&args).unwrap_or_else(open)
}

#[cfg(unix)]
fn open() -> ExitCode {
    use std::{
        io::{self, IsTerminal},
        os::unix::process::CommandExt,
        process::Command,
    };
    let app = env::current_exe().and_then(|exe| {
        let dir = exe.parent().unwrap_or(&exe).join(APP);
        dir.canonicalize()
    });
    let e = match app {
        Ok(app) => {
            let mut app = Command::new(app);
            app.args(env::args_os().skip(1));
            // Digitado num terminal, o app abre solto. Com a saída desviada fica preso a ela, para
            // `prosa 2>&1 | tee arquivo` mostrar os erros.
            if io::stdin().is_terminal() && io::stderr().is_terminal() {
                match detach(&mut app) {
                    Ok(code) => return code,
                    Err(e) => e,
                }
            } else {
                app.exec()
            }
        }
        Err(e) => e,
    };
    eprintln!(
        "prosa: {}",
        t!("não encontrei o app instalado: {motivo}", motivo = e)
    );
    ExitCode::FAILURE
}

/// Fora do grupo do terminal: nem Ctrl+C nem fechar a janela dele chegam ao app.
#[cfg(unix)]
fn detach(app: &mut std::process::Command) -> std::io::Result<ExitCode> {
    use std::{os::unix::process::CommandExt, process::Stdio, thread, time::Duration};
    let mut child = app
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Uma biblioteca que falta derruba o app na largada, e sem isto ninguém ficaria sabendo.
    for _ in 0..10 {
        thread::sleep(Duration::from_millis(50));
        match child.try_wait()? {
            Some(status) if status.success() => return Ok(ExitCode::SUCCESS),
            Some(status) => {
                eprintln!(
                    "prosa: {}",
                    t!(
                        "o app fechou ao abrir ({codigo}). Para ver o motivo:",
                        codigo = status
                    )
                );
                eprintln!("  prosa 2>&1 | tee ~/prosa.log");
                return Ok(ExitCode::FAILURE);
            }
            None => {}
        }
    }
    println!("{}", t!("Prosa aberto. Pode fechar este terminal."));
    Ok(ExitCode::SUCCESS)
}

#[cfg(not(unix))]
fn open() -> ExitCode {
    ExitCode::FAILURE
}
