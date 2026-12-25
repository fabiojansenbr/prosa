//! O comando `prosa` do pacote Linux. Cada atalho do Hyprland abre um processo, e só carregar o
//! WebKit e o GTK custaria uns 25 ms por tecla; este não liga nenhum dos dois. Sem argumentos,
//! dá lugar ao app.
#[allow(dead_code)]
#[path = "../cli.rs"]
mod cli;
#[allow(dead_code)]
#[path = "../paths.rs"]
mod paths;

use std::{env, process::ExitCode};

/// O processo continua se chamando `prosa`, que é por onde os scripts do Omarchy o procuram.
#[cfg(unix)]
const APP: &str = "../lib/prosa/prosa";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    cli::run(&args).unwrap_or_else(open)
}

#[cfg(unix)]
fn open() -> ExitCode {
    use std::{os::unix::process::CommandExt, process::Command};
    let app = env::current_exe().and_then(|exe| {
        let dir = exe.parent().unwrap_or(&exe).join(APP);
        dir.canonicalize()
    });
    let e = match app {
        Ok(app) => Command::new(app).args(env::args_os().skip(1)).exec(),
        Err(e) => e,
    };
    eprintln!("prosa: não encontrei o app instalado: {e}");
    ExitCode::FAILURE
}

#[cfg(not(unix))]
fn open() -> ExitCode {
    ExitCode::FAILURE
}
