//! Exemplo de prosa-platform para o Windows Sandbox. Veja docs/evidencias/021-editor-windows.md.
use prosa_core::platform::{Delivery, Platform};
use prosa_platform::windows::Windows;
use std::{
    env,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::DataExchange::GetClipboardSequenceNumber,
        UI::{
            Input::KeyboardAndMouse::{GetFocus, SetFocus},
            WindowsAndMessaging::{
                CreateWindowExW, DispatchMessageW, GetForegroundWindow, GetWindowTextW,
                PeekMessageW, SendMessageW, SetForegroundWindow, SetWindowTextW, TranslateMessage,
                ES_PASSWORD, ES_READONLY, MSG, PM_REMOVE, WINDOW_STYLE, WM_COPY, WM_PASTE, WM_UNDO,
                WS_BORDER, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
            },
        },
    },
};

const ORIGINAL: &str = "ação 🙂 | ação 🙂";
const SELECAO: &str = "ação 🙂";
const NOVO: &str = "café 🚀";
const RESULTADO: &str = "ação 🙂 | café 🚀";
const ANTES: &str = "sentinela 🧪";
// Mensagem Win32 de EDIT. Os índices de EM_SETSEL são em UTF-16, os da UIA são do provedor.
const EM_SETSEL: u32 = 0x00b1;

// O provedor de acessibilidade e Ctrl+V precisam da fila de mensagens do editor.
fn consultar<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    consultar_durante(f, || {})
}

fn consultar_durante<T: Send>(f: impl FnOnce() -> T + Send, mut observar: impl FnMut()) -> T {
    thread::scope(|scope| {
        let tarefa = scope.spawn(f);
        let inicio = Instant::now();
        while !tarefa.is_finished() {
            if inicio.elapsed() > Duration::from_secs(15) {
                eprintln!("Tempo esgotado no editor");
                std::process::exit(2);
            }
            let mut msg = MSG::default();
            observar();
            unsafe {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                    observar();
                }
            }
            thread::sleep(Duration::from_millis(3));
        }
        tarefa.join().unwrap()
    })
}

fn janela(x: i32) -> HWND {
    unsafe {
        CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Ensaio Prosa"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            x,
            70,
            360,
            275,
            None,
            None,
            None,
            None,
        )
        .unwrap()
    }
}

fn campo(pai: HWND, y: i32, estilo: i32) -> HWND {
    unsafe {
        CreateWindowExW(
            Default::default(),
            w!("EDIT"),
            &HSTRING::from(ORIGINAL),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(estilo as u32),
            15,
            y,
            290,
            35,
            Some(pai),
            None,
            None,
            None,
        )
        .unwrap()
    }
}

fn selecionar(pai: HWND, edit: HWND, inicio: usize, tamanho: usize) {
    unsafe {
        let _ = SetForegroundWindow(pai);
        let _ = SetFocus(Some(edit));
        assert_eq!(GetForegroundWindow(), pai, "janela sem foco");
        assert_eq!(GetFocus(), edit, "campo sem foco");
        SendMessageW(
            edit,
            EM_SETSEL,
            Some(WPARAM(inicio)),
            Some(LPARAM((inicio + tamanho) as isize)),
        );
    }
}

fn texto(edit: HWND) -> String {
    let mut buffer = [0u16; 128];
    let n = unsafe { GetWindowTextW(edit, &mut buffer) };
    String::from_utf16(&buffer[..n as usize]).unwrap()
}

fn conferir(edit: HWND, esperado: &str) {
    assert_eq!(texto(edit), esperado);
}

// Um EDIT independente lê o conteúdo com a própria colagem do Windows, sem tomar o foco.
fn clipboard(sonda: HWND) -> String {
    unsafe {
        SetWindowTextW(sonda, w!("")).unwrap();
        SendMessageW(sonda, WM_PASTE, None, None);
    }
    texto(sonda)
}

fn main() {
    assert!(
        env::var("USERNAME").as_deref() == Ok("WDAGUtilityAccount")
            && env::current_exe().unwrap() == std::path::Path::new(r"C:\EnsaioEditor\editor.exe")
            && env::args().nth(1).as_deref() == Some("--sandbox"),
        "Execute apenas no Windows Sandbox pelo roteiro de teste"
    );

    let outra = janela(410);
    let externo = campo(outra, 10, 0);
    let sonda = campo(outra, 60, 0);
    let janela = janela(30);
    let editor = campo(janela, 10, 0);
    let vizinho = campo(janela, 60, 0);
    let senha = campo(janela, 110, ES_PASSWORD);
    let leitura = campo(janela, 160, ES_READONLY);
    let tamanho = SELECAO.encode_utf16().count();
    let inicio = ORIGINAL.encode_utf16().count() - tamanho;
    let prosa = Windows::new();
    let cancelar = AtomicBool::new(false);
    consultar(|| prosa.set_clipboard(ANTES)).unwrap();
    assert_eq!(clipboard(sonda), ANTES);

    selecionar(janela, editor, inicio, tamanho);
    let alvo = consultar(|| prosa.active_target().unwrap());
    assert_eq!(alvo.id, format!("{:x}", janela.0 as usize));
    let esperado = consultar(|| prosa.editing_field(&alvo)).expect("UIA sem seleção estável");
    assert_eq!(esperado.selected, SELECAO);
    assert!(esperado.start > 0);
    assert!(consultar(|| prosa.field_matches(&alvo, Some(&esperado))));
    let colar = |campo| consultar(|| prosa.insert_checked(&alvo, NOVO, &cancelar, campo).unwrap());
    let recusar = |campo| {
        assert!(!consultar(|| prosa.field_matches(&alvo, Some(&esperado))));
        assert!(matches!(colar(campo), Delivery::NotDelivered(_)));
        for edit in [editor, vizinho, externo, senha, leitura] {
            conferir(edit, ORIGINAL);
        }
        assert_eq!(clipboard(sonda), ANTES);
    };

    selecionar(janela, editor, 0, tamanho);
    let primeira = consultar(|| prosa.editing_field(&alvo)).unwrap();
    assert_eq!(primeira.id, esperado.id);
    assert_eq!(primeira.selected, esperado.selected);
    assert_eq!(primeira.start, 0);
    recusar(Some(&esperado));

    selecionar(janela, editor, inicio, 0);
    let cursor = consultar(|| prosa.editing_field(&alvo)).unwrap();
    assert_eq!(cursor.start, esperado.start);
    assert!(cursor.selected.is_empty());
    recusar(Some(&esperado));

    selecionar(janela, vizinho, inicio, tamanho);
    let outro = consultar(|| prosa.editing_field(&alvo)).unwrap();
    assert_ne!(outro.id, esperado.id);
    assert_eq!(outro.selected, esperado.selected);
    assert_eq!(outro.start, esperado.start);
    recusar(Some(&esperado));

    selecionar(outra, externo, inicio, tamanho);
    assert!(consultar(|| prosa.editing_field(&alvo)).is_none());
    recusar(Some(&esperado));

    for protegido in [senha, leitura] {
        selecionar(janela, protegido, inicio, tamanho);
        assert!(consultar(|| prosa.editing_field(&alvo)).is_none());
        // Sem identidade prévia, a proteção deve vir do próprio controle.
        recusar(None);
    }

    selecionar(janela, editor, inicio, tamanho);
    // Só cancelar depois de ler o texto temporário, antes de servir a nova consulta da UIA.
    let sequencia = unsafe { GetClipboardSequenceNumber() };
    let interromper = AtomicBool::new(false);
    let resultado = consultar_durante(
        || prosa.insert_checked(&alvo, NOVO, &interromper, Some(&esperado)),
        || {
            if !interromper.load(Ordering::Relaxed)
                && unsafe { GetClipboardSequenceNumber() } != sequencia
                && clipboard(sonda) == NOVO
            {
                interromper.store(true, Ordering::Relaxed);
            }
        },
    );
    assert!(interromper.load(Ordering::Relaxed), "preparo não observado");
    assert!(matches!(resultado, Err(prosa_core::Error::Cancelled)));
    conferir(editor, ORIGINAL);
    assert_eq!(clipboard(sonda), ANTES);

    assert_eq!(colar(Some(&esperado)), Delivery::Pasted);
    conferir(editor, RESULTADO);
    assert_eq!(clipboard(sonda), ANTES);
    unsafe {
        SendMessageW(editor, WM_UNDO, None, None);
    }
    conferir(editor, ORIGINAL);

    // Simular uma cópia alheia durante a espera de leitura, sem usar o mutex do Prosa.
    selecionar(janela, editor, inicio, tamanho);
    let mut copiou = false;
    let entrega = consultar_durante(
        || prosa.insert_checked(&alvo, NOVO, &cancelar, Some(&esperado)),
        || {
            if !copiou && texto(editor) == RESULTADO && clipboard(sonda) == NOVO {
                unsafe {
                    SendMessageW(
                        vizinho,
                        EM_SETSEL,
                        Some(WPARAM(0)),
                        Some(LPARAM(tamanho as isize)),
                    );
                    SendMessageW(vizinho, WM_COPY, None, None);
                }
                copiou = clipboard(sonda) == SELECAO;
            }
        },
    );
    assert!(copiou, "cópia concorrente não observada");
    assert_eq!(entrega.unwrap(), Delivery::Pasted);
    conferir(editor, RESULTADO);
    assert_eq!(clipboard(sonda), SELECAO);
    println!("OK - restauracao, cancelamento e copia concorrente");
    println!("OK - 6 recusas, colagem Unicode e desfazer");
}
