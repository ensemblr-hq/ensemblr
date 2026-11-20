//! Ctrl+V (⌘V on macOS) in a text field with a [`PasteCatcher`] in front of it, against
//! GPUI's test clipboard and a stand-in for the desktop's file list.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gpui::base::Root;
use gpui::{
    AppContext as _, ClipboardItem, Context, Entity, Image, ImageFormat, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext,
    Window, div,
};
use gpui_component::input::{Paste, Textarea, TextareaState};
use tempfile::TempDir;

use super::{PasteCatcher, Pasted};
use crate::clipboard;

/// A text field with pastes caught in front of it, keeping what they
/// attached.
struct Field {
    input: Entity<TextareaState>,
    paste: PasteCatcher,
}

impl Field {
    fn new(
        attached: Rc<RefCell<Vec<Pasted>>>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let input = cx.new(|cx| TextareaState::new(window, cx));
        let paste = PasteCatcher::new(input.clone(), move |pasting, cx| {
            let attached = Rc::clone(&attached);
            cx.spawn(async move |_| {
                if let Some(pasted) = pasting.await {
                    attached.borrow_mut().push(pasted);
                }
            })
            .detach();
        });
        Self { input, paste }
    }
}

impl Render for Field {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let paste = self.paste.clone();
        div()
            .size_full()
            .capture_action(move |_: &Paste, window, cx| paste.catch(window, cx))
            .child(Textarea::new(&self.input))
    }
}

/// What a test reads after a paste.
struct Pasting<'a> {
    cx: &'a mut VisualTestContext,
    field: Entity<Field>,
    attached: Rc<RefCell<Vec<Pasted>>>,
}

impl Pasting<'_> {
    /// Puts `item` on the clipboard and presses Ctrl+V (⌘V on macOS) in the field.
    fn paste(&mut self, item: ClipboardItem) {
        self.cx.update(|_, cx| cx.write_to_clipboard(item));
        self.cx.dispatch_action(Paste);
        self.cx.run_until_parked();
    }

    fn text(&mut self) -> String {
        self.field.read_with(self.cx, |field, cx| {
            field.input.read(cx).value().to_string()
        })
    }

    fn attached(&self) -> Vec<Pasted> {
        self.attached.borrow().clone()
    }
}

/// A focused field in a window of its own.
fn field(cx: &mut TestAppContext) -> Pasting<'_> {
    cx.update(gpui_component::init);
    let attached = Rc::new(RefCell::new(Vec::new()));
    let made = Rc::new(RefCell::new(None));
    let (_, cx) = cx.add_window_view(|window, cx| {
        let field = cx.new(|cx| Field::new(Rc::clone(&attached), window, cx));
        *made.borrow_mut() = Some(field.clone());
        Root::new(field, window, cx)
    });
    let field = made.borrow_mut().take().unwrap();
    cx.update(|window, cx| {
        let input = field.read(cx).input.clone();
        input.update(cx, |input, cx| input.focus(window, cx));
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    Pasting {
        cx,
        field,
        attached,
    }
}

/// Sets the app's clipboard up with pictures kept in a directory of their
/// own and `files` as what the desktop's clipboard lists, counting how
/// often it is asked.
fn clipboard_listing(
    files: Option<Vec<PathBuf>>,
    cx: &mut TestAppContext,
) -> (TempDir, Arc<AtomicUsize>) {
    let pictures = tempfile::tempdir().unwrap();
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&asked);
    cx.update(|cx| {
        clipboard::install(
            pictures.path(),
            move || {
                counted.fetch_add(1, Ordering::SeqCst);
                files.clone()
            },
            cx,
        );
    });
    (pictures, asked)
}

#[gpui::test]
fn text_pastes_into_the_field_without_asking_for_files(cx: &mut TestAppContext) {
    let (_pictures, asked) = clipboard_listing(None, cx);
    let mut pasting = field(cx);

    pasting.paste(ClipboardItem::new_string("Book the dentist".to_owned()));

    assert_eq!(pasting.text(), "Book the dentist");
    assert_eq!(pasting.attached(), Vec::<Pasted>::new());
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[gpui::test]
fn copied_files_are_attached_instead_of_their_paths(cx: &mut TestAppContext) {
    let copied = vec![
        PathBuf::from("/home/me/report.pdf"),
        PathBuf::from("/home/me/notes.md"),
    ];
    let (_pictures, asked) = clipboard_listing(Some(copied.clone()), cx);
    let mut pasting = field(cx);

    pasting.paste(ClipboardItem::new_string(
        "/home/me/report.pdf\n/home/me/notes.md".to_owned(),
    ));

    assert_eq!(pasting.text(), "");
    assert_eq!(pasting.attached(), [Ok(copied)]);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[gpui::test]
fn a_path_pastes_as_text_when_no_files_were_copied(cx: &mut TestAppContext) {
    let (_pictures, asked) = clipboard_listing(None, cx);
    let mut pasting = field(cx);

    pasting.paste(ClipboardItem::new_string("/etc/hosts".to_owned()));

    assert_eq!(pasting.text(), "/etc/hosts");
    assert_eq!(pasting.attached(), Vec::<Pasted>::new());
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[gpui::test]
fn without_a_clipboard_set_up_a_path_pastes_as_text(cx: &mut TestAppContext) {
    let mut pasting = field(cx);

    pasting.paste(ClipboardItem::new_string("/etc/hosts".to_owned()));

    assert_eq!(pasting.text(), "/etc/hosts");
    assert_eq!(pasting.attached(), Vec::<Pasted>::new());
}

#[gpui::test]
fn a_pasted_picture_is_kept_as_a_file_and_attached(cx: &mut TestAppContext) {
    let (pictures, asked) = clipboard_listing(None, cx);
    let mut pasting = field(cx);
    let screenshot = Image::from_bytes(ImageFormat::Png, b"png bytes".to_vec());

    pasting.paste(ClipboardItem::new_image(&screenshot));

    assert_eq!(pasting.text(), "");
    let attached = pasting.attached();
    let [Ok(paths)] = attached.as_slice() else {
        panic!("expected one picture, got {attached:?}");
    };
    let [path] = paths.as_slice() else {
        panic!("expected one file, got {paths:?}");
    };
    assert_eq!(path.parent(), Some(pictures.path()));
    assert_eq!(path.extension().and_then(|it| it.to_str()), Some("png"));
    assert_eq!(std::fs::read(path).unwrap(), b"png bytes");
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[gpui::test]
fn a_picture_with_nowhere_to_go_says_why(cx: &mut TestAppContext) {
    let mut pasting = field(cx);
    let screenshot = Image::from_bytes(ImageFormat::Png, b"png bytes".to_vec());

    pasting.paste(ClipboardItem::new_image(&screenshot));

    let attached = pasting.attached();
    assert!(
        matches!(attached.as_slice(), [Err(problem)] if problem.contains("nowhere to keep")),
        "{attached:?}"
    );
}
