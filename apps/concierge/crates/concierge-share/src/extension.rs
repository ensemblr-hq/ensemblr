//! The extension itself: reads what macOS brings, and has macOS open it in
//! the Concierge.app around it.
//!
//! macOS lets a sandboxed program open a file only in an app that declares
//! the file's type, which is why the app's `Info.plist` declares them all
//! (ADR 0292). It hands the app the right to read each file with it.

#![expect(
    unsafe_code,
    reason = "AppKit's and Foundation's extension classes have no safe binding"
)]

use std::env;
use std::ffi::{CString, OsStr, c_char, c_int};
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;
use std::{fs, io};

use block2::RcBlock;
use dispatch2::{MainThreadBound, run_on_main};
use nix::unistd::{User, getuid};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{
    ClassType as _, MainThreadMarker, MainThreadOnly, Message as _, define_class, msg_send,
};
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSRunningApplication, NSView,
    NSViewController, NSWorkspace, NSWorkspaceOpenConfiguration,
};
use objc2_foundation::{
    NSArray, NSBundle, NSData, NSDictionary, NSError, NSExtensionContext, NSExtensionItem,
    NSItemProvider, NSKeyedUnarchiver, NSLocalizedDescriptionKey, NSObjectProtocol, NSSecureCoding,
    NSString, NSURL,
};

use crate::handover::{Handover, Item, Piece, enclosing_app};
use crate::keep;

/// The domain of the errors the extension ends a Share with.
const ERROR_DOMAIN: &str = "dev.ensemblr.concierge.share";

/// How long the extension waits for the next attachment before it goes on
/// without the ones still missing. Photos may have to download a film first.
const PATIENCE: Duration = Duration::from_secs(120);

/// The type of every picture.
const PICTURE: &str = "public.image";

/// The type of every film and sound.
const RECORDING: &str = "public.audiovisual-content";

/// What reading one attachment came to: a piece, or why there is none.
type Read = Result<Piece, String>;

/// An attachment's place in the request: its item, then its place there.
type Place = (usize, usize);

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {
    /// The entry point of every app extension, which doesn't return.
    fn NSExtensionMain(argc: c_int, argv: *mut *mut c_char) -> c_int;
}

/// Serves the request macOS started this process for, and ends with it.
///
/// Returns failure when macOS didn't start it as an extension. The view
/// controller is registered first, since macOS looks it up by the name in the
/// extension's `Info.plist`.
#[must_use]
pub fn run() -> ExitCode {
    let _registered = ShareController::class();
    let arguments: Vec<CString> = env::args_os()
        .filter_map(|argument| CString::new(argument.into_vec()).ok())
        .collect();
    let mut pointers: Vec<*mut c_char> = arguments
        .iter()
        .map(|argument| argument.as_ptr().cast_mut())
        .chain([std::ptr::null_mut()])
        .collect();
    let count = c_int::try_from(arguments.len()).unwrap_or_default();
    // SAFETY: `pointers` holds `count` C strings and a null, as `main` gets
    // them, and both vectors live until the call returns.
    let status = unsafe { NSExtensionMain(count, pointers.as_mut_ptr()) };
    u8::try_from(status).map_or(ExitCode::FAILURE, ExitCode::from)
}

define_class!(
    /// What macOS makes for each Share. The Share menu insists on a view
    /// controller, though this one's view is empty and never seen.
    // SAFETY: `NSViewController` may be subclassed, and `ShareController`
    // does not implement `Drop`.
    #[unsafe(super(NSViewController))]
    #[name = "ConciergeShareController"]
    #[ivars = ()]
    struct ShareController;

    unsafe impl NSObjectProtocol for ShareController {}

    impl ShareController {
        /// Makes the controller macOS asked for, from no nib.
        #[unsafe(method_id(initWithNibName:bundle:))]
        fn init(
            this: Allocated<Self>,
            _nib: Option<&NSString>,
            _bundle: Option<&NSBundle>,
        ) -> Retained<Self> {
            let this = this.set_ivars(());
            let none: Option<&NSString> = None;
            let nowhere: Option<&NSBundle> = None;
            // SAFETY: the superclass's designated initializer, which takes
            // no nib at all.
            unsafe { msg_send![super(this), initWithNibName: none, bundle: nowhere] }
        }

        /// Gives the controller an empty view, in place of the nib it hasn't.
        #[unsafe(method(loadView))]
        fn load_view(&self) {
            self.setView(&NSView::new(self.mtm()));
        }

        /// Takes a Share in and sees it to its end. `context` holds it.
        #[unsafe(method(beginRequestWithExtensionContext:))]
        fn begin_request(&self, context: &NSExtensionContext) {
            // SAFETY: the superclass's own method, with what macOS passed.
            let () = unsafe { msg_send![super(self), beginRequestWithExtensionContext: context] };
            serve(context, self.mtm());
        }
    }
);

/// Reads what `context` brings, off the main thread, then hands it to the app.
///
/// Reading a picture may take a while, as when Photos fetches it first, so a
/// thread of its own waits for every attachment.
fn serve(context: &NSExtensionContext, mtm: MainThreadMarker) {
    let (sender, reads) = mpsc::channel();
    let (items, attached) = request(context, &sender);
    drop(sender);
    let context = MainThreadBound::new(context.retain(), mtm);
    thread::spawn(move || {
        let (items, problems) = with_pieces(items, attached, &reads, PATIENCE);
        for problem in &problems {
            log(problem);
        }
        run_on_main(|mtm| hand_over(context, items, problems.first(), mtm));
    });
}

/// The items `context` brings, without their attachments, and how many
/// attachments there are. Each is on its way through `reads`.
fn request(context: &NSExtensionContext, reads: &Sender<(Place, Read)>) -> (Vec<Item>, usize) {
    let mut items = Vec::new();
    let mut attached = 0;
    for input in context.inputItems() {
        let Ok(input) = input.downcast::<NSExtensionItem>() else {
            continue;
        };
        for (index, provider) in input.attachments().into_iter().flatten().enumerate() {
            read(&provider, (items.len(), index), reads.clone());
            attached += 1;
        }
        items.push(Item {
            title: input
                .attributedTitle()
                .map(|title| title.string().to_string()),
            content: input
                .attributedContentText()
                .map(|content| content.string().to_string()),
            pieces: Vec::new(),
        });
    }
    (items, attached)
}

/// `items` with the `attached` pieces that `reads` brings, in the order they
/// were shared, and why any are missing. After `patience` without another
/// piece it goes on with the ones it has.
fn with_pieces(
    mut items: Vec<Item>,
    attached: usize,
    reads: &Receiver<(Place, Read)>,
    patience: Duration,
) -> (Vec<Item>, Vec<String>) {
    let mut arrived = Vec::new();
    let mut problems = Vec::new();
    while arrived.len() < attached {
        match reads.recv_timeout(patience) {
            Ok(read) => arrived.push(read),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                problems.push("an app didn't hand over everything it shared".to_owned());
                break;
            }
        }
    }
    arrived.sort_by_key(|(place, _)| *place);
    for ((item, _), read) in arrived {
        match read {
            Ok(piece) => {
                if let Some(item) = items.get_mut(item) {
                    item.pieces.push(piece);
                }
            }
            Err(problem) => problems.push(problem),
        }
    }
    (items, problems)
}

/// Starts reading what `provider` holds, and sends it with its `place`
/// through `reads`.
///
/// A file on disk goes first, since macOS lists a file as a link too. A
/// picture or a film goes before its link, and anything that is neither a
/// link nor plain text is a file whatever it holds.
fn read(provider: &NSItemProvider, place: Place, reads: Sender<(Place, Read)>) {
    let holds = |kind: &str| provider.hasItemConformingToTypeIdentifier(&NSString::from_str(kind));
    if holds("public.file-url") {
        read_value(provider, "public.file-url", place, reads, |url| {
            file_path(&url).and_then(lasting).map(Piece::File)
        });
    } else if holds(PICTURE) {
        read_file(provider, &NSString::from_str(PICTURE), place, reads);
    } else if holds(RECORDING) {
        read_file(provider, &NSString::from_str(RECORDING), place, reads);
    } else if holds("public.url") {
        read_value(provider, "public.url", place, reads, |url| {
            Ok(Piece::Link(url))
        });
    } else if holds("public.plain-text") {
        read_value(provider, "public.plain-text", place, reads, |text| {
            Ok(Piece::Text(text))
        });
    } else if let Some(kind) = provider.registeredTypeIdentifiers().firstObject() {
        read_file(provider, &kind, place, reads);
    } else {
        let nothing = Err("an app shared something of no type".to_owned());
        let _nobody_waits = reads.send((place, nothing));
    }
}

/// Reads the text or the address `provider` holds as `kind`, and sends what
/// `piece` makes of it.
fn read_value(
    provider: &NSItemProvider,
    kind: &'static str,
    place: Place,
    reads: Sender<(Place, Read)>,
    piece: fn(String) -> Read,
) {
    let done = RcBlock::new(
        move |value: *mut ProtocolObject<dyn NSSecureCoding>, error: *mut NSError| {
            // SAFETY: macOS passes an object or null, and it lives until the
            // block returns. Every Objective-C object is an `AnyObject`.
            let value = unsafe { value.cast::<AnyObject>().as_ref() };
            let read = value
                .and_then(string)
                .ok_or_else(|| format!("couldn't read a shared {kind}: {}", reason(error)))
                .and_then(piece);
            let _nobody_waits = reads.send((place, read));
        },
    );
    // SAFETY: the block only touches a `Sender`, which any thread may use, and
    // takes the arguments the method documents.
    unsafe {
        provider.loadItemForTypeIdentifier_options_completionHandler(
            &NSString::from_str(kind),
            None,
            RcBlock::as_ptr(&done),
        );
    }
}

/// The text in `value`, which macOS gives as a string, an address, or either
/// one's bytes.
fn string(value: &AnyObject) -> Option<String> {
    if let Some(text) = value.downcast_ref::<NSString>() {
        Some(text.to_string())
    } else if let Some(url) = value.downcast_ref::<NSURL>() {
        url.absoluteString().map(|url| url.to_string())
    } else {
        let bytes = value.downcast_ref::<NSData>()?.to_vec();
        String::from_utf8(bytes).ok()
    }
}

/// The path that the `file:` address `url` names, also when it names the
/// file by its number on the disk.
fn file_path(url: &str) -> Result<PathBuf, String> {
    NSURL::URLWithString(&NSString::from_str(url))
        .and_then(|url| url.filePathURL())
        .and_then(|url| url.to_file_path())
        .ok_or_else(|| "a shared file has no path".to_owned())
}

/// `file`, or a copy the app keeps when it may be gone before the message is
/// sent. A folder goes as it is, and so does anything else that is no plain
/// file: reading a pipe could take forever.
fn lasting(file: PathBuf) -> Result<PathBuf, String> {
    home()
        .and_then(|home| {
            if keep::is_passing(&file, &home) && fs::metadata(&file)?.is_file() {
                keep::copy(&file, &kept_in(&home))
            } else {
                Ok(file)
            }
        })
        .map_err(|error| format!("couldn't copy a file that may go away: {error}"))
}

/// Reads what `provider` holds of `kind` into a file the app can keep, and
/// sends it with its `place` through `reads`. macOS takes the first type the
/// provider has that is a `kind`, and names the file after it. It deletes that
/// file when the block returns, so it is copied there.
fn read_file(
    provider: &NSItemProvider,
    kind: &NSString,
    place: Place,
    reads: Sender<(Place, Read)>,
) {
    let is_picture = kind.to_string() == PICTURE;
    let done = RcBlock::new(move |url: *mut NSURL, error: *mut NSError| {
        // SAFETY: macOS passes an address or null, and it lives until the
        // block returns.
        let file = unsafe { url.as_ref() }.and_then(NSURL::to_file_path);
        let read = file
            .ok_or_else(|| format!("couldn't read something shared: {}", reason(error)))
            .and_then(|file| {
                kept(&file, is_picture)
                    .map(Piece::File)
                    .map_err(|error| format!("couldn't keep something shared: {error}"))
            });
        let _nobody_waits = reads.send((place, read));
    });
    // SAFETY: the block only touches a `Sender` and the file system, which
    // any thread may use, and takes the arguments the method documents.
    unsafe {
        provider.loadFileRepresentationForTypeIdentifier_completionHandler(kind, &done);
    }
}

/// Keeps `file` where the app finds it, and returns its new path. When it
/// `is_picture` that an app shared from memory, it has no format, so macOS
/// gives it no extension: that one is kept as a PNG.
fn kept(file: &Path, is_picture: bool) -> io::Result<PathBuf> {
    let directory = kept_in(&home()?);
    let picture = if is_picture && file.extension().is_none() {
        png(&fs::read(file)?)
    } else {
        None
    };
    match picture {
        Some(picture) => keep::write(picture.as_slice(), OsStr::new("image.png"), &directory),
        None => keep::copy(file, &directory),
    }
}

/// The app's folder for what has no lasting file, in the cache folder of the
/// user whose home folder is `home`.
fn kept_in(home: &Path) -> PathBuf {
    home.join("Library/Caches").join(keep::KEPT_IN)
}

/// The user's home folder, from their account: `HOME` names the extension's
/// container.
fn home() -> io::Result<PathBuf> {
    User::from_uid(getuid())?
        .map(|user| user.dir)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the user has no home folder"))
}

/// The picture in `data` as a PNG: an archived `NSImage`, or a picture in a
/// format macOS reads. `None` when it holds neither.
fn png(data: &[u8]) -> Option<Vec<u8>> {
    let data = NSData::with_bytes(data);
    // SAFETY: `NSImage` supports secure coding, which this method asks for.
    let archived = unsafe {
        NSKeyedUnarchiver::unarchivedObjectOfClass_fromData_error(NSImage::class(), &data)
    };
    let picture = archived
        .ok()
        .and_then(|image| image.downcast::<NSImage>().ok())
        .and_then(|image| image.TIFFRepresentation())
        .unwrap_or(data);
    let bitmap = NSBitmapImageRep::imageRepWithData(&picture)?;
    // SAFETY: no properties are passed, so none has the wrong type.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(png.to_vec())
}

/// Opens `items` in the app around the extension, then ends the request in
/// `context`: with an error when there is nothing to open, because of
/// `problem` when there is one, or when macOS couldn't open it. macOS says so
/// on any thread, and the request ends on the main one, which `mtm` proves
/// this is.
///
/// The app isn't brought to the front, so the app the user shared from stays
/// there under the Share picker, as it does for the global shortcut.
fn hand_over(
    context: MainThreadBound<Retained<NSExtensionContext>>,
    items: Vec<Item>,
    problem: Option<&String>,
    mtm: MainThreadMarker,
) {
    let handover = Handover::of(items);
    if handover.is_empty() {
        let nothing = "nothing that was shared can go to Concierge".to_owned();
        return give_up(context.get(mtm), problem.unwrap_or(&nothing));
    }
    let extension = NSBundle::mainBundle().bundleURL().to_file_path();
    let app = extension.as_deref().and_then(enclosing_app);
    let Some(app) = app.and_then(NSURL::from_directory_path) else {
        return give_up(context.get(mtm), "the extension isn't in an app");
    };
    let configuration = NSWorkspaceOpenConfiguration::configuration();
    configuration.setActivates(false);
    configuration.setPromptsUserIfNeeded(false);
    let done = RcBlock::new(
        move |_app: *mut NSRunningApplication, error: *mut NSError| {
            // SAFETY: macOS passes an error or null, and it lives until the block
            // returns.
            let error = unsafe { error.as_ref() }.map(NSError::retain);
            run_on_main(|mtm| finish(context.get(mtm), error.as_deref()));
        },
    );
    NSWorkspace::sharedWorkspace().openURLs_withApplicationAtURL_configuration_completionHandler(
        &urls(&handover),
        &app,
        &configuration,
        Some(&done),
    );
}

/// The addresses that open `handover`: its files, then its link.
fn urls(handover: &Handover) -> Retained<NSArray<NSURL>> {
    let files = handover.files.iter().filter_map(NSURL::from_file_path);
    let link = handover
        .link
        .iter()
        .filter_map(|link| NSURL::URLWithString(&NSString::from_str(link)));
    NSArray::from_retained_slice(&files.chain(link).collect::<Vec<_>>())
}

/// Ends the request in `context`: with `error` when macOS couldn't open what
/// was shared, which is logged.
fn finish(context: &NSExtensionContext, error: Option<&NSError>) {
    match error {
        Some(error) => refuse(context, error, &described(error)),
        // SAFETY: nothing goes back to the app that shared, and no block runs.
        None => unsafe { context.completeRequestReturningItems_completionHandler(None, None) },
    }
}

/// Ends the request in `context` with `error`, and logs `why`.
fn refuse(context: &NSExtensionContext, error: &NSError, why: &str) {
    log(&format!("couldn't share to Concierge: {why}"));
    context.cancelRequestWithError(error);
}

/// Ends the request in `context` with an error of the extension's own that
/// says `why`, and logs it.
fn give_up(context: &NSExtensionContext, why: &str) {
    let description = NSString::from_str(why);
    // SAFETY: the key is a constant of Foundation's.
    let key = unsafe { NSLocalizedDescriptionKey };
    let info = NSDictionary::from_slices(&[key], &[description.as_ref() as &AnyObject]);
    // SAFETY: the description is a string, as its key asks.
    let error = unsafe {
        NSError::errorWithDomain_code_userInfo(&NSString::from_str(ERROR_DOMAIN), 1, Some(&info))
    };
    refuse(context, &error, why);
}

/// What the error macOS passed to a block says, or that it gave none.
fn reason(error: *mut NSError) -> String {
    // SAFETY: macOS passes an error or null, and it lives until the block
    // that asks returns.
    unsafe { error.as_ref() }.map_or_else(|| "macOS gave no reason".to_owned(), described)
}

/// `error` for the log, with the error under it, which says what went wrong.
/// Only their domains and codes: a description may name a file of the user's.
fn described(error: &NSError) -> String {
    let named = |error: &NSError| format!("{} {}", error.domain(), error.code());
    let cause = error.underlyingErrors().firstObject();
    match cause {
        Some(cause) => format!("{}, from {}", named(error), named(&cause)),
        None => named(error),
    }
}

/// Writes `message` to the system's log, where it shows as it is. It never
/// holds what was shared.
fn log(message: &str) {
    let Ok(message) = CString::new(message) else {
        return;
    };
    // SAFETY: both are C strings, and the format takes the one that is passed.
    unsafe { libc::syslog(libc::LOG_ERR, c"%s".as_ptr(), message.as_ptr()) };
}

#[cfg(test)]
mod tests {
    use std::slice;

    use objc2::AnyThread as _;
    use objc2_foundation::NSKeyedArchiver;

    use super::*;

    /// The bytes every PNG starts with.
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

    /// A GIF of a single dot.
    const GIF: &[u8] = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;";

    #[test]
    fn pieces_go_back_to_their_items_in_the_order_they_were_shared() {
        let (sender, reads) = mpsc::channel();
        let text = |text: &str| Piece::Text(text.to_owned());
        for (place, name) in [((1, 0), "c"), ((0, 1), "b"), ((0, 0), "a")] {
            sender.send((place, Ok(text(name)))).unwrap();
        }
        sender.send(((0, 2), Err("lost".to_owned()))).unwrap();

        let items = vec![Item::default(), Item::default()];
        let (items, problems) = with_pieces(items, 4, &reads, PATIENCE);

        assert_eq!(items[0].pieces, [text("a"), text("b")]);
        assert_eq!(items[1].pieces, [text("c")]);
        assert_eq!(problems, ["lost"]);
    }

    #[test]
    fn an_app_that_never_hands_a_piece_over_doesnt_hold_up_the_rest() {
        let file = Piece::File(PathBuf::from("/tmp/a"));
        for keeps_quiet in [true, false] {
            let (sender, reads) = mpsc::channel();
            sender.send(((0, 0), Ok(file.clone()))).unwrap();
            let quiet = keeps_quiet.then_some(sender);

            let patience = Duration::from_millis(1);
            let (items, problems) = with_pieces(vec![Item::default()], 2, &reads, patience);

            assert_eq!(items[0].pieces, slice::from_ref(&file));
            assert_eq!(problems.len(), 1);
            drop(quiet);
        }
    }

    #[test]
    fn a_shared_files_address_becomes_its_path() {
        assert_eq!(
            file_path("file:///private/tmp/a%20%23b.txt"),
            Ok(PathBuf::from("/private/tmp/a #b.txt"))
        );
        assert!(file_path("https://example.com/a.txt").is_err());
    }

    #[test]
    fn a_picture_from_memory_becomes_a_png_archived_or_not() {
        let picture = NSData::with_bytes(GIF);
        let image =
            NSImage::initWithData(NSImage::alloc(), &picture).expect("AppKit reads the GIF");
        // SAFETY: `NSImage` supports secure coding, which this asks for.
        let archive = unsafe {
            NSKeyedArchiver::archivedDataWithRootObject_requiringSecureCoding_error(&image, true)
        }
        .unwrap();

        for shared in [archive.to_vec(), picture.to_vec()] {
            assert!(png(&shared).unwrap().starts_with(PNG));
        }
        assert_eq!(png(b"no picture at all"), None);
    }
}
