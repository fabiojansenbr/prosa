//! macOS: Acessibilidade para ler foco e seleção, área de transferência com Cmd+V para
//! inserir, event tap só de escuta para os atalhos.
use crate::keys::{Feed, Key};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{
    rc::{autoreleasepool, Retained},
    runtime::{AnyClass, Bool, ProtocolObject},
    MainThreadMarker,
};
use objc2_app_kit::{
    NSPasteboard, NSPasteboardContentsOptions, NSPasteboardItem, NSPasteboardTypeString,
    NSPasteboardWriting, NSWorkspace,
};
use objc2_application_services::{
    kAXTrustedCheckOptionPrompt, AXError, AXIsProcessTrusted, AXIsProcessTrustedWithOptions,
    AXUIElement,
};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_core_audio::{
    kAudioDevicePropertyMute, kAudioDevicePropertyVolumeScalar,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectIsPropertySettable,
    AudioObjectPropertyAddress, AudioObjectSetPropertyData,
};
use objc2_core_foundation::{
    kCFBooleanTrue, kCFRunLoopDefaultMode, CFBoolean, CFData, CFDictionary, CFMachPort, CFRetained,
    CFRunLoop, CFString, CFType, ConcreteType,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType, CGMouseButton,
    CGPreflightListenEventAccess,
};
use objc2_foundation::{ns_string, NSArray, NSBundle, NSData, NSString, NSURL};
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use prosa_core::{
    config::Shortcuts,
    platform::{Delivery, HotkeyEvent, Permissions, Platform, Target},
    Error, Result,
};
use std::{
    cell::{OnceCell, RefCell},
    ffi::c_void,
    ptr::{self, NonNull},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex, PoisonError,
    },
    thread,
    time::Duration,
};

/// Tempo para o app de destino ler a área de transferência antes de ela ser devolvida.
const READ_TIME: Duration = Duration::from_millis(500);
const AX_TIMEOUT_SECS: f32 = 0.5;
const ACCESSIBILITY: &str = "permissão de Acessibilidade para o Prosa";

const TERMINALS: &[&str] = &[
    "com.apple.terminal",
    "com.googlecode.iterm2",
    "com.mitchellh.ghostty",
    "com.github.wez.wezterm",
    "org.alacritty",
    "io.alacritty",
    "net.kovidgoyal.kitty",
    "dev.warp.warp",
    "co.zeit.hyper",
    "org.tabby",
    "com.raphaelamorim.rio",
];

/// Uma troca da área de transferência por vez: duas em paralelo devolveriam a errada, e o
/// NSPasteboard falha às vezes quando usado por mais de uma thread.
static CLIPBOARD: Mutex<()> = Mutex::new(());

pub struct MacOs;

impl MacOs {
    pub fn new() -> Self {
        // No elemento do sistema, o limite vale para todas as consultas deste processo.
        unsafe { AXUIElement::new_system_wide().set_messaging_timeout(AX_TIMEOUT_SECS) };
        Self
    }
}

impl Default for MacOs {
    fn default() -> Self {
        Self::new()
    }
}

impl Platform for MacOs {
    fn active_target(&self) -> Result<Target> {
        Ok(autoreleasepool(|_| {
            let Some((pid, app)) = frontmost() else {
                return Target::default();
            };
            let mut target = Target {
                id: pid.to_string(),
                terminal: is_terminal(&app),
                app,
                ..Default::default()
            };
            if trusted() {
                let element = application(pid);
                target.title = attribute::<AXUIElement>(&element, "AXFocusedWindow")
                    .and_then(|w| text_attribute(&w, "AXTitle"))
                    .unwrap_or_default();
                target.editable = attribute::<AXUIElement>(&element, "AXFocusedUIElement")
                    .and_then(|e| editable(&e));
            }
            target
        }))
    }

    fn selected_text(&self, target: &Target) -> Result<Option<String>> {
        if !trusted() {
            return Err(Error::NotConfigured(ACCESSIBILITY.into()));
        }
        let Ok(pid) = target.id.parse() else {
            return Ok(None);
        };
        let element = application(pid);
        // Apps Electron montam a árvore só depois de pedida; a primeira leitura pode vir vazia.
        let focused = (0..4).find_map(|i| {
            if i > 0 {
                thread::sleep(Duration::from_millis(60));
            }
            attribute::<AXUIElement>(&element, "AXFocusedUIElement")
        });
        Ok(focused.and_then(|e| selection(&e)))
    }

    fn field_text(&self, target: &Target) -> Result<Option<String>> {
        let Some(pid) = target.id.parse().ok().filter(|_| trusted()) else {
            return Ok(None);
        };
        Ok(autoreleasepool(|_| {
            attribute::<AXUIElement>(&application(pid), "AXFocusedUIElement")
                .filter(|e| !is_password(e))
                .and_then(|e| text_attribute(&e, "AXValue"))
        }))
    }

    fn insert(&self, target: &Target, text: &str) -> Result<Delivery> {
        let refuse = |why: &str| Ok(Delivery::NotDelivered(why.into()));
        if !trusted() {
            return refuse("falta a permissão de Acessibilidade");
        }
        let focused = || frontmost().is_some_and(|(pid, _)| pid.to_string() == target.id);
        let _turn = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        if !focused() {
            return refuse("o app de origem perdeu o foco");
        }
        let still_there = autoreleasepool(|_| {
            borrow_pasteboard(&NSPasteboard::generalPasteboard(), text, || {
                // Copiar o conteúdo anterior pode demorar; o foco pode ter mudado.
                if !focused() {
                    return Ok(false);
                }
                press_paste()?;
                thread::sleep(Duration::from_millis(60));
                let still_there = focused();
                thread::sleep(READ_TIME);
                Ok(still_there)
            })
        })?;
        if still_there {
            Ok(Delivery::Pasted)
        } else {
            refuse("o app de origem perdeu o foco")
        }
    }

    fn set_clipboard(&self, text: &str) -> Result<()> {
        let _turn = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        autoreleasepool(|_| {
            let board = NSPasteboard::generalPasteboard();
            board.clearContents();
            let ok = board.setString_forType(&NSString::from_str(text), string_type());
            ok.then_some(()).ok_or_else(clipboard_error)
        })
    }

    fn mute_others(&self) -> Result<Box<dyn Send>> {
        Ok(Box::new(Muted::new(default_output()?)?))
    }

    fn listen(
        &self,
        shortcuts: &Shortcuts,
        on: Box<dyn Fn(HotkeyEvent) + Send + Sync>,
    ) -> Result<Box<dyn Send>> {
        let feed = Feed::new(shortcuts, on)?;
        // Criar o tap sem permissão abriria um diálogo do sistema fora de hora.
        if !trusted() && !CGPreflightListenEventAccess() {
            return Err(Error::NotConfigured(ACCESSIBILITY.into()));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (ready, started) = mpsc::channel();
        let guard = Listening(stop.clone());
        thread::Builder::new()
            .name("prosa-teclado".into())
            .spawn(move || run_tap(feed, &stop, &ready))
            .map_err(|e| Error::NotConfigured(format!("escuta de atalhos ({e})")))?;
        match started.recv() {
            Ok(true) => Ok(Box::new(guard)),
            _ => Err(Error::NotConfigured(ACCESSIBILITY.into())),
        }
    }

    fn permissions(&self) -> Permissions {
        Permissions {
            microphone: Some(microphone_status() == AVAuthorizationStatus::Authorized),
            accessibility: Some(trusted()),
        }
    }

    fn request_permissions(&self) {
        match microphone_status() {
            AVAuthorizationStatus::NotDetermined => request_microphone(),
            AVAuthorizationStatus::Authorized => {}
            // Depois de uma recusa o sistema não pergunta de novo.
            _ => open_settings("Privacy_Microphone"),
        }
        if !trusted() {
            unsafe {
                let options = CFDictionary::from_slices(
                    &[kAXTrustedCheckOptionPrompt],
                    &[CFBoolean::new(true)],
                );
                AXIsProcessTrustedWithOptions(Some(options.as_opaque()));
            }
        }
    }

    fn open_url(&self, url: &str) -> Result<()> {
        let bad = || Error::NotConfigured(format!("endereço inválido ({url})"));
        let lower = url.to_ascii_lowercase();
        if !lower.starts_with("https://") && !lower.starts_with("http://") {
            return Err(bad());
        }
        open(url).then_some(()).ok_or_else(bad)
    }

    fn set_autostart(&self, on: bool) -> Result<()> {
        let fail = |why: String| Error::NotConfigured(format!("início automático ({why})"));
        // SMAppService existe a partir do macOS 13 e só registra um app empacotado.
        if AnyClass::get(c"SMAppService").is_none() {
            return Err(fail("requer macOS 13 ou mais novo".into()));
        }
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            return Err(fail("abra o Prosa pela pasta Aplicativos".into()));
        }
        unsafe {
            let service = SMAppService::mainAppService();
            let enabled = service.status() == SMAppServiceStatus::Enabled;
            match (on, enabled) {
                (true, false) => service.registerAndReturnError(),
                (false, true) => service.unregisterAndReturnError(),
                _ => Ok(()),
            }
            .map_err(|e| fail(e.localizedDescription().to_string()))
        }
    }
}

// Foco e seleção

fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

fn frontmost() -> Option<(i32, String)> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let name = app.bundleIdentifier().or_else(|| app.localizedName());
    Some((
        app.processIdentifier(),
        name.map(|n| n.to_string().to_lowercase())
            .unwrap_or_default(),
    ))
}

fn is_terminal(app: &str) -> bool {
    TERMINALS.iter().any(|t| app.starts_with(t))
}

/// Elemento do app, já com o pedido para que os feitos em Electron exponham o conteúdo.
/// Os demais recusam o atributo, sem efeito.
fn application(pid: i32) -> CFRetained<AXUIElement> {
    unsafe {
        let element = AXUIElement::new_application(pid);
        if let Some(yes) = kCFBooleanTrue {
            element.set_attribute_value(&CFString::from_static_str("AXManualAccessibility"), yes);
        }
        element
    }
}

fn attribute<T: ConcreteType>(element: &AXUIElement, name: &'static str) -> Option<CFRetained<T>> {
    let mut value: *const CFType = ptr::null();
    let name = CFString::from_static_str(name);
    let status = unsafe { element.copy_attribute_value(&name, NonNull::from(&mut value)) };
    owned(status, value)?.downcast().ok()
}

/// Assume a referência que as funções `Copy` da Acessibilidade entregam.
fn owned(status: AXError, value: *const CFType) -> Option<CFRetained<CFType>> {
    let value = NonNull::new(value.cast_mut())?;
    let value = unsafe { CFRetained::from_raw(value) };
    (status == AXError::Success).then_some(value)
}

fn text_attribute(element: &AXUIElement, name: &'static str) -> Option<String> {
    attribute::<CFString>(element, name).map(|s| s.to_string())
}

fn editable(element: &AXUIElement) -> Option<bool> {
    let settable = |name| unsafe {
        let mut out = 0;
        let name = CFString::from_static_str(name);
        element.is_attribute_settable(&name, NonNull::from(&mut out)) == AXError::Success
            && out != 0
    };
    if is_password(element) {
        return Some(false);
    }
    let role = text_attribute(element, "AXRole")?;
    role_accepts_text(&role).or_else(|| settable("AXSelectedText").then_some(true))
}

/// `None` para papéis que alguns apps usam em editores próprios.
fn role_accepts_text(role: &str) -> Option<bool> {
    match role {
        "AXTextField" | "AXTextArea" | "AXComboBox" => Some(true),
        "AXWebArea" | "AXButton" | "AXStaticText" | "AXImage" | "AXLink" | "AXList" | "AXTable"
        | "AXOutline" | "AXCheckBox" | "AXRadioButton" | "AXPopUpButton" | "AXMenuButton"
        | "AXSlider" => Some(false),
        _ => None,
    }
}

fn is_password(element: &AXUIElement) -> bool {
    text_attribute(element, "AXSubrole").as_deref() == Some("AXSecureTextField")
}

fn selection(element: &AXUIElement) -> Option<String> {
    if is_password(element) {
        return None;
    }
    text_attribute(element, "AXSelectedText")
        .filter(|s| !s.is_empty())
        .or_else(|| marked_selection(element))
        .filter(|s| !s.trim().is_empty())
}

/// Texto selecionado em página da web fora de um campo editável.
fn marked_selection(element: &AXUIElement) -> Option<String> {
    let mut range: *const CFType = ptr::null();
    let mut text: *const CFType = ptr::null();
    unsafe {
        let name = CFString::from_static_str("AXSelectedTextMarkerRange");
        let status = element.copy_attribute_value(&name, NonNull::from(&mut range));
        let range = owned(status, range)?;
        let name = CFString::from_static_str("AXStringForTextMarkerRange");
        let status =
            element.copy_parameterized_attribute_value(&name, &range, NonNull::from(&mut text));
        let text = owned(status, text)?.downcast::<CFString>().ok()?;
        Some(text.to_string())
    }
}

// Área de transferência

fn string_type() -> &'static NSString {
    unsafe { NSPasteboardTypeString }
}

fn clipboard_error() -> Error {
    Error::Insert("a área de transferência não aceitou o texto".into())
}

type Saved = Vec<Vec<(Retained<NSString>, Retained<NSData>)>>;

/// Põe `text` na área de transferência, executa `paste` e devolve o conteúdo anterior, a
/// menos que alguém tenha copiado outra coisa nesse meio-tempo.
fn borrow_pasteboard<T>(
    board: &NSPasteboard,
    text: &str,
    paste: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let saved = save(board);
    // Só nesta máquina: o ditado não deve ir para o iPhone pela Área de Transferência Universal.
    board.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
    let item = NSPasteboardItem::new();
    let empty = NSData::new();
    let mut ok = item.setString_forType(&NSString::from_str(text), string_type());
    // Convenção de nspasteboard.org: gerenciadores de histórico ignoram o item.
    for mark in [
        ns_string!("org.nspasteboard.TransientType"),
        ns_string!("org.nspasteboard.AutoGeneratedType"),
    ] {
        ok &= item.setData_forType(&empty, mark);
    }
    ok &= write(board, vec![item]);
    let ours = board.changeCount();
    let result = if ok { paste() } else { Err(clipboard_error()) };
    if board.changeCount() == ours {
        restore(board, saved);
    }
    result
}

fn save(board: &NSPasteboard) -> Saved {
    let items = board.pasteboardItems();
    items
        .iter()
        .flat_map(|items| items.iter())
        .map(|item| {
            let types = item.types();
            types
                .iter()
                .filter_map(|t| item.dataForType(&t).map(|d| (t, d)))
                .collect()
        })
        .collect()
}

fn restore(board: &NSPasteboard, saved: Saved) {
    // Perder o que o usuário tinha copiado é pior que insistir.
    for _ in 0..3 {
        board.clearContents();
        let items: Vec<_> = saved
            .iter()
            .filter(|types| !types.is_empty())
            .map(|types| {
                let item = NSPasteboardItem::new();
                for (kind, data) in types {
                    item.setData_forType(data, kind);
                }
                item
            })
            .collect();
        if items.is_empty() || write(board, items) {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn write(board: &NSPasteboard, items: Vec<Retained<NSPasteboardItem>>) -> bool {
    let items: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = items
        .into_iter()
        .map(ProtocolObject::from_retained)
        .collect();
    board.writeObjects(&NSArray::from_retained_slice(&items))
}

fn press_paste() -> Result<()> {
    let fail = || Error::Insert("o sistema não criou a tecla de colar".into());
    // Fonte própria: as teclas que o usuário ainda segura não se misturam ao Cmd+V.
    let source = CGEventSource::new(CGEventSourceStateID::Private).ok_or_else(fail)?;
    CGEventSource::set_local_events_suppression_interval(Some(&source), 0.0);
    let code = paste_key();
    for down in [true, false] {
        let event = CGEvent::new_keyboard_event(Some(&source), code, down).ok_or_else(fail)?;
        CGEvent::set_flags(Some(&event), CGEventFlags::MaskCommand);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        thread::sleep(Duration::from_millis(12));
    }
    Ok(())
}

/// Posição da tecla V com Cmd no layout atual: em Dvorak ela não fica no código 9. As
/// funções de layout só podem rodar na thread principal; se ela estiver ocupada, fica o 9.
fn paste_key() -> u16 {
    let find = || current_layout().and_then(|l| key_for(&l, 'v'));
    let found = if MainThreadMarker::new().is_some() {
        find()
    } else {
        let (tx, rx) = mpsc::channel();
        DispatchQueue::main().exec_async(move || {
            let _ = tx.send(find());
        });
        rx.recv_timeout(Duration::from_millis(250)).ok().flatten()
    };
    found.unwrap_or(9)
}

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: &'static CFString;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> *const CFType;
    fn TISGetInputSourceProperty(source: &CFType, key: &CFString) -> *const CFData;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const u8,
        code: u16,
        action: u16,
        modifiers: u32,
        keyboard: u32,
        options: u32,
        dead_keys: *mut u32,
        max: usize,
        len: *mut usize,
        out: *mut u16,
    ) -> i32;
}

/// Só na thread principal: fora dela o sistema encerra o processo.
fn current_layout() -> Option<CFRetained<CFData>> {
    unsafe {
        let source = NonNull::new(TISCopyCurrentKeyboardLayoutInputSource().cast_mut())?;
        layout_data(&CFRetained::from_raw(source))
    }
}

fn layout_data(source: &CFType) -> Option<CFRetained<CFData>> {
    unsafe {
        let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
        NonNull::new(data.cast_mut()).map(|d| CFRetained::retain(d))
    }
}

fn key_for(layout: &CFData, wanted: char) -> Option<u16> {
    const KEY_DOWN: u16 = 0;
    const CMD: u32 = 1; // cmdKey >> 8
    const NO_DEAD_KEYS: u32 = 1;
    (0..=50).find(|&code| {
        let (mut dead, mut len, mut out) = (0, 0, [0u16; 4]);
        let status = unsafe {
            UCKeyTranslate(
                layout.byte_ptr(),
                code,
                KEY_DOWN,
                CMD,
                LMGetKbdType().into(),
                NO_DEAD_KEYS,
                &mut dead,
                out.len(),
                &mut len,
                out.as_mut_ptr(),
            )
        };
        status == 0 && len == 1 && u32::from(out[0]) == u32::from(wanted)
    })
}

// Atalhos

struct Listening(Arc<AtomicBool>);

impl Drop for Listening {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

struct Tap<'a> {
    feed: RefCell<Feed>,
    port: OnceCell<CFRetained<CFMachPort>>,
    stop: &'a AtomicBool,
}

fn run_tap(feed: Feed, stop: &AtomicBool, ready: &mpsc::Sender<bool>) {
    let bit = |t: CGEventType| 1u64 << t.0;
    let mut mask =
        bit(CGEventType::KeyDown) | bit(CGEventType::KeyUp) | bit(CGEventType::FlagsChanged);
    if feed.matcher().uses_mouse() {
        mask |= bit(CGEventType::OtherMouseDown) | bit(CGEventType::OtherMouseUp);
    }
    let tap = Tap {
        feed: RefCell::new(feed),
        port: OnceCell::new(),
        stop,
    };
    // `tap` vive até o fim desta função, e o tap é invalidado antes disso.
    let port = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::TailAppendEventTap,
            CGEventTapOptions::ListenOnly,
            mask,
            Some(on_event),
            ptr::from_ref(&tap).cast_mut().cast(),
        )
    };
    let source = port
        .as_ref()
        .and_then(|p| CFMachPort::new_run_loop_source(None, Some(p), 0));
    let (Some(port), Some(source), Some(current)) = (port, source, CFRunLoop::current()) else {
        let _ = ready.send(false);
        return;
    };
    let mode = unsafe { kCFRunLoopDefaultMode };
    current.add_source(Some(&source), mode);
    let _ = tap.port.set(port.clone());
    let _ = ready.send(true);
    while !stop.load(Ordering::Relaxed) {
        let wait = tap.feed.borrow().wait().unwrap_or(Duration::from_secs(1));
        CFRunLoop::run_in_mode(mode, wait.as_secs_f64(), true);
        if stop.load(Ordering::Relaxed) {
            break;
        }
        tap.feed.borrow_mut().tick();
        if !CGEvent::tap_is_enabled(&port) {
            CGEvent::tap_enable(&port, true);
        }
    }
    port.invalidate();
}

unsafe extern "C-unwind" fn on_event(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    info: *mut c_void,
) -> *mut CGEvent {
    let tap = unsafe { &*info.cast::<Tap>() };
    if matches!(
        kind,
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
    ) {
        // Aqui `event` pode ser nulo; não tocar.
        if let Some(port) = tap.port.get() {
            CGEvent::tap_enable(port, true);
        }
    } else if !tap.stop.load(Ordering::Relaxed) {
        if let Ok(mut feed) = tap.feed.try_borrow_mut() {
            read_event(&mut feed, kind, unsafe { event.as_ref() });
        }
    }
    event.as_ptr()
}

fn read_event(feed: &mut Feed, kind: CGEventType, event: &CGEvent) {
    let field = |f| CGEvent::integer_value_field(Some(event), f);
    // O Cmd+V que o próprio Prosa envia.
    if field(CGEventField::EventSourceUnixProcessID) == i64::from(std::process::id()) {
        return;
    }
    let (key, down) = match kind {
        CGEventType::OtherMouseDown | CGEventType::OtherMouseUp => (
            Key::mouse(field(CGEventField::MouseEventButtonNumber) as u32 + 1),
            kind == CGEventType::OtherMouseDown,
        ),
        CGEventType::KeyDown | CGEventType::KeyUp | CGEventType::FlagsChanged => {
            let flags = CGEvent::flags(Some(event));
            let key = Key::from_mac(field(CGEventField::KeyboardEventKeycode) as u16);
            let down = match kind {
                CGEventType::FlagsChanged if !key.is_modifier() => return,
                CGEventType::FlagsChanged => modifier_down(key, flags),
                _ => kind == CGEventType::KeyDown,
            };
            feed.sync(|k| k == key || still_down(k, flags));
            (key, down)
        }
        _ => return,
    };
    feed.key(key, down);
}

/// Máscara geral do modificador e o bit de cada lado, que só o driver preenche.
fn modifier_bits(key: Key) -> Option<(CGEventFlags, u64, u64)> {
    let Key::Named(name) = key else { return None };
    let (mask, left, right) = match name.trim_end_matches("Left").trim_end_matches("Right") {
        "Fn" => return Some((CGEventFlags::MaskSecondaryFn, 0, 0)),
        "Control" => (CGEventFlags::MaskControl, 0x1, 0x2000),
        "Shift" => (CGEventFlags::MaskShift, 0x2, 0x4),
        "Meta" => (CGEventFlags::MaskCommand, 0x8, 0x10),
        "Alt" => (CGEventFlags::MaskAlternate, 0x20, 0x40),
        _ => return None,
    };
    let own = if name.ends_with("Left") { left } else { right };
    Some((mask, own, left | right))
}

fn modifier_down(key: Key, flags: CGEventFlags) -> bool {
    modifier_bits(key).is_some_and(|(mask, own, both)| {
        // Teclado virtual não informa o lado; aí vale a máscara geral.
        flags.contains(mask) && (flags.0 & both == 0 || flags.0 & own != 0)
    })
}

fn still_down(key: Key, flags: CGEventFlags) -> bool {
    let state = CGEventSourceStateID::CombinedSessionState;
    match key {
        k if k.is_modifier() => modifier_down(k, flags),
        Key::Named(n) if n.starts_with("Mouse") => n[5..]
            .parse::<u32>()
            .is_ok_and(|b| CGEventSource::button_state(state, CGMouseButton(b - 1))),
        k => k
            .mac_code()
            .is_some_and(|code| CGEventSource::key_state(state, code)),
    }
}

// Som

fn address(selector: u32, scope: u32, element: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: element,
    }
}

/// `T` precisa ser o tipo exato da propriedade (`u32` ou `f32`).
fn audio_get<T: Copy + Default>(id: AudioObjectID, at: AudioObjectPropertyAddress) -> Option<T> {
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            NonNull::from(&at),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    (status == 0 && size as usize == size_of::<T>()).then_some(value)
}

fn audio_set<T: Copy>(id: AudioObjectID, at: AudioObjectPropertyAddress, value: T) -> bool {
    let mut settable = 0;
    unsafe {
        AudioObjectIsPropertySettable(id, NonNull::from(&at), NonNull::from(&mut settable)) == 0
            && settable != 0
            && AudioObjectSetPropertyData(
                id,
                NonNull::from(&at),
                0,
                ptr::null(),
                size_of::<T>() as u32,
                NonNull::from(&value).cast(),
            ) == 0
    }
}

fn default_output() -> Result<AudioObjectID> {
    let at = address(
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain,
    );
    audio_get::<AudioObjectID>(kAudioObjectSystemObject as AudioObjectID, at)
        .filter(|&id| id != 0)
        .ok_or_else(|| Error::NotConfigured("saída de som".into()))
}

/// Saída silenciada. Ao soltar, desfaz só o que ainda está como o Prosa deixou.
struct Muted {
    device: AudioObjectID,
    by_switch: bool,
    /// Canal e volume anterior, nas saídas que não têm a chave de mudo.
    volumes: Vec<(u32, f32)>,
}

impl Muted {
    fn new(device: AudioObjectID) -> Result<Self> {
        let mut muted = Self {
            device,
            by_switch: false,
            volumes: vec![],
        };
        match audio_get::<u32>(device, Self::switch()) {
            Some(1..) => return Ok(muted),
            Some(0) => muted.by_switch = audio_set(device, Self::switch(), 1u32),
            None => {}
        }
        if !muted.by_switch {
            for channel in 0..=2 {
                if let Some(v) = audio_get::<f32>(device, Self::volume(channel)) {
                    if v > 0.0 && audio_set(device, Self::volume(channel), 0f32) {
                        muted.volumes.push((channel, v));
                    }
                }
            }
        }
        Ok(muted)
    }

    fn switch() -> AudioObjectPropertyAddress {
        address(
            kAudioDevicePropertyMute,
            kAudioObjectPropertyScopeOutput,
            kAudioObjectPropertyElementMain,
        )
    }

    fn volume(channel: u32) -> AudioObjectPropertyAddress {
        address(
            kAudioDevicePropertyVolumeScalar,
            kAudioObjectPropertyScopeOutput,
            channel,
        )
    }
}

impl Drop for Muted {
    fn drop(&mut self) {
        if self.by_switch && audio_get::<u32>(self.device, Self::switch()) == Some(1) {
            audio_set(self.device, Self::switch(), 0u32);
        }
        for &(channel, before) in &self.volumes {
            if audio_get::<f32>(self.device, Self::volume(channel)) == Some(0.0) {
                audio_set(self.device, Self::volume(channel), before);
            }
        }
    }
}

// Permissões e sistema

fn microphone_status() -> AVAuthorizationStatus {
    unsafe {
        AVMediaTypeAudio.map_or(AVAuthorizationStatus::NotDetermined, |audio| {
            AVCaptureDevice::authorizationStatusForMediaType(audio)
        })
    }
}

fn request_microphone() {
    // Sem esta chave no Info.plist, o sistema encerra o processo que faz o pedido.
    let key = ns_string!("NSMicrophoneUsageDescription");
    let declared = NSBundle::mainBundle()
        .objectForInfoDictionaryKey(key)
        .is_some();
    if let Some(audio) = unsafe { AVMediaTypeAudio }.filter(|_| declared) {
        let done = RcBlock::new(|_: Bool| {});
        unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &done) };
    }
}

fn open_settings(pane: &str) {
    open(&format!(
        "x-apple.systempreferences:com.apple.preference.security?{pane}"
    ));
}

fn open(url: &str) -> bool {
    NSURL::URLWithString(&NSString::from_str(url))
        .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::MutexGuard;

    /// Área de transferência própria do teste; a do usuário não é tocada.
    struct Board {
        board: Retained<NSPasteboard>,
        _turn: MutexGuard<'static, ()>,
    }

    impl Board {
        fn new() -> Self {
            Self {
                _turn: CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner),
                board: NSPasteboard::pasteboardWithUniqueName(),
            }
        }
        fn text(&self) -> Option<String> {
            self.board
                .stringForType(string_type())
                .map(|s| s.to_string())
        }
        fn has(&self, kind: &str) -> bool {
            let types = self.board.types();
            types.is_some_and(|t| t.iter().any(|t| t.to_string() == kind))
        }
    }

    impl Drop for Board {
        fn drop(&mut self) {
            self.board.clearContents();
        }
    }

    #[test]
    fn pasteboard_comes_back_with_every_item_and_type() {
        let b = Board::new();
        let first = NSPasteboardItem::new();
        first.setString_forType(ns_string!("antes"), string_type());
        first.setData_forType(
            &NSData::with_bytes(b"<b>antes</b>"),
            ns_string!("public.html"),
        );
        let second = NSPasteboardItem::new();
        second.setData_forType(
            &NSData::with_bytes(&[0, 159, 1]),
            ns_string!("br.prosa.teste"),
        );
        assert!(write(&b.board, vec![first, second]));

        let seen = borrow_pasteboard(&b.board, "olá, açafrão 🙂", || {
            assert!(b.has("org.nspasteboard.TransientType"));
            Ok(b.text())
        });
        assert_eq!(seen.unwrap().as_deref(), Some("olá, açafrão 🙂"));

        assert_eq!(b.text().as_deref(), Some("antes"));
        let saved = save(&b.board);
        assert_eq!(saved.len(), 2);
        let data = |item: usize, kind: &str| {
            let found = saved[item].iter().find(|(t, _)| t.to_string() == kind);
            found.map(|(_, d)| d.to_vec())
        };
        assert_eq!(
            data(0, "public.html").as_deref(),
            Some(&b"<b>antes</b>"[..])
        );
        assert_eq!(
            data(1, "br.prosa.teste").as_deref(),
            Some(&[0u8, 159, 1][..])
        );
        assert!(!b.has("org.nspasteboard.TransientType"));
    }

    #[test]
    fn something_copied_meanwhile_is_kept() {
        let b = Board::new();
        b.board.clearContents();
        b.board
            .setString_forType(ns_string!("antes"), string_type());
        borrow_pasteboard(&b.board, "ditado", || {
            b.board.clearContents();
            b.board
                .setString_forType(ns_string!("copiado agora"), string_type());
            Ok(())
        })
        .unwrap();
        assert_eq!(b.text().as_deref(), Some("copiado agora"));
    }

    #[test]
    fn empty_pasteboard_and_failures_leave_nothing_behind() {
        let b = Board::new();
        b.board.clearContents();
        let failed: Result<()> =
            borrow_pasteboard(&b.board, "segredo", || Err(Error::Insert("x".into())));
        assert!(failed.is_err());
        assert_eq!(b.text(), None);
    }

    /// No teste a thread principal não atende a fila, como num app travado.
    #[test]
    fn paste_key_does_not_hang_without_the_main_thread() {
        assert_eq!(paste_key(), 9);
    }

    #[test]
    fn modifier_sides() {
        let key = Key::from_mac;
        let right_alt = CGEventFlags(CGEventFlags::MaskAlternate.0 | 0x40);
        assert!(modifier_down(key(61), right_alt));
        assert!(!modifier_down(key(58), right_alt));
        assert!(modifier_down(key(61), CGEventFlags::MaskAlternate));
        assert!(!modifier_down(key(61), CGEventFlags(0x40)));
        assert!(modifier_down(key(63), CGEventFlags::MaskSecondaryFn));
        assert!(!modifier_down(key(63), right_alt));
        assert!(!modifier_down(key(0), right_alt));
    }

    /// Eventos sintéticos entregues direto à leitura, sem passar pelo sistema.
    #[test]
    fn raw_events_become_hotkeys() {
        use prosa_core::session::Mode::*;
        use HotkeyEvent::*;
        let shortcuts = Shortcuts {
            dictate: vec!["Fn".into(), "Mouse4".into()],
            ask: vec!["Fn+Space".into()],
            translate: vec!["Fn+Shift".into()],
            cancel: vec!["Escape".into()],
        };
        let (tx, rx) = mpsc::channel();
        let mut feed = Feed::new(&shortcuts, Box::new(move |e| tx.send(e).unwrap())).unwrap();
        let mut send = |kind, code: u16, flags| {
            let event = CGEvent::new_keyboard_event(None, code, true).unwrap();
            CGEvent::set_type(Some(&event), kind);
            CGEvent::set_flags(Some(&event), flags);
            CGEvent::set_integer_value_field(
                Some(&event),
                CGEventField::EventSourceUnixProcessID,
                0,
            );
            read_event(&mut feed, kind, &event);
        };
        let (none, held) = (CGEventFlags(0), CGEventFlags::MaskSecondaryFn);
        send(CGEventType::FlagsChanged, 63, held);
        send(CGEventType::FlagsChanged, 63, none);
        // Seta traz a marca de Fn mesmo sem a tecla; não pode disparar nada.
        send(CGEventType::KeyDown, 123, held);
        send(CGEventType::KeyUp, 123, held);
        let shift = CGEventFlags(held.0 | CGEventFlags::MaskShift.0 | 0x2);
        send(CGEventType::FlagsChanged, 63, held);
        send(CGEventType::FlagsChanged, 56, shift);
        send(CGEventType::FlagsChanged, 56, held);
        send(CGEventType::FlagsChanged, 63, none);
        send(CGEventType::KeyDown, 53, none);
        let got: Vec<_> = (0..5)
            .map(|_| rx.recv_timeout(Duration::from_secs(2)).unwrap())
            .collect();
        assert_eq!(
            got,
            [
                Press(Dictate),
                Release(Dictate),
                Press(Translate),
                Release(Translate),
                Cancel
            ]
        );
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn own_events_are_ignored() {
        let shortcuts = Shortcuts {
            cancel: vec!["Escape".into()],
            ..Default::default()
        };
        let (tx, rx) = mpsc::channel();
        let mut feed = Feed::new(&shortcuts, Box::new(move |e| tx.send(e).unwrap())).unwrap();
        let event = CGEvent::new_keyboard_event(None, 53, true).unwrap();
        CGEvent::set_integer_value_field(
            Some(&event),
            CGEventField::EventSourceUnixProcessID,
            std::process::id().into(),
        );
        read_event(&mut feed, CGEventType::KeyDown, &event);
        drop(feed);
        assert!(rx.recv().is_err());
    }

    #[test]
    fn roles() {
        assert_eq!(role_accepts_text("AXTextArea"), Some(true));
        assert_eq!(role_accepts_text("AXWebArea"), Some(false));
        assert_eq!(role_accepts_text("AXGroup"), None);
        assert!(is_terminal("com.apple.terminal") && is_terminal("dev.warp.warp-stable"));
        assert!(!is_terminal("com.apple.safari"));
    }

    #[test]
    fn only_web_addresses_open() {
        for url in [
            "file:///etc/passwd",
            "calculator:",
            "",
            "javascript:alert(1)",
        ] {
            assert!(MacOs.open_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn autostart_outside_a_bundle_explains_itself() {
        let error = MacOs.set_autostart(true).unwrap_err().to_string();
        assert!(error.contains("início automático"), "{error}");
    }

    /// Só leitura: não abre diálogo nem muda o foco.
    #[test]
    fn reads_the_real_system() {
        let mac = MacOs::new();
        println!("{:?}", mac.permissions());
        println!("{:?}", mac.active_target().unwrap());
        println!("saída de som: {:?}", default_output());
        let gone = Target {
            id: "0".into(),
            ..Default::default()
        };
        assert!(matches!(
            mac.insert(&gone, "não deve sair daqui"),
            Ok(Delivery::NotDelivered(_))
        ));
    }

    /// Silencia de verdade por um instante: `cargo test -- --ignored mutes`.
    #[test]
    #[ignore = "mexe no som da máquina"]
    fn mutes_and_restores_the_default_output() {
        let device = default_output().unwrap();
        let state = || {
            (
                audio_get::<u32>(device, Muted::switch()),
                [0, 1, 2].map(|c| audio_get::<f32>(device, Muted::volume(c))),
            )
        };
        let before = state();
        let guard = MacOs.mute_others().unwrap();
        let during = state();
        drop(guard);
        println!("{before:?} -> {during:?}");
        // Com a saída já em mudo, só a escrita do mesmo valor exercita a chave.
        if let Some(mute) = before.0 {
            assert!(audio_set(device, Muted::switch(), mute));
        }
        assert!(during.0 == Some(1) || during.1.iter().flatten().all(|v| *v == 0.0));
        assert_eq!(state(), before);
    }
}
