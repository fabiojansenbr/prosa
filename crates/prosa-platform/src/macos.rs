//! macOS: Acessibilidade para ler foco e seleção, área de transferência com Cmd+V para
//! inserir, event tap para os atalhos, que retém só a tecla de digitação de cada um.
use crate::keys::{Feed, Key};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{
    msg_send,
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
    kAudioDevicePropertyDeviceUID, kAudioDevicePropertyMute, kAudioDevicePropertyVolumeScalar,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyTranslateUIDToDevice,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject, AudioObjectGetPropertyData,
    AudioObjectID, AudioObjectIsPropertySettable, AudioObjectPropertyAddress,
    AudioObjectSetPropertyData,
};
use objc2_core_foundation::{
    kCFBooleanTrue, kCFRunLoopDefaultMode, CFBoolean, CFData, CFDictionary, CFHash, CFMachPort,
    CFRetained, CFRunLoop, CFRunLoopRunResult, CFString, CFType, ConcreteType,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventTapOptions, CGEventTapPlacement, CGEventTapProxy, CGEventType, CGMouseButton,
    CGPreflightListenEventAccess,
};
use objc2_foundation::{
    ns_string, NSAppleEventDescriptor, NSAppleEventManager, NSArray, NSBundle, NSData, NSString,
    NSURL,
};
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use prosa_core::{
    config::Shortcuts,
    platform::{Delivery, HotkeyEvent, Permissions, Platform, Target},
    Error, Result,
};
use prosa_i18n::{nt, t};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    env,
    ffi::c_void,
    fs,
    path::{Path, PathBuf},
    ptr::{self, NonNull},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

/// Tempo para o app de destino ler a área de transferência antes de ela ser devolvida.
const READ_TIME: Duration = Duration::from_millis(500);
const AX_TIMEOUT_SECS: f32 = 0.5;
const LOST_FOCUS: &str = nt!("o app de origem perdeu o foco");
const ACCESSIBILITY: &str = nt!("permissão de Acessibilidade para o Prosa");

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

/// O sistema abriu o app por ele ser um item de início. Só vale durante a abertura, na thread
/// principal: depois disso o evento já foi embora.
pub fn launched_at_login() -> bool {
    let event = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent();
    event.is_some_and(|e| is_login_launch(&e))
}

fn is_login_launch(event: &NSAppleEventDescriptor) -> bool {
    let code = u32::from_be_bytes;
    let (id, why): (u32, Option<Retained<NSAppleEventDescriptor>>) = unsafe {
        (
            msg_send![event, eventID],
            msg_send![event, paramDescriptorForKeyword: code(*b"prdt")],
        )
    };
    id == code(*b"oapp") && why.is_some_and(|w| w.enumCodeValue() == code(*b"lgit"))
}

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
                if let Some(window) = attribute::<AXUIElement>(&element, "AXFocusedWindow") {
                    target.id = format!("{pid}:{:x}", CFHash(Some(&window)));
                    target.title = text_attribute(&window, "AXTitle").unwrap_or_default();
                }
                target.editable = attribute::<AXUIElement>(&element, "AXFocusedUIElement")
                    .and_then(|e| editable(&e));
            }
            target
        }))
    }

    fn selected_text(&self, target: &Target) -> Result<Option<String>> {
        if !trusted() {
            return Err(Error::NotConfigured(prosa_i18n::text(ACCESSIBILITY).into()));
        }
        let Some((pid, _)) = origin(target) else {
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

    fn editing_field(&self, target: &Target) -> Option<prosa_core::platform::EditField> {
        use objc2_application_services::{AXValue, AXValueType};
        use objc2_core_foundation::CFRange;
        let (pid, _) = origin(target).filter(|_| trusted() && !target.terminal)?;
        autoreleasepool(|_| {
            let focused = || attribute::<AXUIElement>(&application(pid), "AXFocusedUIElement");
            let field = focused()?;
            if editable(&field) != Some(true) {
                return None;
            }
            let interval = || {
                let object = attribute::<AXValue>(&field, "AXSelectedTextRange")?;
                let mut range = CFRange {
                    location: 0,
                    length: 0,
                };
                // SAFETY: o destino do valor AX é um CFRange gravável para o tipo solicitado.
                unsafe { object.value(AXValueType::CFRange, NonNull::from(&mut range).cast()) }
                    .then_some((
                        usize::try_from(range.location).ok()?,
                        usize::try_from(range.length).ok()?,
                    ))
            };
            let (start, len) = interval()?;
            if len > 32768 {
                return None;
            }
            let selected = if len == 0 {
                String::new()
            } else {
                text_attribute(&field, "AXSelectedText")?
            };
            if selected.encode_utf16().count() != len
                || interval()? != (start, len)
                || focused()? != field
            {
                return None;
            }
            let hash = CFHash(Some(&field));
            Some(prosa_core::platform::EditField {
                id: format!("{pid}:{hash:x}"),
                start,
                selected,
            })
        })
    }

    fn field_text(&self, target: &Target) -> Result<Option<String>> {
        let Some((pid, _)) = origin(target).filter(|_| trusted()) else {
            return Ok(None);
        };
        Ok(autoreleasepool(|_| {
            attribute::<AXUIElement>(&application(pid), "AXFocusedUIElement")
                .filter(|e| !is_password(e))
                .and_then(|e| text_attribute(&e, "AXValue"))
        }))
    }

    fn insert_checked(
        &self,
        target: &Target,
        text: &str,
        cancel: &AtomicBool,
        expected: Option<&prosa_core::platform::EditField>,
    ) -> Result<Delivery> {
        if !trusted() {
            return Ok(Delivery::NotDelivered(
                t!("falta a permissão de Acessibilidade").into(),
            ));
        }
        let _turn = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let key = paste_key();
        let paste = || {
            press_paste(key)?;
            thread::sleep(Duration::from_millis(60));
            let front = frontmost().map(|(pid, _)| pid);
            let lost = front != origin(target).map(|(pid, _)| pid);
            thread::sleep(READ_TIME);
            Ok(lost.then(|| prosa_i18n::text(LOST_FOCUS)))
        };
        autoreleasepool(|_| {
            let board = NSPasteboard::generalPasteboard();
            deliver(
                &board,
                text,
                cancel,
                || {
                    obstacle(target).or_else(|| {
                        (!self.field_matches(target, expected))
                            .then(|| prosa_i18n::text(LOST_FOCUS))
                    })
                },
                paste,
            )
        })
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
        Ok(Box::new(Muted::new(default_output()?, state_file())))
    }

    fn recover_audio(&self) {
        recover(&state_file());
    }

    fn listen(
        &self,
        shortcuts: &Shortcuts,
        on: Box<dyn Fn(HotkeyEvent) + Send + Sync>,
    ) -> Result<Box<dyn Send>> {
        let feed = Feed::new(shortcuts, on)?;
        // Criar o tap sem permissão abriria um diálogo do sistema fora de hora.
        if !trusted() && !CGPreflightListenEventAccess() {
            return Err(Error::NotConfigured(prosa_i18n::text(ACCESSIBILITY).into()));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (ready, started) = mpsc::channel();
        let guard = Listening(stop.clone());
        thread::Builder::new()
            .name("prosa-teclado".into())
            .spawn(move || run_tap(feed, &stop, &ready))
            .map_err(|e| Error::NotConfigured(t!("escuta de atalhos ({motivo})", motivo = e)))?;
        match started.recv() {
            Ok(true) => Ok(Box::new(guard)),
            _ => Err(Error::NotConfigured(prosa_i18n::text(ACCESSIBILITY).into())),
        }
    }

    fn permissions(&self) -> Permissions {
        Permissions {
            microphone: Some(microphone_status() == AVAuthorizationStatus::Authorized),
            accessibility: Some(trusted()),
            selection: true,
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
        let bad = || Error::NotConfigured(t!("endereço inválido ({url})", url = url));
        let lower = url.to_ascii_lowercase();
        if !lower.starts_with("https://") && !lower.starts_with("http://") {
            return Err(bad());
        }
        open(url).then_some(()).ok_or_else(bad)
    }

    fn set_autostart(&self, on: bool) -> Result<()> {
        let fail =
            |why: String| Error::NotConfigured(t!("início automático ({motivo})", motivo = why));
        // SMAppService existe a partir do macOS 13 e só registra um app empacotado.
        if AnyClass::get(c"SMAppService").is_none() {
            return Err(fail(t!("requer macOS 13 ou mais novo").into()));
        }
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            return Err(fail(t!("abra o Prosa pela pasta Aplicativos").into()));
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

/// Processo e janela de `Target::id`; a janela falta quando o app não a informou.
fn origin(target: &Target) -> Option<(i32, Option<&str>)> {
    let (pid, window) = match target.id.split_once(':') {
        Some((pid, window)) => (pid, Some(window)),
        None => (target.id.as_str(), None),
    };
    Some((pid.parse().ok()?, window))
}

/// Por que não dá para colar no destino agora, relendo o foco.
fn obstacle(target: &Target) -> Option<&'static str> {
    autoreleasepool(|_| {
        let front = frontmost().map(|(pid, _)| pid);
        let Some((pid, window)) = origin(target).filter(|(pid, _)| Some(*pid) == front) else {
            return Some(prosa_i18n::text(LOST_FOCUS));
        };
        let element = application(pid);
        if let Some(window) = window {
            let now = attribute::<AXUIElement>(&element, "AXFocusedWindow");
            if now.is_none_or(|w| format!("{:x}", CFHash(Some(&w))) != window) {
                return Some(t!("a janela de origem perdeu o foco"));
            }
        }
        refusal(&*attribute::<AXUIElement>(&element, "AXFocusedUIElement")?)
    })
}

fn refusal(element: &AXUIElement) -> Option<&'static str> {
    if is_password(element) {
        return Some(t!("o cursor está num campo de senha"));
    }
    (editable(element) == Some(false)).then_some(t!("o cursor não está num campo que aceite texto"))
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
    Error::Insert(t!("a área de transferência não aceitou o texto").into())
}

type Saved = Vec<Vec<(Retained<NSString>, Retained<NSData>)>>;

fn pasteboard_marks() -> [&'static NSString; 2] {
    [
        ns_string!("org.nspasteboard.TransientType"),
        ns_string!("org.nspasteboard.AutoGeneratedType"),
    ]
}

/// Uma cópia nova pode ter o mesmo texto. Também é possível acrescentar
/// itens ou formatos (por exemplo, HTML) sem mudar o contador.
fn still_ours(board: &NSPasteboard, generation: isize, expected: Option<&NSString>) -> bool {
    if board.changeCount() != generation {
        return false;
    }
    let items = board.pasteboardItems();
    let matches = match expected {
        Some(text) => items.is_some_and(|items| {
            if items.len() != 1 {
                return false;
            }
            let item = items.objectAtIndex(0);
            let marks = pasteboard_marks();
            item.types().len() == 1 + marks.len()
                && item.stringForType(string_type()).as_deref() == Some(text)
                && marks
                    .into_iter()
                    .all(|mark| item.dataForType(mark).is_some_and(|data| data.is_empty()))
        }),
        None => items.is_some_and(|items| items.is_empty()),
    };
    matches && board.changeCount() == generation
}

/// Empresta a área ao ditado. A função de colagem confere a cópia provisória
/// depois de verificar o destino e antes de enviar Cmd+V.
fn borrow_pasteboard<T>(
    board: &NSPasteboard,
    text: &str,
    paste: impl FnOnce(&dyn Fn() -> bool) -> Result<T>,
) -> Result<T> {
    let text = NSString::from_str(text);
    let item = NSPasteboardItem::new();
    let empty = NSData::new();
    let mut ok = item.setString_forType(&text, string_type());
    // Convenção de nspasteboard.org: gerenciadores de histórico ignoram o item.
    for mark in pasteboard_marks() {
        ok &= item.setData_forType(&empty, mark);
    }
    if !ok {
        return Err(clipboard_error());
    }
    let before = board.changeCount();
    let saved = save(board).ok_or_else(clipboard_error)?;
    if board.changeCount() != before {
        return Err(clipboard_error());
    }
    // Só nesta máquina: o ditado não deve ir para o iPhone pela Área de Transferência Universal.
    let generation =
        board.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
    if !still_ours(board, generation, None) {
        return Err(clipboard_error());
    }
    if !write(board, vec![item]) {
        restore(board, saved, generation, None);
        return Err(clipboard_error());
    }
    let result = paste(&|| still_ours(board, generation, Some(&text)));
    restore(board, saved, generation, Some(&text));
    result
}

/// Copiar o conteúdo anterior pode demorar: o foco e o cancelamento são conferidos antes disso
/// e de novo logo antes de colar. `obstacle` e `paste` dizem por que o texto não chegou.
fn deliver(
    board: &NSPasteboard,
    text: &str,
    cancel: &AtomicBool,
    obstacle: impl Fn() -> Option<&'static str>,
    paste: impl FnOnce() -> Result<Option<&'static str>>,
) -> Result<Delivery> {
    let check = || match (obstacle(), cancel.load(Ordering::Relaxed)) {
        (_, true) => Err(Error::Cancelled),
        (why, false) => Ok(why),
    };
    let problem = match check()? {
        None => borrow_pasteboard(board, text, |ours| match check()? {
            None if !ours() => Ok(Some(t!("a área de transferência não aceitou o texto"))),
            None if cancel.load(Ordering::Relaxed) => Err(Error::Cancelled),
            None => paste(),
            why => Ok(why),
        })?,
        why => why,
    };
    Ok(problem.map_or(Delivery::Pasted, |why| Delivery::NotDelivered(why.into())))
}

/// Um erro de leitura não equivale a uma área vazia. Só a substituímos se
/// todos os formatos puderem ser guardados e a lista continuar a mesma.
fn save(board: &NSPasteboard) -> Option<Saved> {
    let items = board.pasteboardItems()?;
    let mut saved = Vec::with_capacity(items.len());
    for item in items.iter() {
        let types = item.types();
        if types.is_empty() {
            return None;
        }
        let mut formats = Vec::with_capacity(types.len());
        for kind in types.iter() {
            let data = item.dataForType(&kind)?;
            formats.push((kind, data));
        }
        saved.push(formats);
    }
    let current = board.pasteboardItems()?;
    if current.len() != saved.len() {
        return None;
    }
    for (item, formats) in current.iter().zip(&saved) {
        if !item
            .types()
            .iter()
            .eq(formats.iter().map(|(kind, _)| kind.clone()))
        {
            return None;
        }
    }
    Some(saved)
}

fn restore(
    board: &NSPasteboard,
    saved: Saved,
    mut generation: isize,
    mut expected: Option<&NSString>,
) {
    for _ in 0..3 {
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
        // Reconstruir os itens e esperar entre tentativas pode demorar.
        // Nunca limpar uma cópia recebida nesse intervalo.
        if !still_ours(board, generation, expected) {
            return;
        }
        generation = board.clearContents();
        expected = None;
        if items.is_empty() || !still_ours(board, generation, None) || write(board, items) {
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

fn press_paste(code: u16) -> Result<()> {
    let fail = || Error::Insert(t!("o sistema não criou a tecla de colar").into());
    // Fonte própria: as teclas que o usuário ainda segura não se misturam ao Cmd+V.
    let source = CGEventSource::new(CGEventSourceStateID::Private).ok_or_else(fail)?;
    CGEventSource::set_local_events_suppression_interval(Some(&source), 0.0);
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
    stop: &'a AtomicBool,
}

/// Vezes seguidas em que o sistema desligou o tap por demora.
#[derive(Default)]
struct Stalls {
    count: u32,
    last: Option<Instant>,
}

impl Stalls {
    const MAX: u32 = 3;

    fn add(&mut self, now: Instant) {
        let recent = |l| now.saturating_duration_since(l) < Duration::from_secs(60);
        self.count = if self.last.is_some_and(recent) {
            self.count + 1
        } else {
            1
        };
        self.last = Some(now);
    }

    fn too_many(&self) -> bool {
        self.count >= Self::MAX
    }
}

extern "C" {
    fn pthread_set_qos_class_self_np(class: u32, relative: i32) -> i32;
}

/// Cada tecla do sistema espera a resposta de um tap ativo. Por isso a thread tem prioridade de
/// interface, e o tap volta a ser só de escuta se faltar permissão ou se ele atrasar demais.
fn run_tap(feed: Feed, stop: &AtomicBool, ready: &mpsc::Sender<bool>) {
    const USER_INTERACTIVE: u32 = 0x21;
    unsafe { pthread_set_qos_class_self_np(USER_INTERACTIVE, 0) };
    let tap = Tap {
        feed: RefCell::new(feed),
        stop,
    };
    let mut stalls = Stalls::default();
    let mut ready = Some(ready);
    while !stop.load(Ordering::Relaxed) {
        let active = trusted() && !stalls.too_many();
        let opened = active
            .then(|| open_tap(&tap, CGEventTapOptions::Default))
            .flatten()
            .map(|port| (port, true))
            .or_else(|| {
                let allowed = trusted() || CGPreflightListenEventAccess();
                let port = allowed.then(|| open_tap(&tap, CGEventTapOptions::ListenOnly));
                Some((port.flatten()?, false))
            });
        if let Some(ready) = ready.take() {
            let _ = ready.send(opened.is_some());
            if opened.is_none() {
                return;
            }
        }
        match opened {
            Some((port, active)) => {
                serve_tap(&tap, &port, active, &mut stalls);
                port.invalidate();
            }
            // A permissão foi retirada com o app aberto; pode voltar.
            None => thread::sleep(Duration::from_secs(1)),
        }
    }
}

/// `tap` precisa viver até a porta ser invalidada.
fn open_tap(tap: &Tap, options: CGEventTapOptions) -> Option<CFRetained<CFMachPort>> {
    let bit = |t: CGEventType| 1u64 << t.0;
    let mut mask =
        bit(CGEventType::KeyDown) | bit(CGEventType::KeyUp) | bit(CGEventType::FlagsChanged);
    if tap.feed.borrow().matcher().uses_mouse() {
        mask |= bit(CGEventType::OtherMouseDown) | bit(CGEventType::OtherMouseUp);
    }
    let port = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::TailAppendEventTap,
            options,
            mask,
            Some(on_event),
            ptr::from_ref(tap).cast_mut().cast(),
        )
    }?;
    let source = CFMachPort::new_run_loop_source(None, Some(&port), 0);
    let (Some(source), Some(current)) = (source, CFRunLoop::current()) else {
        port.invalidate();
        return None;
    };
    current.add_source(Some(&source), unsafe { kCFRunLoopDefaultMode });
    Some(port)
}

/// Volta quando a escuta acaba ou quando o tap precisa ser criado de novo.
fn serve_tap(tap: &Tap, port: &CFMachPort, active: bool, stalls: &mut Stalls) {
    let mode = unsafe { kCFRunLoopDefaultMode };
    loop {
        let wait = tap.feed.borrow().wait().unwrap_or(Duration::from_secs(1));
        let ran = CFRunLoop::run_in_mode(mode, wait.as_secs_f64(), true);
        if tap.stop.load(Ordering::Relaxed) {
            return;
        }
        tap.feed.borrow_mut().tick();
        let enabled = CGEvent::tap_is_enabled(port);
        // Manter ou religar um tap ativo sem a permissão travaria o teclado.
        let quiet = ran == CFRunLoopRunResult::TimedOut;
        if active && (quiet || !enabled) && !trusted() {
            return;
        }
        if !enabled {
            stalls.add(Instant::now());
            if active && stalls.too_many() {
                return;
            }
            CGEvent::tap_enable(port, true);
        }
    }
}

/// Devolver nulo retém o evento. O aviso de que o tap foi desligado também passa por aqui, sem
/// evento; quem o religa é [`serve_tap`], que roda logo em seguida.
unsafe extern "C-unwind" fn on_event(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    info: *mut c_void,
) -> *mut CGEvent {
    let tap = unsafe { &*info.cast::<Tap>() };
    let disabled = matches!(
        kind,
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
    );
    if !disabled && !tap.stop.load(Ordering::Relaxed) {
        if let Ok(mut feed) = tap.feed.try_borrow_mut() {
            if read_event(&mut feed, kind, unsafe { event.as_ref() }) {
                return ptr::null_mut();
            }
        }
    }
    event.as_ptr()
}

/// Devolve `true` se o app em foco não deve receber o evento.
fn read_event(feed: &mut Feed, kind: CGEventType, event: &CGEvent) -> bool {
    let field = |f| CGEvent::integer_value_field(Some(event), f);
    // O Cmd+V que o próprio Prosa envia.
    if field(CGEventField::EventSourceUnixProcessID) == i64::from(std::process::id()) {
        return false;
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
                CGEventType::FlagsChanged if !key.is_modifier() => return false,
                CGEventType::FlagsChanged => modifier_down(key, flags),
                _ => kind == CGEventType::KeyDown,
            };
            feed.sync(|k| k == key || still_down(k, flags));
            (key, down)
        }
        _ => return false,
    };
    feed.key(key, down)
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
    // O estado da sessão não registra a tecla retida; o do teclado físico, sim.
    let hardware = CGEventSourceStateID::HIDSystemState;
    match key {
        k if k.is_modifier() => modifier_down(k, flags),
        Key::Named(n) if n.starts_with("Mouse") => n[5..].parse::<u32>().is_ok_and(|b| {
            let down = |s| CGEventSource::button_state(s, CGMouseButton(b - 1));
            down(state) || down(hardware)
        }),
        k => k.mac_code().is_some_and(|c| {
            CGEventSource::key_state(state, c) || CGEventSource::key_state(hardware, c)
        }),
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

/// `T` precisa ser o tipo exato da propriedade (`u32`, `f32` ou, para ponteiros, `usize`).
fn audio_get<T: Copy + Default>(id: AudioObjectID, at: AudioObjectPropertyAddress) -> Option<T> {
    audio_find(id, at, None)
}

/// Como [`audio_get`], para as propriedades que recebem um texto como argumento.
fn audio_find<T: Copy + Default>(
    id: AudioObjectID,
    at: AudioObjectPropertyAddress,
    argument: Option<&CFString>,
) -> Option<T> {
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            NonNull::from(&at),
            argument.map_or(0, |_| size_of::<&CFString>() as u32),
            argument
                .as_ref()
                .map_or(ptr::null(), |a| ptr::from_ref(a).cast()),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    (status == 0 && size as usize == size_of::<T>()).then_some(value)
}

fn audio_settable(id: AudioObjectID, at: AudioObjectPropertyAddress) -> bool {
    let mut settable = 0;
    let status = unsafe {
        AudioObjectIsPropertySettable(id, NonNull::from(&at), NonNull::from(&mut settable))
    };
    status == 0 && settable != 0
}

fn audio_set<T: Copy>(id: AudioObjectID, at: AudioObjectPropertyAddress, value: T) -> bool {
    audio_settable(id, at)
        && unsafe {
            AudioObjectSetPropertyData(
                id,
                NonNull::from(&at),
                0,
                ptr::null(),
                size_of::<T>() as u32,
                NonNull::from(&value).cast(),
            ) == 0
        }
}

/// Nome da saída que não muda quando o serviço de som ou o computador reinicia.
fn device_uid(device: AudioObjectID) -> Option<String> {
    let at = address(
        kAudioDevicePropertyDeviceUID,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain,
    );
    let uid = NonNull::new(audio_get::<usize>(device, at)? as *mut CFString)?;
    Some(unsafe { CFRetained::from_raw(uid) }.to_string())
}

fn device_by_uid(uid: &str) -> Option<AudioObjectID> {
    let at = address(
        kAudioHardwarePropertyTranslateUIDToDevice,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain,
    );
    let system = kAudioObjectSystemObject as AudioObjectID;
    audio_find::<AudioObjectID>(system, at, Some(&CFString::from_str(uid))).filter(|&id| id != 0)
}

fn default_output() -> Result<AudioObjectID> {
    let at = address(
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain,
    );
    audio_get::<AudioObjectID>(kAudioObjectSystemObject as AudioObjectID, at)
        .filter(|&id| id != 0)
        .ok_or_else(|| Error::NotConfigured(t!("saída de som").into()))
}

/// Onde fica anotado o que o Prosa silenciou, enquanto estiver em silêncio. `PROSA_HOME` como
/// no resto do app.
fn state_file() -> PathBuf {
    env::var_os("PROSA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            let home = env::home_dir().unwrap_or_else(env::temp_dir);
            home.join("Library/Application Support/prosa")
        })
        .join("mudo.json")
}

/// O que foi mudado numa saída de som.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
struct Hushed {
    uid: String,
    by_switch: bool,
    /// Canal e volume anterior, nas saídas que não têm a chave de mudo.
    volumes: Vec<(u32, f32)>,
}

impl Hushed {
    fn is_empty(&self) -> bool {
        !self.by_switch && self.volumes.is_empty()
    }

    /// Sem o arquivo ainda dá para silenciar; só não há como desfazer depois de uma queda.
    fn save(&self, file: &Path) {
        let _ = file.parent().map(fs::create_dir_all);
        let _ = serde_json::to_vec(self).map(|text| fs::write(file, text));
    }

    /// Desfaz só o que ainda está como o Prosa deixou.
    fn undo(&self, device: AudioObjectID) {
        if self.by_switch && audio_get::<u32>(device, switch()) == Some(1) {
            audio_set(device, switch(), 0u32);
        }
        for &(channel, before) in &self.volumes {
            if audio_get::<f32>(device, volume(channel)) == Some(0.0) {
                audio_set(device, volume(channel), before);
            }
        }
    }
}

/// Saída silenciada até o guarda ser solto.
struct Muted {
    device: AudioObjectID,
    hushed: Hushed,
    file: PathBuf,
}

impl Muted {
    fn new(device: AudioObjectID, file: PathBuf) -> Self {
        let mut hushed = Hushed {
            uid: device_uid(device).unwrap_or_default(),
            ..Default::default()
        };
        let switched = audio_get::<u32>(device, switch());
        // Em cada passo, primeiro anota e depois silencia: uma queda no meio não deixa rastro.
        if switched == Some(0) && audio_settable(device, switch()) {
            hushed.by_switch = true;
            hushed.save(&file);
            hushed.by_switch = audio_set(device, switch(), 1u32);
            if !hushed.by_switch {
                let _ = fs::remove_file(&file);
            }
        }
        // Já em mudo, não há o que fazer.
        if matches!(switched, None | Some(0)) && !hushed.by_switch {
            hushed.volumes = (0..=2)
                .filter(|&c| audio_settable(device, volume(c)))
                .filter_map(|c| Some((c, audio_get::<f32>(device, volume(c))?)))
                .filter(|(_, v)| *v > 0.0)
                .collect();
            if !hushed.is_empty() {
                hushed.save(&file);
                for &(channel, _) in &hushed.volumes {
                    audio_set(device, volume(channel), 0f32);
                }
            }
        }
        Self {
            device,
            hushed,
            file,
        }
    }
}

impl Drop for Muted {
    fn drop(&mut self) {
        // Vazio, o arquivo pode ser de outra gravação que ainda está devolvendo o som.
        if !self.hushed.is_empty() {
            self.hushed.undo(self.device);
            let _ = fs::remove_file(&self.file);
        }
    }
}

/// Desfaz o que uma queda deixou anotado. Com a saída desconectada, fica para a próxima vez.
fn recover(file: &Path) {
    let Ok(text) = fs::read(file) else { return };
    if let Ok(hushed) = serde_json::from_slice::<Hushed>(&text) {
        let Some(device) = device_by_uid(&hushed.uid) else {
            return;
        };
        hushed.undo(device);
    }
    let _ = fs::remove_file(file);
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

        let seen = borrow_pasteboard(&b.board, "olá, açafrão 🙂", |_| {
            assert!(b.has("org.nspasteboard.TransientType"));
            Ok(b.text())
        });
        assert_eq!(seen.unwrap().as_deref(), Some("olá, açafrão 🙂"));

        assert_eq!(b.text().as_deref(), Some("antes"));
        let saved = save(&b.board).unwrap();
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
        borrow_pasteboard(&b.board, "ditado", |_| {
            b.board.clearContents();
            b.board
                .setString_forType(ns_string!("copiado agora"), string_type());
            Ok(())
        })
        .unwrap();
        assert_eq!(b.text().as_deref(), Some("copiado agora"));
    }

    #[test]
    fn changed_contents_without_a_new_generation_cannot_be_pasted_or_restored_over() {
        let b = Board::new();
        let cancel = AtomicBool::new(false);
        for append in [false, true] {
            b.board.clearContents();
            assert!(b
                .board
                .setString_forType(ns_string!("antes"), string_type()));
            let check = || {
                if b.text().as_deref() == Some("ditado") {
                    if append {
                        let second = NSPasteboardItem::new();
                        assert!(second.setString_forType(ns_string!("extra"), string_type()));
                        assert!(write(&b.board, vec![second]));
                    } else {
                        assert!(b.board.setString_forType(ns_string!("nova"), string_type()));
                    }
                }
                None
            };
            let delivery = deliver(&b.board, "ditado", &cancel, check, || panic!("colou")).unwrap();
            assert!(matches!(delivery, Delivery::NotDelivered(_)));
            if append {
                assert_eq!(b.board.pasteboardItems().unwrap().len(), 2);
            } else {
                assert_eq!(b.text().as_deref(), Some("nova"));
            }
        }
    }

    #[test]
    fn a_rich_text_alternative_cannot_hijack_the_paste() {
        let b = Board::new();
        let html = ns_string!("public.html");
        let other = ns_string!("<b>outro</b>");
        let check = || {
            if b.text().as_deref() == Some("ditado") {
                assert!(b.board.setString_forType(other, html));
            }
            None
        };
        let delivery = deliver(&b.board, "ditado", &AtomicBool::new(false), check, || {
            panic!("colou")
        })
        .unwrap();
        assert!(matches!(delivery, Delivery::NotDelivered(_)));
        assert_eq!(b.board.stringForType(html).as_deref(), Some(other));
    }

    #[test]
    fn restore_abandons_the_saved_items_if_the_clipboard_was_replaced() {
        let b = Board::new();
        assert!(b
            .board
            .setString_forType(ns_string!("antes"), string_type()));
        let saved = save(&b.board).unwrap();
        let generation = b.board.clearContents();
        b.board.clearContents();
        assert!(b.board.setString_forType(ns_string!("nova"), string_type()));
        restore(&b.board, saved, generation, None);
        assert_eq!(b.text().as_deref(), Some("nova"));
    }

    #[test]
    fn empty_pasteboard_and_failures_leave_nothing_behind() {
        let b = Board::new();
        b.board.clearContents();
        let failed: Result<()> =
            borrow_pasteboard(&b.board, "segredo", |_| Err(Error::Insert("x".into())));
        assert!(failed.is_err());
        assert_eq!(b.text(), None);
    }

    #[test]
    fn focus_and_cancel_are_checked_again_right_before_the_paste_key() {
        let b = Board::new();
        b.board.clearContents();
        b.board
            .setString_forType(ns_string!("antes"), string_type());
        let cancel = AtomicBool::new(false);
        let never = || -> Result<Option<&'static str>> { panic!("colou") };
        // A segunda conferência já acontece com o ditado na área de transferência.
        let borrowed = || b.text().as_deref() == Some("ditado");
        let password = || borrowed().then_some("senha");
        assert_eq!(
            deliver(&b.board, "ditado", &cancel, password, never).unwrap(),
            Delivery::NotDelivered("senha".into())
        );
        assert_eq!(b.text().as_deref(), Some("antes"));
        let cancelling = || {
            cancel.store(borrowed(), Ordering::Relaxed);
            None
        };
        let result = deliver(&b.board, "ditado", &cancel, cancelling, never);
        assert!(matches!(result, Err(Error::Cancelled)));
        assert_eq!(b.text().as_deref(), Some("antes"));

        cancel.store(false, Ordering::Relaxed);
        let paste = || Ok(None);
        assert_eq!(
            deliver(&b.board, "ditado", &cancel, || None, paste).unwrap(),
            Delivery::Pasted
        );
        assert_eq!(b.text().as_deref(), Some("antes"));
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
            assistant: vec![],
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
            read_event(&mut feed, kind, &event)
        };
        let (none, held) = (CGEventFlags(0), CGEventFlags::MaskSecondaryFn);
        assert!(!send(CGEventType::FlagsChanged, 63, held));
        send(CGEventType::FlagsChanged, 63, none);
        // Seta traz a marca de Fn mesmo sem a tecla; não pode disparar nada.
        send(CGEventType::KeyDown, 123, held);
        send(CGEventType::KeyUp, 123, held);
        let shift = CGEventFlags(held.0 | CGEventFlags::MaskShift.0 | 0x2);
        send(CGEventType::FlagsChanged, 63, held);
        send(CGEventType::FlagsChanged, 56, shift);
        send(CGEventType::FlagsChanged, 56, held);
        send(CGEventType::FlagsChanged, 63, none);
        // Sem gravação, o Esc segue para o app.
        assert!(!send(CGEventType::KeyDown, 53, none));
        assert!(!send(CGEventType::KeyUp, 53, none));
        send(CGEventType::FlagsChanged, 63, held);
        assert!(send(CGEventType::KeyDown, 49, held));
        assert!(send(CGEventType::KeyDown, 49, held));
        assert!(send(CGEventType::KeyUp, 49, held));
        assert!(!send(CGEventType::FlagsChanged, 63, none));
        assert!(!send(CGEventType::KeyDown, 49, none));
        let got: Vec<_> = (0..7)
            .map(|_| rx.recv_timeout(Duration::from_secs(2)).unwrap())
            .collect();
        assert_eq!(
            got,
            [
                Press(Dictate),
                Release(Dictate),
                Press(Translate),
                Release(Translate),
                Cancel,
                Press(Ask),
                Release(Ask)
            ]
        );
        assert!(rx.try_recv().is_err());
    }

    /// As teclas cruas do macOS até a gravação, com os atalhos de fábrica e o relógio de verdade.
    #[test]
    fn second_shortcut_in_a_long_dictation_does_not_end_it() {
        use prosa_core::session::{
            Action::{Finish, Start},
            Mode::*,
        };
        let (mut feed, actions) = crate::keys::with_session(&Shortcuts {
            dictate: vec!["Fn".into()],
            ask: vec!["Fn+Space".into()],
            translate: vec!["Fn+Shift".into()],
            assistant: vec![],
            cancel: vec!["Escape".into()],
        });
        let mut send = |kind, code: u16, flags, after: u64| {
            let event = CGEvent::new_keyboard_event(None, code, true).unwrap();
            CGEvent::set_type(Some(&event), kind);
            CGEvent::set_flags(Some(&event), flags);
            CGEvent::set_integer_value_field(
                Some(&event),
                CGEventField::EventSourceUnixProcessID,
                0,
            );
            let taken = read_event(&mut feed, kind, &event);
            // O que `serve_tap` faz entre um evento e outro.
            let end = Instant::now() + Duration::from_millis(after);
            while Instant::now() < end {
                let left = end - Instant::now();
                thread::sleep(feed.wait().map_or(left, |w| w.min(left)));
                feed.tick();
            }
            taken
        };
        let (none, held) = (CGEventFlags(0), CGEventFlags::MaskSecondaryFn);
        let shift = CGEventFlags(held.0 | CGEventFlags::MaskShift.0 | 0x2);
        let next = || actions.recv_timeout(Duration::from_secs(2)).unwrap();
        send(CGEventType::FlagsChanged, 63, held, 800);
        assert_eq!(next(), Start(Dictate));
        assert!(send(CGEventType::KeyDown, 49, held, 100));
        assert!(send(CGEventType::KeyUp, 49, held, 100));
        send(CGEventType::FlagsChanged, 56, shift, 300);
        send(CGEventType::FlagsChanged, 56, held, 100);
        assert!(actions.try_recv().is_err());
        send(CGEventType::FlagsChanged, 63, none, 0);
        assert_eq!(next(), Finish(Dictate));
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
        assert!(!read_event(&mut feed, CGEventType::KeyDown, &event));
        drop(feed);
        assert!(rx.recv().is_err());
    }

    #[test]
    fn only_repeated_stalls_give_up_the_active_tap() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut stalls = Stalls::default();
        for secs in [0, 100, 200, 210] {
            stalls.add(at(secs));
            assert!(!stalls.too_many());
        }
        stalls.add(at(220));
        assert!(stalls.too_many());
    }

    #[test]
    fn target_id_carries_process_and_window() {
        let of = |id: &str| {
            let id = id.to_owned();
            origin(&Target {
                id,
                ..Default::default()
            })
            .map(|(pid, window)| (pid, window.map(str::to_owned)))
        };
        assert_eq!(of("812:63f1"), Some((812, Some("63f1".into()))));
        assert_eq!(of("812"), Some((812, None)));
        assert_eq!(of(""), None);
    }

    #[test]
    fn login_launch_is_recognized() {
        let event = |id: &[u8; 4], why: Option<&[u8; 4]>| unsafe {
            let code = u32::from_be_bytes;
            let event: Retained<NSAppleEventDescriptor> = msg_send![
                AnyClass::get(c"NSAppleEventDescriptor").unwrap(),
                appleEventWithEventClass: code(*b"aevt"),
                eventID: code(*id),
                targetDescriptor: None::<&NSAppleEventDescriptor>,
                returnID: -1i16,
                transactionID: 0i32,
            ];
            if let Some(why) = why {
                let why = NSAppleEventDescriptor::descriptorWithEnumCode(code(*why));
                let () = msg_send![&event, setParamDescriptor: &*why, forKeyword: code(*b"prdt")];
            }
            is_login_launch(&event)
        };
        assert!(event(b"oapp", Some(b"lgit")));
        assert!(!event(b"oapp", Some(b"svit")));
        assert!(!event(b"oapp", None));
        assert!(!event(b"rapp", Some(b"lgit")));
        assert!(!launched_at_login());
    }

    fn scratch(name: &str) -> PathBuf {
        env::temp_dir().join(format!("prosa-{}-{name}.json", std::process::id()))
    }

    #[test]
    fn recovery_waits_for_a_missing_output_and_drops_a_broken_note() {
        let file = scratch("recuperar");
        recover(&file);
        let hushed = Hushed {
            uid: "saída que não existe".into(),
            by_switch: true,
            volumes: vec![(1, 0.37)],
        };
        hushed.save(&file);
        let saved: Hushed = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(saved, hushed);
        recover(&file);
        assert!(file.exists());
        fs::write(&file, "{\"uid\":").unwrap();
        recover(&file);
        assert!(!file.exists());
    }

    #[test]
    fn output_is_found_again_by_its_lasting_name() {
        // Máquina sem saída de som não tem o que procurar.
        if let Ok(device) = default_output() {
            let uid = device_uid(device).unwrap();
            assert_eq!(device_by_uid(&uid), Some(device), "{uid}");
        }
        assert_eq!(device_by_uid("saída que não existe"), None);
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
            mac.insert(&gone, "não deve sair daqui", &AtomicBool::new(false)),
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
                audio_get::<u32>(device, switch()),
                [0, 1, 2].map(|c| audio_get::<f32>(device, volume(c))),
            )
        };
        let before = state();
        let file = scratch("mudo");
        let guard = Muted::new(device, file.clone());
        let during = state();
        assert_eq!(file.exists(), !guard.hushed.is_empty());
        drop(guard);
        assert!(!file.exists());
        assert_eq!(state(), before);
        // Uma queda: ninguém solta o guarda, e a próxima abertura desfaz.
        std::mem::forget(Muted::new(device, file.clone()));
        assert_eq!(state(), during);
        recover(&file);
        assert!(!file.exists());
        println!("{before:?} -> {during:?}");
        // Com a saída já em mudo, só a escrita do mesmo valor exercita a chave.
        if let Some(mute) = before.0 {
            assert!(audio_set(device, switch(), mute));
        }
        assert!(during.0 == Some(1) || during.1.iter().flatten().all(|v| *v == 0.0));
        assert_eq!(state(), before);
    }
}
