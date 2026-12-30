// O script compila este ensaio no mesmo módulo que macos.rs, sem iniciar o Prosa.
use objc2::MainThreadOnly;
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSBackingStoreType,
    NSSecureTextField, NSTextView, NSWindow, NSWindowStyleMask,
};
use objc2_core_graphics::CGPreflightPostEventAccess;
use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize};
use prosa_core::platform::EditField;
use std::cell::Cell;

fn main() {
    let mtm = MainThreadMarker::new().unwrap();
    autoreleasepool(|_| {
        let app = NSApplication::sharedApplication(mtm);
        assert_eq!(
            app.activationPolicy(),
            NSApplicationActivationPolicy::Prohibited
        );
        println!(
            "Acessibilidade = {}, publicar eventos = {}, monitorar eventos = {}",
            trusted(),
            CGPreflightPostEventAccess(),
            CGPreflightListenEventAccess()
        );
        run_editor(mtm);
        assert!(!app.isActive());
    });
}

fn run_editor(mtm: MainThreadMarker) {
    let frame = NSRect::new(NSPoint::new(0., 0.), NSSize::new(640., 320.));
    // SAFETY: inicialização na thread principal, janela retida e nunca exibida.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            frame,
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            true,
        )
    };
    let content = window.contentView().unwrap();
    let first = NSTextView::initWithFrame(NSTextView::alloc(mtm), frame);
    let other = NSTextView::initWithFrame(NSTextView::alloc(mtm), frame);
    let password = NSSecureTextField::initWithFrame(NSSecureTextField::alloc(mtm), frame);
    content.addSubview(&password);
    let cell = password.cell().unwrap();
    assert_eq!(cell.accessibilityRole().unwrap().to_string(), "AXTextField");
    assert_eq!(
        cell.accessibilitySubrole().unwrap().to_string(),
        "AXSecureTextField"
    );

    let prefix = "📣 Olá, ";
    let selected = "reunião 🙂";
    let before = format!("{prefix}{selected} ou {selected}?");
    let range = NSRange::new(
        prefix.encode_utf16().count(),
        selected.encode_utf16().count(),
    );
    for view in [&first, &other] {
        content.addSubview(view);
        view.setAllowsUndo(true);
        view.setString(&NSString::from_str(&before));
        view.setSelectedRange(range);
        assert_eq!(
            role_accepts_text(&view.accessibilityRole().unwrap().to_string()),
            Some(true)
        );
        assert_eq!(view.accessibilitySelectedTextRange(), range);
        assert_eq!(
            view.accessibilitySelectedText().unwrap().to_string(),
            selected
        );
    }
    assert!(window.makeFirstResponder(Some(&first)));
    assert!(!window.isVisible());
    let current = || {
        let field = window.firstResponder()?.downcast::<NSTextView>().ok()?;
        let range = field.accessibilitySelectedTextRange();
        let selected = field.accessibilitySelectedText()?.to_string();
        assert_eq!(selected.encode_utf16().count(), range.length);
        Some(EditField {
            id: format!("{:p}", &*field),
            start: range.location,
            selected,
        })
    };
    let expected = current().unwrap();
    println!("OK • seleção em UTF-16 com emoji antes e dentro do trecho");

    let board = NSPasteboard::pasteboardWithUniqueName();
    assert!(board.setString_forType(ns_string!("anterior"), string_type()));
    let replacement = "amanhã às três";
    let cancel = AtomicBool::new(false);
    let check_board = || {
        assert_eq!(
            board.stringForType(string_type()).unwrap().to_string(),
            "anterior"
        );
    };
    let paste_called = Cell::new(false);
    let attempt = |change: &dyn Fn()| {
        paste_called.set(false);
        let second = Cell::new(false);
        deliver(
            &board,
            replacement,
            &cancel,
            || {
                if second.replace(true) {
                    assert_eq!(
                        board.stringForType(string_type()).unwrap().to_string(),
                        replacement
                    );
                    change();
                }
                (current().as_ref() != Some(&expected)).then_some(LOST_FOCUS)
            },
            || {
                paste_called.set(true);
                let field = window
                    .firstResponder()
                    .unwrap()
                    .downcast::<NSTextView>()
                    .unwrap();
                assert!(field.readSelectionFromPasteboard_type(&board, string_type()));
                Ok(None)
            },
        )
    };
    let unchanged = || {
        check_board();
        assert_eq!(first.string().to_string(), before);
        assert_eq!(other.string().to_string(), before);
    };
    // O ensaio obtém o subpapel da célula local em lugar de uma consulta AX entre apps.
    let generation = board.changeCount();
    let protected = deliver(
        &board,
        replacement,
        &cancel,
        || {
            let subrole = cell.accessibilitySubrole()?;
            (subrole.to_string() == "AXSecureTextField").then_some("senha")
        },
        || panic!("tentou colar em campo protegido"),
    );
    assert_eq!(protected.unwrap(), Delivery::NotDelivered("senha".into()));
    assert_eq!(board.changeCount(), generation);
    unchanged();
    println!("OK • recusa de AXSecureTextField antes de preparar a colagem");

    let lost = Delivery::NotDelivered(LOST_FOCUS.into());
    assert_eq!(
        attempt(&|| assert!(window.makeFirstResponder(Some(&other)))).unwrap(),
        lost
    );
    unchanged();
    assert!(window.makeFirstResponder(Some(&first)));
    first.setSelectedRange(range);
    let repeated = NSRange::new(
        range.location + range.length + " ou ".encode_utf16().count(),
        range.length,
    );
    assert_eq!(attempt(&|| first.setSelectedRange(repeated)).unwrap(), lost);
    unchanged();
    first.setSelectedRange(range);
    assert!(matches!(
        attempt(&|| cancel.store(true, Ordering::Relaxed)),
        Err(Error::Cancelled)
    ));
    unchanged();
    cancel.store(false, Ordering::Relaxed);
    println!("OK • troca de campo, seleção idêntica em outro ponto e cancelamento");

    // Simular outra cópia durante a segunda leitura do foco. Mesmo quando o
    // texto coincide, a nova geração pertence a quem copiou por último.
    for external in ["outra cópia", replacement] {
        let copied = Cell::new(None);
        let outcome = attempt(&|| {
            let ours = board.changeCount();
            board.clearContents();
            assert!(board.setString_forType(&NSString::from_str(external), string_type()));
            assert_ne!(board.changeCount(), ours);
            copied.set(Some(board.changeCount()));
        })
        .unwrap();
        assert_eq!(Some(board.changeCount()), copied.get());
        assert_eq!(
            board.stringForType(string_type()).unwrap().to_string(),
            external
        );
        assert!(
            !paste_called.get(),
            "colagem após outra cópia de {external:?}"
        );
        assert!(matches!(outcome, Delivery::NotDelivered(_)));
        assert_eq!(first.string().to_string(), before);
        assert_eq!(other.string().to_string(), before);
        assert_eq!(current().as_ref(), Some(&expected));
        board.clearContents();
        assert!(board.setString_forType(ns_string!("anterior"), string_type()));
    }
    println!("OK • recusa após outra cópia com texto diferente ou idêntico");

    // Formato anunciado sem dados. A cópia deve ficar intacta até que seja
    // possível preservar todos os formatos do item.
    let missing = ns_string!("br.prosa.falha");
    let types = NSArray::from_slice(&[string_type(), missing]);
    // SAFETY: área privada, sem proprietário nem retorno de chamada.
    unsafe { board.declareTypes_owner(&types, None) };
    assert!(board.setString_forType(ns_string!("anterior"), string_type()));
    let generation = board.changeCount();
    let item = board.pasteboardItems().unwrap().objectAtIndex(0);
    assert!(item.types().containsObject(missing));
    assert!(item.dataForType(missing).is_none());
    assert!(matches!(attempt(&|| {}), Err(Error::Insert(_))));
    assert!(!paste_called.get());
    assert_eq!(board.changeCount(), generation);
    unchanged();
    assert_eq!(current().as_ref(), Some(&expected));
    board.clearContents();
    assert!(board.setString_forType(ns_string!("anterior"), string_type()));
    println!("OK • recusa quando um formato da cópia anterior não pode ser lido");

    assert_eq!(attempt(&|| {}).unwrap(), Delivery::Pasted);
    check_board();
    assert_eq!(
        first.string().to_string(),
        format!("{prefix}{replacement} ou {selected}?")
    );
    assert_eq!(other.string().to_string(), before);
    let undo = first.undoManager().unwrap();
    assert!(undo.canUndo());
    undo.undo();
    unchanged();
    assert!(!window.isVisible());
    board.clearContents();
    println!("OK • colagem, restauração da área privada e desfazer nativo");
}
