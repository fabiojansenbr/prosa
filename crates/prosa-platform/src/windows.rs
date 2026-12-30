//! Windows: UI Automation para ler foco e seleção, área de transferência com SendInput para
//! inserir, ganchos de baixo nível para os atalhos, mudo por sessão de áudio.
use crate::keys::{Feed, Key};
use prosa_core::{
    config::Shortcuts,
    platform::{Delivery, EditField, HotkeyEvent, Permissions, Platform, Target},
    Error, Result,
};
use prosa_i18n::{nt, t};
use std::{
    cell::RefCell,
    env, fs,
    mem::size_of,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Mutex, PoisonError,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::{
    core::{w, Interface, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{
            CloseHandle, GlobalFree, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HANDLE, HGLOBAL, HWND,
            LPARAM, LRESULT, WPARAM,
        },
        Media::Audio::{
            eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
            ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
        },
        Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
                COINIT_MULTITHREADED,
            },
            DataExchange::{
                CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
                GetClipboardOwner, GetClipboardSequenceNumber, OpenClipboard,
                RegisterClipboardFormatW, SetClipboardData,
            },
            Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE},
            Registry::{
                RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
                RRF_RT_REG_SZ,
            },
            Threading::{
                GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, OpenProcess,
                OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
        UI::{
            Accessibility::{
                CUIAutomation8, IUIAutomation2, IUIAutomationElement, IUIAutomationTextPattern,
                IUIAutomationValuePattern, UIA_ButtonControlTypeId, UIA_ComboBoxControlTypeId,
                UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_HyperlinkControlTypeId,
                UIA_ImageControlTypeId, UIA_ListItemControlTypeId, UIA_TextPatternId,
                UIA_TreeItemControlTypeId, UIA_ValuePatternId,
            },
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
                KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL,
                VK_INSERT, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU,
                VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_V,
            },
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                CallNextHookEx, CreateWindowExW, DestroyWindow, DispatchMessageW, EnumChildWindows,
                GetClassNameW, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
                MsgWaitForMultipleObjectsEx, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
                UnhookWindowsHookEx, HC_ACTION, HWND_MESSAGE, KBDLLHOOKSTRUCT, LLKHF_EXTENDED,
                LLKHF_INJECTED, LLKHF_UP, LLMHF_INJECTED, MSG, MSLLHOOKSTRUCT, MWMO_INPUTAVAILABLE,
                PM_NOREMOVE, PM_REMOVE, QS_ALLINPUT, SW_SHOWNORMAL, WH_KEYBOARD_LL, WH_MOUSE_LL,
                WM_MBUTTONDOWN, WM_MBUTTONUP, WM_QUIT, WM_XBUTTONDOWN, WM_XBUTTONUP,
            },
        },
    },
};

/// Tempo para o app de destino ler a área de transferência antes de ela ser devolvida.
const READ_TIME: Duration = Duration::from_millis(500);
const LOST_FOCUS: &str = nt!("a janela de origem perdeu o foco");
const CF_UNICODETEXT: u32 = 13;
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_NAME: PCWSTR = w!("Prosa");
const MIC_CONSENT: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone";
/// Código sem função, usado para que soltar Alt ou Win não abra menu.
const VK_NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
/// Varredura do Ctrl que o Windows inventa ao pressionar AltGr.
const ALTGR_CONTROL_SCAN: u32 = 0x21D;
const MODIFIERS: [VIRTUAL_KEY; 8] = [
    VK_LSHIFT,
    VK_RSHIFT,
    VK_LCONTROL,
    VK_RCONTROL,
    VK_LMENU,
    VK_RMENU,
    VK_LWIN,
    VK_RWIN,
];

const TERMINALS: &[&str] = &[
    "windowsterminal.exe",
    "openconsole.exe",
    "conhost.exe",
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "wsl.exe",
    "mintty.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "ghostty.exe",
    "rio.exe",
    "hyper.exe",
    "tabby.exe",
    "warp.exe",
];

/// Uma troca da área de transferência por vez: duas em paralelo devolveriam a errada.
static CLIPBOARD: Mutex<()> = Mutex::new(());

/// O app não tem console próprio; sem isto, `prosa status` no terminal não mostraria nada.
pub fn attach_console() {
    use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

#[derive(Default)]
pub struct Windows;

impl Windows {
    pub fn new() -> Self {
        Self
    }
}

impl Platform for Windows {
    fn active_target(&self) -> Result<Target> {
        let window = unsafe { GetForegroundWindow() };
        if window.is_invalid() {
            return Ok(Target::default());
        }
        let app = process_name(content_process(window)).unwrap_or_default();
        Ok(Target {
            id: window_id(window),
            title: window_title(window),
            terminal: TERMINALS.contains(&app.as_str()),
            app,
            editable: on_com_thread(|| focused_element().and_then(|(_, e)| editable(&e))),
        })
    }

    fn selected_text(&self, target: &Target) -> Result<Option<String>> {
        if window_id(unsafe { GetForegroundWindow() }) != target.id {
            return Ok(None);
        }
        Ok(on_com_thread(|| {
            let (automation, element) = focused_element()?;
            selection(&automation, element)
        }))
    }

    fn editing_field(&self, target: &Target) -> Option<EditField> {
        if target.terminal
            || target.editable == Some(false)
            || target.app.is_empty()
            || target.id.is_empty()
        {
            return None;
        }
        let target = target.clone();
        on_com_thread(move || unsafe {
            let window = GetForegroundWindow();
            if window.is_invalid() || window_id(window) != target.id {
                return None;
            }
            let pid = content_process(window);
            if pid == 0 || process_name(pid)? != target.app {
                return None;
            }
            let (automation, element) = focused_element()?;
            let id = editing_id(&automation, &element, window, pid)?;
            let pattern = element
                .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .ok()?;
            let (start, selected) = editing_range(&pattern)?;
            // O provedor pode demorar. Confirme o intervalo e o foco depois da leitura.
            let (next_start, next_text) = editing_range(&pattern)?;
            let focused = automation.GetFocusedElement().ok()?;
            if next_start != start
                || next_text != selected
                || editing_id(&automation, &focused, window, pid)? != id
                || content_process(window) != pid
                || GetForegroundWindow() != window
            {
                return None;
            }
            Some(EditField {
                id,
                start,
                selected,
            })
        })
    }

    fn field_text(&self, target: &Target) -> Result<Option<String>> {
        if window_id(unsafe { GetForegroundWindow() }) != target.id {
            return Ok(None);
        }
        Ok(on_com_thread(|| {
            let (_, element) = focused_element()?;
            field_text(&element)
        }))
    }

    fn insert_checked(
        &self,
        target: &Target,
        text: &str,
        cancel: &AtomicBool,
        expected: Option<&prosa_core::platform::EditField>,
    ) -> Result<Delivery> {
        let refuse = |why: &str| Ok(Delivery::NotDelivered(why.into()));
        let window =
            || Some(unsafe { GetForegroundWindow() }).filter(|w| window_id(*w) == target.id);
        let _turn = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(origin) = window() else {
            return refuse(prosa_i18n::text(LOST_FOCUS));
        };
        // O Windows descarta em silêncio as teclas enviadas a um programa mais privilegiado.
        if elevated(process_of(origin)) && !elevated(unsafe { GetCurrentProcessId() }) {
            return refuse(t!("o app foi aberto como administrador"));
        }
        let obstacle = || {
            let why =
                on_com_thread(|| focused_element().and_then(|(_, e)| refusal(&e))).or_else(|| {
                    (!self.field_matches(target, expected)).then(|| prosa_i18n::text(LOST_FOCUS))
                });
            // Por último: ler o campo pode demorar, e a janela pode mudar enquanto isso.
            window().map_or(Some(prosa_i18n::text(LOST_FOCUS)), |_| why)
        };
        let chord = paste_chord(target.terminal, &target.app, &window_class(origin));
        deliver(text, cancel, obstacle, release_modifiers, || {
            press(chord)?;
            thread::sleep(Duration::from_millis(60));
            let lost = window().is_none();
            thread::sleep(READ_TIME);
            Ok(lost.then(|| prosa_i18n::text(LOST_FOCUS)))
        })
    }

    fn set_clipboard(&self, text: &str) -> Result<()> {
        let _turn = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        replace_clipboard(text)
    }

    fn mute_others(&self) -> Result<Box<dyn Send>> {
        let (ready, started) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        // As interfaces de áudio nascem e morrem na mesma thread, que espera o guarda cair.
        let worker = thread::Builder::new()
            .name("prosa-mudo".into())
            .spawn(move || {
                let _com = Com::start();
                let muted = mute_sessions(&state_file());
                let _ = ready.send(muted.as_ref().map(|_| ()).map_err(|e| e.message()));
                let _ = released.recv();
                let restored = muted.into_iter().flatten().filter_map(|(id, session)| {
                    // Falha se o app já fechou; o Windows o reabriria mudo.
                    unsafe { session.SetMute(false, std::ptr::null()) }.ok()?;
                    id
                });
                forget_muted(&state_file(), &restored.collect::<Vec<_>>());
            })
            .map_err(|e| {
                Error::NotConfigured(t!("silenciar outros apps ({motivo})", motivo = e))
            })?;
        let guard = Worker {
            stop: Some(Box::new(move || drop(release))),
            thread: Some(worker),
        };
        match started.recv() {
            Ok(Ok(())) => Ok(Box::new(guard)),
            Ok(Err(why)) => Err(Error::NotConfigured(t!(
                "silenciar outros apps ({motivo})",
                motivo = why
            ))),
            Err(_) => Err(Error::NotConfigured(t!("silenciar outros apps").into())),
        }
    }

    fn recover_audio(&self) {
        let file = state_file();
        let noted = muted_apps(&file);
        if noted.is_empty() {
            return;
        }
        on_com_thread(move || {
            let mut found = vec![];
            for (_, id, session) in sessions().ok()? {
                let Some(id) = id.filter(|id| noted.contains(id)) else {
                    continue;
                };
                if unsafe { session.SetMute(false, std::ptr::null()) }.is_ok() {
                    found.push(id);
                }
            }
            // Os apps fechados agora ficam para a próxima vez.
            forget_muted(&file, &found);
            Some(())
        });
    }

    fn listen(
        &self,
        shortcuts: &Shortcuts,
        on: Box<dyn Fn(HotkeyEvent) + Send + Sync>,
    ) -> Result<Box<dyn Send>> {
        let feed = Feed::new(shortcuts, on)?;
        if feed.matcher().uses_key("Fn") {
            let why = t!("a tecla Fn não chega aos programas no Windows; escolha outro atalho");
            return Err(Error::NotConfigured(why.into()));
        }
        let fail =
            |why: String| Error::NotConfigured(t!("escuta de atalhos ({motivo})", motivo = why));
        let (ready, started) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("prosa-teclado".into())
            .spawn(move || run_hooks(feed, &ready))
            .map_err(|e| fail(e.to_string()))?;
        match started.recv() {
            Ok(Ok(id)) => Ok(Box::new(Worker {
                stop: Some(Box::new(move || {
                    let _ = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) };
                })),
                thread: Some(worker),
            })),
            Ok(Err(e)) => Err(fail(e.message())),
            Err(_) => Err(fail(t!("a thread encerrou").into())),
        }
    }

    fn permissions(&self) -> Permissions {
        let allowed = |key: &str| Some(registry_text(key, "Value")? != "Deny");
        let desktop_apps = format!("{MIC_CONSENT}\\NonPackaged");
        Permissions {
            microphone: allowed(MIC_CONSENT)
                .map(|all| all && allowed(&desktop_apps).unwrap_or(true)),
            accessibility: None,
            selection: true,
        }
    }

    fn request_permissions(&self) {
        // Não há pedido por programa para apps de desktop: resta mostrar a chave certa.
        if self.permissions().microphone == Some(false) {
            shell_open("ms-settings:privacy-microphone");
        }
    }

    fn open_url(&self, url: &str) -> Result<()> {
        // ShellExecute também abre programas; daqui só saem endereços da web.
        let lower = url.to_ascii_lowercase();
        let web = lower.starts_with("https://") || lower.starts_with("http://");
        (web && shell_open(url))
            .then_some(())
            .ok_or_else(|| Error::NotConfigured(t!("endereço inválido ({url})", url = url)))
    }

    fn set_autostart(&self, on: bool) -> Result<()> {
        let fail =
            |why: String| Error::NotConfigured(t!("início automático ({motivo})", motivo = why));
        let status = if on {
            let exe = std::env::current_exe().map_err(|e| fail(e.to_string()))?;
            let command = utf16_bytes(&autostart_command(&exe));
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN_KEY,
                    RUN_NAME,
                    REG_SZ.0,
                    Some(command.as_ptr().cast()),
                    command.len() as u32,
                )
            }
        } else {
            match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_NAME) } {
                ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
                other => other,
            }
        };
        status.ok().map_err(|e| fail(e.message()))
    }
}

/// `--hidden` abre só na bandeja.
fn autostart_command(exe: &Path) -> String {
    format!("\"{}\" --hidden", exe.display())
}

/// Thread auxiliar encerrada junto com o guarda.
struct Worker {
    stop: Option<Box<dyn FnOnce() + Send>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Com(bool);

impl Com {
    fn start() -> Self {
        Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

/// Um app travado não pode travar o Prosa: a consulta tem thread e prazo próprios.
fn on_com_thread<T: Send + 'static>(ask: impl FnOnce() -> Option<T> + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("prosa-foco".into())
        .spawn(move || {
            let _com = Com::start();
            let _ = tx.send(ask());
        })
        .ok()?;
    rx.recv_timeout(Duration::from_millis(1200)).ok().flatten()
}

fn shell_open(what: &str) -> bool {
    let what = HSTRING::from(what);
    let result = unsafe { ShellExecuteW(None, w!("open"), &what, None, None, SW_SHOWNORMAL) };
    // Por compatibilidade antiga, valores até 32 são códigos de erro.
    result.0 as usize > 32
}

fn registry_text(key: &str, name: &str) -> Option<String> {
    let mut buffer = [0u16; 512];
    let mut size = size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS).then(|| until_nul(&buffer))
}

fn until_nul(text: &[u16]) -> String {
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

// Janela e processo

fn window_id(window: HWND) -> String {
    format!("{:x}", window.0 as usize)
}

fn window_title(window: HWND) -> String {
    let mut buffer = [0u16; 512];
    let len = unsafe { GetWindowTextW(window, &mut buffer) };
    String::from_utf16_lossy(&buffer[..len.max(0) as usize])
}

fn window_class(window: HWND) -> String {
    let mut buffer = [0u16; 256];
    let len = unsafe { GetClassNameW(window, &mut buffer) };
    String::from_utf16_lossy(&buffer[..len.max(0) as usize])
}

fn process_of(window: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid
}

/// Apps da loja vivem dentro de uma moldura de outro processo; o conteúdo é uma janela filha.
fn content_process(window: HWND) -> u32 {
    unsafe extern "system" fn other_process(child: HWND, found: LPARAM) -> BOOL {
        let found = unsafe { &mut *(found.0 as *mut u32) };
        let pid = process_of(child);
        let keep_looking = pid == *found;
        *found = pid;
        keep_looking.into()
    }
    let mut pid = process_of(window);
    if window_class(window) == "ApplicationFrameWindow" {
        let found = LPARAM(&raw mut pid as isize);
        let _ = unsafe { EnumChildWindows(Some(window), Some(other_process), found) };
    }
    pid
}

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn open_process(pid: u32) -> Option<Owned> {
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }
        .ok()
        .map(Owned)
}

fn process_name(pid: u32) -> Option<String> {
    let process = open_process(pid)?;
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
    }
    .ok()?;
    let path = String::from_utf16_lossy(&buffer[..len as usize]).to_lowercase();
    path.rsplit('\\').next().map(str::to_owned)
}

/// Na dúvida responde que sim: o Windows só esconde o token de quem tem mais privilégio.
fn elevated(pid: u32) -> bool {
    let read = || unsafe {
        let own;
        let process = if pid == GetCurrentProcessId() {
            GetCurrentProcess()
        } else {
            own = open_process(pid)?;
            own.0
        };
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let token = Owned(token);
        let mut info = TOKEN_ELEVATION::default();
        let mut size = size_of::<TOKEN_ELEVATION>() as u32;
        GetTokenInformation(
            token.0,
            TokenElevation,
            Some((&raw mut info).cast()),
            size,
            &mut size,
        )
        .ok()?;
        Some(info.TokenIsElevated != 0)
    };
    read().unwrap_or(true)
}

// Foco e seleção

fn focused_element() -> Option<(IUIAutomation2, IUIAutomationElement)> {
    unsafe {
        let automation: IUIAutomation2 =
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL).ok()?;
        let _ = automation.SetConnectionTimeout(500);
        let _ = automation.SetTransactionTimeout(500);
        let element = automation.GetFocusedElement().ok()?;
        Some((automation, element))
    }
}

fn is_password(element: &IUIAutomationElement) -> bool {
    unsafe { element.CurrentIsPassword() }.is_ok_and(|p| p.as_bool())
}

fn refusal(element: &IUIAutomationElement) -> Option<&'static str> {
    if is_password(element) {
        return Some(t!("o cursor está num campo de senha"));
    }
    (editable(element) == Some(false)).then_some(t!("o cursor não está num campo que aceite texto"))
}

fn editable(element: &IUIAutomationElement) -> Option<bool> {
    if is_password(element) {
        return Some(false);
    }
    unsafe {
        let value = element
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .and_then(|v| v.CurrentIsReadOnly());
        let kind = element.CurrentControlType().ok()?;
        let read_only = value.ok().map(|r| r.as_bool());
        #[allow(non_upper_case_globals)]
        match kind {
            UIA_EditControlTypeId | UIA_DocumentControlTypeId | UIA_ComboBoxControlTypeId => {
                read_only.map(|r| !r)
            }
            UIA_ButtonControlTypeId
            | UIA_HyperlinkControlTypeId
            | UIA_ImageControlTypeId
            | UIA_ListItemControlTypeId
            | UIA_TreeItemControlTypeId => Some(false),
            _ => None,
        }
    }
}

/// Só o campo focado pode fornecer o intervalo. Os pais servem apenas para localizar o HWND.
fn editing_id(
    automation: &IUIAutomation2,
    element: &IUIAutomationElement,
    window: HWND,
    pid: u32,
) -> Option<String> {
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GA_ROOT};
    unsafe {
        if u32::try_from(element.CurrentProcessId().ok()?).ok()? != pid
            || !element.CurrentHasKeyboardFocus().ok()?.as_bool()
            || !element.CurrentIsEnabled().ok()?.as_bool()
            || element.CurrentIsPassword().ok()?.as_bool()
            || editable(element) != Some(true)
        {
            return None;
        }
        let walker = automation.RawViewWalker().ok()?;
        let mut current = element.clone();
        for _ in 0..32 {
            let hwnd = current.CurrentNativeWindowHandle().ok()?;
            if !hwnd.is_invalid() {
                if GetAncestor(hwnd, GA_ROOT) != window || GetForegroundWindow() != window {
                    return None;
                }
                return runtime_id(element, pid);
            }
            current = walker.GetParentElement(&current).ok()?;
        }
        None
    }
}

fn runtime_id(element: &IUIAutomationElement, pid: u32) -> Option<String> {
    use windows::{
        core::HRESULT,
        Win32::System::{
            Com::SAFEARRAY,
            Variant::{VARENUM, VT_I4},
        },
    };
    // O crate usa Com sem a feature Ole. O SAFEARRAY devolvido por GetRuntimeId é nosso.
    #[link(name = "oleaut32")]
    unsafe extern "system" {
        fn SafeArrayDestroy(array: *mut SAFEARRAY) -> HRESULT;
        fn SafeArrayGetVartype(array: *const SAFEARRAY, vt: *mut VARENUM) -> HRESULT;
        fn SafeArrayGetElement(array: *mut SAFEARRAY, index: *const i32, out: *mut i32) -> HRESULT;
    }
    struct RuntimeId(*mut SAFEARRAY);
    impl Drop for RuntimeId {
        fn drop(&mut self) {
            let _ = unsafe { SafeArrayDestroy(self.0) };
        }
    }
    unsafe {
        let raw = element.GetRuntimeId().ok()?;
        let array = raw.as_ref()?;
        let _owner = RuntimeId(raw);
        // UIA entrega um vetor de inteiros de 32 bits. Não aceite identificadores parciais.
        let mut vt = VARENUM::default();
        if SafeArrayGetVartype(raw, &mut vt).is_err()
            || vt != VT_I4
            || array.cDims != 1
            || array.cbElements != 4
        {
            return None;
        }
        let bounds = array.rgsabound[0];
        runtime_key(pid, bounds.lLbound, bounds.cElements, |index| {
            let mut part = 0;
            SafeArrayGetElement(raw, &index, &mut part)
                .is_ok()
                .then_some(part)
        })
    }
}

fn runtime_key(
    pid: u32,
    first: i32,
    count: u32,
    mut read: impl FnMut(i32) -> Option<i32>,
) -> Option<String> {
    if !(1..=128).contains(&count) {
        return None;
    }
    let parts = (0..count)
        .map(|i| read(first.checked_add(i as i32)?))
        .collect::<Option<Vec<_>>>()?;
    Some(format!("{pid}:{parts:?}"))
}

const MAX_EDIT_UNITS: usize = 32_768;

fn editing_text(order: i32, text: &[u16]) -> Option<String> {
    // Um intervalo não vazio sem texto (ex.: objeto incorporado) não é um cursor.
    if order > 0
        || (order == 0) != text.is_empty()
        || text.len() > MAX_EDIT_UNITS
        || text.contains(&0)
    {
        return None;
    }
    String::from_utf16(text).ok()
}

fn editing_range(pattern: &IUIAutomationTextPattern) -> Option<(usize, String)> {
    use windows::Win32::UI::Accessibility::{
        SupportedTextSelection_Multiple, SupportedTextSelection_Single,
        TextPatternRangeEndpoint_End as end, TextPatternRangeEndpoint_Start as start,
        TextUnit_Character,
    };
    const MAX_OFFSET: i32 = 1_000_000;
    unsafe {
        let support = pattern.SupportedTextSelection().ok()?;
        if support != SupportedTextSelection_Single && support != SupportedTextSelection_Multiple {
            return None;
        }
        let ranges = pattern.GetSelection().ok()?;
        if ranges.Length().ok()? != 1 {
            return None;
        }
        let range = ranges.GetElement(0).ok()?;
        let order = range.CompareEndpoints(start, &range, end).ok()?;
        let text = range.GetText(MAX_EDIT_UNITS as i32 + 1).ok()?;
        let selected = editing_text(order, &text)?;

        // CompareEndpoints só garante o sinal. Conte unidades UIA em uma cópia, sem ler o
        // prefixo do documento, e exija que a volta chegue exatamente à seleção original.
        let doc = pattern.DocumentRange().ok()?;
        let probe = range.Clone().ok()?;
        let moved = probe
            .MoveEndpointByUnit(start, TextUnit_Character, -MAX_OFFSET)
            .ok()?;
        let offset = moved.checked_neg()?;
        if !(0..=MAX_OFFSET).contains(&offset)
            || probe.CompareEndpoints(start, &doc, start).ok()? != 0
        {
            return None;
        }
        if (offset > 0
            && probe
                .MoveEndpointByUnit(start, TextUnit_Character, offset)
                .ok()?
                != offset)
            || !probe.Compare(&range).ok()?.as_bool()
        {
            return None;
        }
        Some((offset as usize, selected))
    }
}

fn field_text(element: &IUIAutomationElement) -> Option<String> {
    /// Folga sobre o que `learned_words` aceita comparar.
    const MAX_CHARS: i32 = 60_000;
    if is_password(element) {
        return None;
    }
    unsafe {
        let text = element.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId);
        let text = text.and_then(|p| p.DocumentRange()?.GetText(MAX_CHARS));
        text.or_else(|_| {
            element
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)?
                .CurrentValue()
        })
        .ok()
        .map(|t| String::from_utf16_lossy(&t))
    }
}

fn selection(automation: &IUIAutomation2, element: IUIAutomationElement) -> Option<String> {
    if is_password(&element) {
        return None;
    }
    unsafe {
        // Em páginas, o foco pode estar num item interno; o texto pertence ao documento acima.
        let walker = automation.ControlViewWalker().ok()?;
        let mut current = element;
        for _ in 0..6 {
            let pattern =
                current.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId);
            if let Ok(pattern) = pattern {
                let ranges = pattern.GetSelection().ok()?;
                let parts: Vec<String> = (0..ranges.Length().ok()?)
                    .filter_map(|i| ranges.GetElement(i).ok()?.GetText(-1).ok())
                    .map(|t| String::from_utf16_lossy(&t))
                    .collect();
                let text = parts.join("\n");
                return (!text.trim().is_empty()).then_some(text);
            }
            current = walker.GetParentElement(&current).ok()?;
        }
        None
    }
}

// Área de transferência

fn clipboard_error(e: windows::core::Error) -> Error {
    Error::Insert(t!("área de transferência ({motivo})", motivo = e.message()))
}

// Com um HWND nulo, EmptyClipboard deixa a área sem dono e SetClipboardData
// pode falhar. A janela só recebe mensagens, sem aparecer ou tomar o foco.
struct ClipboardWindow(HWND);

impl ClipboardWindow {
    fn new() -> Result<Self> {
        unsafe {
            CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!(""),
                Default::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .map(Self)
        .map_err(clipboard_error)
    }

    /// Outro programa pode estar com ela aberta por um instante.
    fn open(&self) -> Result<Clipboard<'_>> {
        let deadline = Instant::now() + Duration::from_millis(400);
        loop {
            match unsafe { OpenClipboard(Some(self.0)) } {
                Ok(()) => return Ok(Clipboard { _window: self }),
                Err(e) if Instant::now() >= deadline => return Err(clipboard_error(e)),
                Err(_) => thread::sleep(Duration::from_millis(15)),
            }
        }
    }

    fn still_ours(&self, sequence: u32) -> bool {
        unsafe {
            sequence != 0
                && GetClipboardOwner().ok() == Some(self.0)
                && GetClipboardSequenceNumber() == sequence
        }
    }
}

impl Drop for ClipboardWindow {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

struct Clipboard<'a> {
    _window: &'a ClipboardWindow,
}

impl Drop for Clipboard<'_> {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn utf16_bytes(text: &str) -> Vec<u8> {
    let units = text.encode_utf16().chain([0]);
    units.flat_map(u16::to_le_bytes).collect()
}

/// Formatos cujo conteúdo é um bloco de memória. Os demais (bitmap, paleta, metarquivo) são
/// objetos gráficos; das imagens, o Windows refaz esses a partir do CF_DIB salvo aqui.
fn is_memory_format(format: u32) -> bool {
    !matches!(format, 2 | 3 | 9 | 14 | 0x80..=0x8E | 0x200..=0x3FF)
}

type Saved = Vec<(u32, Vec<u8>)>;

/// Exige a área de transferência aberta.
fn save() -> Saved {
    let mut saved = vec![];
    let mut format = 0;
    loop {
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            return saved;
        }
        if is_memory_format(format) {
            if let Some(data) = get(format) {
                saved.push((format, data));
            }
        }
    }
}

fn get(format: u32) -> Option<Vec<u8>> {
    unsafe {
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let size = GlobalSize(memory);
        let data = GlobalLock(memory).cast::<u8>();
        if data.is_null() {
            return None;
        }
        let copy = std::slice::from_raw_parts(data, size).to_vec();
        let _ = GlobalUnlock(memory);
        Some(copy)
    }
}

fn put(format: u32, data: &[u8]) -> Result<()> {
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1)).map_err(clipboard_error)?;
        let to = GlobalLock(memory).cast::<u8>();
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), to, data.len());
            let _ = GlobalUnlock(memory);
            // Aceito, o bloco passa a ser do sistema.
            match SetClipboardData(format, Some(HANDLE(memory.0))) {
                Ok(_) => return Ok(()),
                Err(e) => {
                    let _ = GlobalFree(Some(memory));
                    return Err(clipboard_error(e));
                }
            }
        }
        let _ = GlobalFree(Some(memory));
        Err(Error::Insert(
            t!("área de transferência (sem memória)").into(),
        ))
    }
}

fn replace_clipboard(text: &str) -> Result<()> {
    let window = ClipboardWindow::new()?;
    let _open = window.open()?;
    unsafe { EmptyClipboard() }.map_err(clipboard_error)?;
    put(CF_UNICODETEXT, &utf16_bytes(text))
}

/// Põe `text` na área de transferência, executa `paste` e devolve o conteúdo anterior, a
/// menos que alguém tenha copiado outra coisa nesse meio-tempo.
fn borrow_clipboard<T>(
    text: &str,
    paste: impl FnOnce(&dyn Fn() -> bool) -> Result<T>,
) -> Result<T> {
    let window = ClipboardWindow::new()?;
    let (saved, filled) = {
        let _open = window.open()?;
        let saved = save();
        unsafe { EmptyClipboard() }.map_err(clipboard_error)?;
        // Fora do histórico (Win+V) e da sincronização entre aparelhos.
        for (name, value) in [
            (w!("ExcludeClipboardContentFromMonitorProcessing"), 1u32),
            (w!("CanIncludeInClipboardHistory"), 0),
            (w!("CanUploadToCloudClipboard"), 0),
        ] {
            let _ = put(
                unsafe { RegisterClipboardFormatW(name) },
                &value.to_le_bytes(),
            );
        }
        (saved, put(CF_UNICODETEXT, &utf16_bytes(text)))
    };
    // Depois de fechar, o Windows pode ter sintetizado formatos adicionais.
    // Uma cópia feita por outro aplicativo nesse intervalo já terá outro dono.
    let sequence = unsafe { GetClipboardSequenceNumber() };
    let ours = || window.still_ours(sequence);
    let result = filled.and_then(|()| paste(&ours));
    if ours() {
        // Abrir pode levar até 400 ms. Conferir de novo sob exclusão mútua
        // antes de apagar qualquer coisa que possa ter sido copiada na espera.
        if let Ok(_open) = window.open() {
            if ours() && unsafe { EmptyClipboard() }.is_ok() {
                for (format, data) in saved {
                    let _ = put(format, &data);
                }
            }
        }
    }
    result
}

/// Copiar o conteúdo anterior e esperar os modificadores (`ready`) pode demorar: o foco e o
/// cancelamento são conferidos antes disso e de novo logo antes de colar.
fn deliver(
    text: &str,
    cancel: &AtomicBool,
    obstacle: impl Fn() -> Option<&'static str>,
    ready: impl FnOnce() -> Result<()>,
    paste: impl FnOnce() -> Result<Option<&'static str>>,
) -> Result<Delivery> {
    let check = || match (obstacle(), cancel.load(Ordering::Relaxed)) {
        (_, true) => Err(Error::Cancelled),
        (why, false) => Ok(why),
    };
    let problem = match check()? {
        None => borrow_clipboard(text, |ours| {
            ready()?;
            match check()? {
                None if !ours() => Ok(Some(t!("a área de transferência não aceitou o texto"))),
                None => paste(),
                why => Ok(why),
            }
        })?,
        why => why,
    };
    Ok(problem.map_or(Delivery::Pasted, |why| Delivery::NotDelivered(why.into())))
}

// Teclas enviadas

/// Console clássico e mintty não aceitam Ctrl+Shift+V de fábrica, mas todos aceitam Shift+Insert.
fn paste_chord(terminal: bool, app: &str, class: &str) -> &'static [VIRTUAL_KEY] {
    if class == "ConsoleWindowClass" || app == "mintty.exe" {
        &[VK_SHIFT, VK_INSERT]
    } else if terminal {
        &[VK_CONTROL, VK_SHIFT, VK_V]
    } else {
        &[VK_CONTROL, VK_V]
    }
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0.into()) < 0 }
}

fn input(key: VIRTUAL_KEY, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if [VK_INSERT, VK_RMENU, VK_RCONTROL, VK_LWIN, VK_RWIN].contains(&key) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<()> {
    let sent = unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
    (sent as usize == inputs.len())
        .then_some(())
        .ok_or_else(|| Error::Insert(t!("o Windows bloqueou a tecla de colar").into()))
}

fn press(chord: &[VIRTUAL_KEY]) -> Result<()> {
    let down = chord.iter().map(|&k| input(k, false));
    let up = chord.iter().rev().map(|&k| input(k, true));
    send(&down.chain(up).collect::<Vec<_>>())
}

/// Um Alt ainda pressionado transformaria Ctrl+V em outro atalho. Espera o usuário soltar;
/// se ele não soltar, solta por ele.
fn release_modifiers() -> Result<()> {
    let deadline = Instant::now() + Duration::from_millis(400);
    loop {
        let held: Vec<_> = MODIFIERS.into_iter().filter(|&k| is_down(k)).collect();
        if held.is_empty() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            // A tecla neutra no meio evita que o Alt solto abra o menu da janela.
            let mut inputs = vec![input(VK_NOTHING, false), input(VK_NOTHING, true)];
            inputs.extend(held.into_iter().map(|k| input(k, true)));
            return send(&inputs);
        }
        thread::sleep(Duration::from_millis(15));
    }
}

// Atalhos

struct Hooks {
    feed: Feed,
    /// Código virtual de cada tecla pressionada, para conferir com o sistema.
    codes: Vec<(Key, u32)>,
    /// Um atalho valeu desde que o Alt ou o Win foi apertado.
    used_menu_key: bool,
    is_down: fn(VIRTUAL_KEY) -> bool,
}

thread_local! {
    static HOOKS: RefCell<Option<Hooks>> = const { RefCell::new(None) };
}

impl Hooks {
    fn new(feed: Feed, is_down: fn(VIRTUAL_KEY) -> bool) -> Self {
        Self {
            feed,
            codes: vec![],
            used_menu_key: false,
            is_down,
        }
    }

    /// Devolve `true` se o evento não deve seguir para o app em foco: Alt+Espaço abriria o menu
    /// da janela, e o botão lateral do mouse voltaria a página.
    fn event(&mut self, key: Key, code: u32, down: bool) -> bool {
        let (codes, is_down) = (&self.codes, self.is_down);
        // O estado do sistema não registra a tecla que foi retida.
        let matcher = self.feed.matcher();
        let held = codes.iter().map(|(k, _)| *k);
        let kept: Vec<Key> = held.filter(|&k| matcher.taken(k)).collect();
        self.feed.sync(|k| {
            k == key
                || kept.contains(&k)
                || codes
                    .iter()
                    .any(|(c, vk)| *c == k && is_down(VIRTUAL_KEY(*vk as u16)))
        });
        self.codes.retain(|(k, _)| *k != key);
        if down {
            self.codes.push((key, code));
        }
        let taken = self.feed.key(key, down);
        self.used_menu_key |= self.feed.matcher().engaged();
        if !down && opens_menu(key) && std::mem::take(&mut self.used_menu_key) {
            // Outra tecla antes de o Alt (ou Win) subir impede a abertura do menu.
            let _ = press(&[VK_NOTHING]);
        }
        taken
    }
}

fn opens_menu(key: Key) -> bool {
    matches!(key, Key::Named(n) if n.starts_with("Alt") || n.starts_with("Meta"))
}

fn dispatch(key: Key, code: u32, down: bool) -> bool {
    HOOKS.with(|h| match h.try_borrow_mut() {
        Ok(mut h) => h.as_mut().is_some_and(|h| h.event(key, code, down)),
        Err(_) => false,
    })
}

unsafe extern "system" fn on_key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let e = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        let injected = e.flags.contains(LLKHF_INJECTED);
        if !injected && e.scanCode != ALTGR_CONTROL_SCAN {
            let key = Key::from_windows(e.vkCode, e.scanCode, e.flags.contains(LLKHF_EXTENDED));
            if dispatch(key, e.vkCode, !e.flags.contains(LLKHF_UP)) {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

unsafe extern "system" fn on_mouse(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let message = w.0 as u32;
    let button = matches!(
        message,
        WM_MBUTTONDOWN | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP
    );
    if code == HC_ACTION as i32 && button {
        let e = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
        if e.flags & LLMHF_INJECTED == 0 {
            let (number, vk) = match (message, e.mouseData >> 16) {
                (WM_MBUTTONDOWN | WM_MBUTTONUP, _) => (3, 0x04),
                (_, 1) => (4, 0x05),
                _ => (5, 0x06),
            };
            let down = matches!(message, WM_MBUTTONDOWN | WM_XBUTTONDOWN);
            if dispatch(Key::mouse(number), vk, down) {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

/// Os ganchos são chamados nesta thread, dentro da espera por mensagens.
fn run_hooks(feed: Feed, ready: &mpsc::Sender<windows::core::Result<u32>>) {
    let mouse = feed.matcher().uses_mouse();
    HOOKS.with(|h| {
        *h.borrow_mut() = Some(Hooks::new(feed, is_down));
    });
    unsafe {
        let mut message = MSG::default();
        // Cria a fila da thread, sem a qual o pedido de encerrar se perderia.
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        let keyboard = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), None, 0) {
            Ok(hook) => hook,
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
        let mouse = mouse
            .then(|| SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), None, 0))
            .transpose();
        let _ = ready.send(match &mouse {
            Ok(_) => Ok(GetCurrentThreadId()),
            Err(e) => Err(e.clone()),
        });
        if mouse.is_ok() {
            pump();
        }
        let _ = UnhookWindowsHookEx(keyboard);
        if let Ok(Some(hook)) = mouse {
            let _ = UnhookWindowsHookEx(hook);
        }
    }
    HOOKS.with(|h| h.borrow_mut().take());
}

/// Atende mensagens e prazos até receber `WM_QUIT`.
fn pump() {
    let mut message = MSG::default();
    loop {
        let wait = HOOKS.with(|h| h.borrow().as_ref().and_then(|h| h.feed.wait()));
        // Arredonda para cima, para não acordar antes da hora e girar em falso.
        let ms = wait.map_or(u32::MAX, |d| d.as_millis() as u32 + 1);
        unsafe {
            MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    return;
                }
                DispatchMessageW(&message);
            }
        }
        HOOKS.with(|h| {
            if let Some(h) = h.borrow_mut().as_mut() {
                h.feed.tick();
            }
        });
    }
}

// Som

/// Onde ficam anotados os apps silenciados, enquanto estiverem em silêncio. O Windows guarda o
/// mudo de cada app: sem isto, uma queda do Prosa os deixaria mudos até no próximo uso.
fn state_file() -> PathBuf {
    env::var_os("PROSA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            let base = env::var_os("LOCALAPPDATA").map(PathBuf::from);
            base.unwrap_or_else(env::temp_dir).join("prosa")
        })
        .join("mudo.json")
}

fn muted_apps(file: &Path) -> Vec<String> {
    let text = fs::read(file).unwrap_or_default();
    serde_json::from_slice(&text).unwrap_or_default()
}

/// Sem o arquivo ainda dá para silenciar; só não há como desfazer depois de uma queda.
fn note_muted(file: &Path, apps: &[String]) {
    if apps.is_empty() {
        let _ = fs::remove_file(file);
        return;
    }
    let _ = file.parent().map(fs::create_dir_all);
    let _ = serde_json::to_vec(apps).map(|text| fs::write(file, text));
}

fn forget_muted(file: &Path, restored: &[String]) {
    let mut apps = muted_apps(file);
    apps.retain(|id| !restored.contains(id));
    note_muted(file, &apps);
}

type AudioSession = (u32, Option<String>, ISimpleAudioVolume);

/// Processo, nome que o app mantém ao reabrir, e volume de cada sessão nas saídas ativas.
fn sessions() -> windows::core::Result<Vec<AudioSession>> {
    let mut found = vec![];
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let outputs = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..outputs.GetCount()? {
            // Uma saída que some no meio não impede as outras.
            let sessions = outputs
                .Item(i)
                .and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None))
                .and_then(|m| m.GetSessionEnumerator());
            let Ok(sessions) = sessions else { continue };
            for j in 0..sessions.GetCount().unwrap_or(0) {
                let session = sessions
                    .GetSession(j)
                    .and_then(|s| s.cast::<IAudioSessionControl2>())
                    .and_then(|s| Ok((s.GetProcessId()?, session_name(&s), s.cast()?)));
                found.extend(session);
            }
        }
    }
    Ok(found)
}

fn session_name(session: &IAudioSessionControl2) -> Option<String> {
    unsafe {
        let name = session.GetSessionIdentifier().ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0.cast()));
        text
    }
}

/// Silencia as sessões dos outros programas. Devolve só as que tocavam: o que o usuário já
/// havia silenciado continua como estava.
fn mute_sessions(file: &Path) -> windows::core::Result<Vec<(Option<String>, ISimpleAudioVolume)>> {
    let own = unsafe { GetCurrentProcessId() };
    let mut playing = sessions()?;
    playing.retain(|(pid, _, volume)| {
        *pid != own && unsafe { volume.GetMute() }.is_ok_and(|m| !m.as_bool())
    });
    // Primeiro anota e depois silencia: uma queda no meio não deixa rastro.
    let mut apps = muted_apps(file);
    apps.extend(playing.iter().filter_map(|(_, id, _)| id.clone()));
    apps.sort();
    apps.dedup();
    note_muted(file, &apps);
    let mut muted = vec![];
    for (_, id, volume) in playing {
        if unsafe { volume.SetMute(true, std::ptr::null()) }.is_ok() {
            muted.push((id, volume));
        }
    }
    Ok(muted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use prosa_core::session::Mode::*;
    use HotkeyEvent::*;

    #[test]
    fn editing_identity_uses_the_process_and_entire_runtime_id() {
        let id = runtime_key(42, -1, 3, Some).unwrap();
        assert_eq!(id, runtime_key(42, 0, 3, |i| Some(i - 1)).unwrap());
        assert_ne!(id, runtime_key(43, -1, 3, Some).unwrap());
        assert_ne!(id, runtime_key(42, -1, 3, |i| Some(i.min(0))).unwrap());
        assert!(runtime_key(42, 0, 0, Some).is_none());
        assert!(runtime_key(42, 0, 129, Some).is_none());
        assert!(runtime_key(42, i32::MAX, 2, Some).is_none());
        assert!(runtime_key(42, 0, 3, |i| (i != 1).then_some(i)).is_none());
    }

    #[test]
    fn editing_distinguishes_a_cursor_from_an_unreadable_selection() {
        assert_eq!(editing_text(0, &[]).as_deref(), Some(""));
        let text = "  ação 🙂\r\n";
        let units: Vec<_> = text.encode_utf16().collect();
        assert_eq!(editing_text(-1, &units).as_deref(), Some(text));
        assert!(editing_text(-1, &[]).is_none());
        assert!(editing_text(0, &units).is_none());
        assert!(editing_text(1, &units).is_none());
        assert!(editing_text(-1, &[0xd800]).is_none());
        assert!(editing_text(-1, &[65, 0, 66]).is_none());
        assert!(editing_text(-1, &vec![65; MAX_EDIT_UNITS]).is_some());
        assert!(editing_text(-1, &vec![65; MAX_EDIT_UNITS + 1]).is_none());
    }

    #[test]
    fn paste_chord_by_window() {
        let ctrl_v = [VK_CONTROL, VK_V];
        assert_eq!(paste_chord(false, "notepad.exe", "Notepad"), ctrl_v);
        assert_eq!(
            paste_chord(true, "windowsterminal.exe", "CASCADIA_HOSTING_WINDOW_CLASS"),
            [VK_CONTROL, VK_SHIFT, VK_V]
        );
        for (app, class) in [("cmd.exe", "ConsoleWindowClass"), ("mintty.exe", "mintty")] {
            assert_eq!(paste_chord(true, app, class), [VK_SHIFT, VK_INSERT]);
        }
    }

    #[test]
    fn graphic_handles_are_not_copied_as_memory() {
        for format in [2, 3, 9, 14, 0x82, 0x300] {
            assert!(!is_memory_format(format), "{format}");
        }
        for format in [1, 7, 8, 13, 15, 17, 0xC001] {
            assert!(is_memory_format(format), "{format}");
        }
    }

    #[test]
    fn text_is_nul_terminated_utf16() {
        assert_eq!(utf16_bytes("é"), [0xE9, 0, 0, 0]);
        assert_eq!(until_nul(&[79, 105, 0, 9]), "Oi");
    }

    fn hooks(is_down: fn(VIRTUAL_KEY) -> bool) -> (Hooks, mpsc::Receiver<HotkeyEvent>) {
        let shortcuts = Shortcuts {
            dictate: vec!["AltRight".into()],
            ask: vec!["AltRight+Space".into()],
            translate: vec!["AltRight+Shift".into()],
            assistant: vec![],
            cancel: vec!["Escape".into()],
        };
        let (tx, rx) = mpsc::channel();
        let feed = Feed::new(&shortcuts, Box::new(move |e| tx.send(e).unwrap())).unwrap();
        (Hooks::new(feed, is_down), rx)
    }

    fn received(rx: mpsc::Receiver<HotkeyEvent>, n: usize) -> Vec<HotkeyEvent> {
        let next = || rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let got = (0..n).map(|_| next()).collect();
        assert!(rx.recv_timeout(Duration::from_millis(30)).is_err());
        got
    }

    #[test]
    fn only_the_key_that_fires_is_swallowed() {
        let (mut h, rx) = hooks(|k| k != VIRTUAL_KEY(0x20));
        let alt = Key::from_windows(0xA5, 0x38, true);
        let space = Key::from_windows(0x20, 0x39, false);
        let escape = Key::from_windows(0x1B, 0x01, false);
        assert!(!h.event(alt, 0xA5, true));
        assert!(h.event(space, 0x20, true));
        // Repetição automática: segue retida, e o sistema não a dá como pressionada.
        assert!(h.event(space, 0x20, true));
        assert!(h.event(space, 0x20, false));
        assert!(!h.event(alt, 0xA5, false));
        assert!(!h.event(space, 0x20, true));
        assert!(!h.event(space, 0x20, false));
        assert!(!h.event(escape, 0x1B, true));
        assert_eq!(received(rx, 3), [Press(Ask), Release(Ask), Cancel]);
    }

    /// As teclas cruas do Windows até a gravação, com os atalhos de fábrica e o relógio de verdade.
    #[test]
    fn second_shortcut_in_a_long_dictation_does_not_end_it() {
        use prosa_core::session::Action::{Finish, Start};
        let (feed, actions) = crate::keys::with_session(&Shortcuts {
            dictate: vec!["AltRight".into()],
            ask: vec!["AltRight+Space".into()],
            translate: vec!["AltRight+Shift".into()],
            assistant: vec![],
            cancel: vec!["Escape".into()],
        });
        let mut h = Hooks::new(feed, |k| k != VIRTUAL_KEY(0x20));
        let mut send = |vk: u32, scan: u32, extended: bool, down: bool, after: u64| {
            let taken = h.event(Key::from_windows(vk, scan, extended), vk, down);
            // O que o laço de mensagens faz entre um evento e outro.
            let end = Instant::now() + Duration::from_millis(after);
            while Instant::now() < end {
                let left = end - Instant::now();
                thread::sleep(h.feed.wait().map_or(left, |w| w.min(left)));
                h.feed.tick();
            }
            taken
        };
        let next = || actions.recv_timeout(Duration::from_secs(2)).unwrap();
        send(0xA5, 0x38, true, true, 800);
        assert_eq!(next(), Start(Dictate));
        assert!(send(0x20, 0x39, false, true, 100));
        assert!(send(0x20, 0x39, false, false, 100));
        send(0xA0, 0x2A, false, true, 300);
        send(0xA0, 0x2A, false, false, 100);
        assert!(actions.try_recv().is_err());
        send(0xA5, 0x38, true, false, 0);
        assert_eq!(next(), Finish(Dictate));
    }

    #[test]
    fn release_lost_on_the_lock_screen_is_noticed() {
        let (mut h, rx) = hooks(|_| false);
        let alt = Key::from_windows(0xA5, 0x38, true);
        let a = Key::from_windows(0x41, 0x1E, false);
        h.event(alt, 0xA5, true);
        h.event(a, 0x41, true);
        assert_eq!(received(rx, 2), [Press(Dictate), Release(Dictate)]);
    }

    #[test]
    fn fn_key_is_refused_with_an_explanation() {
        let shortcuts = Shortcuts {
            dictate: vec!["Fn".into()],
            ..Default::default()
        };
        let error = Windows.listen(&shortcuts, Box::new(|_| {})).err().unwrap();
        assert!(error.to_string().contains("Fn"));
    }

    #[test]
    fn hooks_start_and_stop() {
        let mouse = Shortcuts {
            dictate: vec!["Mouse4".into()],
            ..Default::default()
        };
        for shortcuts in [Shortcuts::default(), mouse] {
            let start = Instant::now();
            drop(Windows.listen(&shortcuts, Box::new(|_| {})).unwrap());
            assert!(start.elapsed() < Duration::from_secs(3));
        }
    }

    #[test]
    fn only_web_addresses_open() {
        for url in ["file:///c:/windows", "calc.exe", "", "ms-settings:privacy"] {
            assert!(Windows.open_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn knows_its_own_process() {
        let pid = std::process::id();
        let exe = std::env::current_exe().unwrap();
        let exe = exe.file_name().unwrap().to_string_lossy().to_lowercase();
        assert_eq!(process_name(pid), Some(exe));
        let _ = elevated(pid);
        assert_eq!(process_name(0), None);
        assert!(elevated(0));
    }

    #[test]
    fn lost_window_is_not_pasted_into() {
        let gone = Target {
            id: "janela que não existe".into(),
            ..Default::default()
        };
        assert!(matches!(
            Windows.insert(&gone, "x", &AtomicBool::new(false)),
            Ok(Delivery::NotDelivered(_))
        ));
    }

    /// Usa a área de transferência real: `cargo test -- --ignored --test-threads=1`.
    #[test]
    #[ignore = "mexe na área de transferência"]
    fn clipboard_comes_back() {
        let custom = unsafe { RegisterClipboardFormatW(w!("Prosa teste")) };
        let read = |format| {
            let window = ClipboardWindow::new().unwrap();
            let _open = window.open().unwrap();
            get(format)
        };
        Windows.set_clipboard("antes").unwrap();
        {
            let window = ClipboardWindow::new().unwrap();
            let _open = window.open().unwrap();
            put(custom, &[1, 0, 2]).unwrap();
        }
        let seen = borrow_clipboard("açafrão 🙂", |ours| {
            assert!(ours());
            Ok((read(CF_UNICODETEXT), read(custom)))
        });
        assert_eq!(seen.unwrap(), (Some(utf16_bytes("açafrão 🙂")), None));
        assert_eq!(read(CF_UNICODETEXT), Some(utf16_bytes("antes")));
        assert_eq!(read(custom).unwrap()[..3], [1, 0, 2]);

        borrow_clipboard("ditado", |_| replace_clipboard("copiado agora")).unwrap();
        assert_eq!(read(CF_UNICODETEXT), Some(utf16_bytes("copiado agora")));
    }

    #[test]
    #[ignore = "mexe na área de transferência"]
    fn focus_and_cancel_are_checked_again_right_before_the_paste_key() {
        let text = || {
            let window = ClipboardWindow::new().unwrap();
            let _open = window.open().unwrap();
            get(CF_UNICODETEXT)
        };
        Windows.set_clipboard("antes").unwrap();
        let cancel = AtomicBool::new(false);
        let never = || -> Result<Option<&'static str>> { panic!("colou") };
        // A segunda conferência já acontece com o ditado na área de transferência.
        let borrowed = || text() == Some(utf16_bytes("ditado"));
        let password = || borrowed().then_some("senha");
        assert_eq!(
            deliver("ditado", &cancel, password, || Ok(()), never).unwrap(),
            Delivery::NotDelivered("senha".into())
        );
        // Uma segunda cópia enquanto o atalho espera não pode ser colada nem apagada.
        let copied = || replace_clipboard("outra cópia");
        assert!(matches!(
            deliver("ditado", &cancel, || None, copied, never),
            Ok(Delivery::NotDelivered(_))
        ));
        assert_eq!(text(), Some(utf16_bytes("outra cópia")));
        Windows.set_clipboard("antes").unwrap();
        // Cancelar enquanto se espera o usuário soltar as teclas.
        let release = || {
            cancel.store(true, Ordering::Relaxed);
            Ok(())
        };
        let result = deliver("ditado", &cancel, || None, release, never);
        assert!(matches!(result, Err(Error::Cancelled)));
        cancel.store(false, Ordering::Relaxed);
        let result = deliver("ditado", &cancel, || None, || Ok(()), || Ok(None));
        assert_eq!(result.unwrap(), Delivery::Pasted);
        assert_eq!(text(), Some(utf16_bytes("antes")));
    }

    #[test]
    fn note_of_muted_apps_keeps_only_the_ones_still_muted() {
        let name = format!("prosa-{}/mudo.json", std::process::id());
        let file = env::temp_dir().join(name);
        assert!(muted_apps(&file).is_empty());
        let apps = ["música".to_owned(), "vídeo".into()];
        note_muted(&file, &apps);
        assert_eq!(muted_apps(&file), apps);
        forget_muted(&file, &apps[..1]);
        assert_eq!(muted_apps(&file), apps[1..]);
        forget_muted(&file, &apps);
        assert!(!file.exists());
    }

    #[test]
    fn login_starts_in_the_tray() {
        let command = autostart_command(Path::new("C:\\Meus Apps\\prosa.exe"));
        assert_eq!(command, "\"C:\\Meus Apps\\prosa.exe\" --hidden");
    }

    #[test]
    #[ignore = "mexe na inicialização do Windows"]
    fn autostart_round_trip() {
        let value = || registry_text("Software\\Microsoft\\Windows\\CurrentVersion\\Run", "Prosa");
        Windows.set_autostart(true).unwrap();
        assert!(value().unwrap().ends_with(".exe\" --hidden"));
        Windows.set_autostart(false).unwrap();
        Windows.set_autostart(false).unwrap();
        assert_eq!(value(), None);
    }

    #[test]
    #[ignore = "silencia os outros programas por um instante"]
    fn mute_guard_starts_and_stops() {
        drop(Windows.mute_others().unwrap());
        Windows.recover_audio();
        assert!(muted_apps(&state_file()).is_empty());
    }
}
