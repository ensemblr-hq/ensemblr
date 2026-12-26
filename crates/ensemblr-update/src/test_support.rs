//! Test doubles: a local HTTP server that plays GitHub, and on macOS small
//! signed bundles. No test touches the network.

/// Long enough that only a hang runs into it, however busy the machine.
pub(crate) const PATIENCE: std::time::Duration = std::time::Duration::from_secs(60);

/// Changes both recorded copy devices and the legacy old device after a simulated reboot.
pub(crate) fn change_recorded_device(record: &mut crate::marker::Marker) {
    record.old_dev = record.old_dev.map(|device| device ^ 1);
    record.old_stamp.as_mut().unwrap().change_recorded_device();
    record.new_stamp.as_mut().unwrap().change_recorded_device();
}

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

/// Creates a temporary directory with the same mode as production staging.
pub(crate) fn private_tempdir() -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt as _;
    tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

/// Adds verified AppImage stamps and hashes to a scratch transaction.
#[cfg(feature = "daemon")]
pub(crate) fn stamp_images(
    marker: &mut crate::marker::Marker,
    original: &std::path::Path,
    candidate: &std::path::Path,
) {
    let stamp = |path| crate::inspect::CopyStamp::read(path, None).unwrap();
    let digest = |path| {
        crate::inspect::appimage_hash(&mut crate::inspect::open_image(path).unwrap()).unwrap()
    };
    marker.old_stamp = Some(stamp(original));
    marker.new_stamp = Some(stamp(candidate));
    marker.backup_digest = Some(digest(original));
    marker.candidate_digest = Some(digest(candidate));
}

/// What the stub answers one address with.
#[derive(Debug, Clone)]
pub(crate) struct Reply {
    status: u16,
    etag: Option<String>,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Reply {
    /// A 200 with `body`.
    pub(crate) fn ok(body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            etag: None,
            headers: Vec::new(),
            body: body.into(),
        }
    }

    /// A reply with `status` and no body.
    pub(crate) fn status(status: u16) -> Self {
        Self {
            status,
            etag: None,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// The same reply with one more header.
    pub(crate) fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// The same reply with an `ETag`, which the stub answers 304 to when a
    /// request sends it back.
    pub(crate) fn with_etag(mut self, etag: &str) -> Self {
        self.etag = Some(etag.to_owned());
        self
    }
}

/// A request the stub saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    /// The path and query.
    pub(crate) path: String,
    /// The `If-None-Match` header, when sent.
    pub(crate) if_none_match: Option<String>,
}

/// A server on a free local port.
#[derive(Debug)]
pub(crate) struct Stub {
    /// `http://127.0.0.1:<port>`, no trailing slash.
    pub(crate) base: String,
    routes: Arc<Mutex<HashMap<String, Reply>>>,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Stub {
    /// Starts the server on a thread that lives as long as the test process.
    pub(crate) fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let base = format!("http://{}", listener.local_addr().expect("address"));
        let routes = Arc::new(Mutex::new(HashMap::new()));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (thread_routes, thread_seen) = (Arc::clone(&routes), Arc::clone(&seen));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                answer(&stream, &thread_routes, &thread_seen);
            }
        });
        Self { base, routes, seen }
    }

    /// Answers `path` (with its query) with `reply` from now on.
    pub(crate) fn route(&self, path: &str, reply: Reply) {
        self.routes
            .lock()
            .expect("routes")
            .insert(path.to_owned(), reply);
    }

    /// Every request so far, in order.
    pub(crate) fn seen(&self) -> Vec<Seen> {
        self.seen.lock().expect("seen").clone()
    }
}

/// Reads one request from `stream` and writes the reply its path has.
fn answer(stream: &TcpStream, routes: &Mutex<HashMap<String, Reply>>, seen: &Mutex<Vec<Seen>>) {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let path = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("/")
        .to_owned();
    let mut if_none_match = None;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) == 0 || header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("if-none-match")
        {
            if_none_match = Some(value.trim().to_owned());
        }
    }
    seen.lock().expect("seen").push(Seen {
        path: path.clone(),
        if_none_match: if_none_match.clone(),
    });
    let reply = routes
        .lock()
        .expect("routes")
        .get(&path)
        .cloned()
        .unwrap_or_else(|| Reply::status(404));
    let not_modified = reply.etag.is_some() && reply.etag == if_none_match;
    let (status, body) = if not_modified {
        (304, Vec::new())
    } else {
        (reply.status, reply.body)
    };
    let mut head = format!(
        "HTTP/1.1 {status} Stub\r\nContent-Length: {}\r\nConnection: close\r\n",
        body.len()
    );
    if let Some(etag) = &reply.etag {
        let _ = write!(head, "ETag: {etag}\r\n");
    }
    for (name, value) in &reply.headers {
        let _ = write!(head, "{name}: {value}\r\n");
    }
    head.push_str("\r\n");
    let mut stream = stream;
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body);
}

/// Builds a small bundle named `name` (`Ensemblr.app`, say) in `folder`,
/// identifier `dev.test.fixture` and `version` as its short version string,
/// signed ad hoc, with a symlink inside, and returns its path. `resource` is
/// what its data file holds.
#[cfg(target_os = "macos")]
pub(crate) fn fixture_bundle(
    folder: &std::path::Path,
    name: &str,
    version: &str,
    resource: &str,
) -> std::path::PathBuf {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::process::Command;

    let executable = name.trim_end_matches(".app");
    let bundle = folder.join(name);
    let macos = bundle.join("Contents/MacOS");
    let resources = bundle.join("Contents/Resources");
    fs::create_dir_all(&macos).expect("MacOS");
    fs::create_dir_all(&resources).expect("Resources");
    fs::copy("/usr/bin/true", macos.join(executable)).expect("executable");
    fs::copy("/usr/bin/true", macos.join("ensemblr-daemon")).expect("daemon executable");
    fs::write(resources.join("data.txt"), resource).expect("resource");
    symlink("data.txt", resources.join("alias.txt")).expect("symlink");
    fs::write(
        bundle.join("Contents/Info.plist"),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>\
             <key>CFBundleIdentifier</key><string>dev.test.fixture</string>\
             <key>CFBundleExecutable</key><string>{executable}</string>\
             <key>CFBundleShortVersionString</key><string>{version}</string>\
             <key>CFBundlePackageType</key><string>APPL</string></dict></plist>"
        ),
    )
    .expect("plist");
    let signed = Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-"])
        .arg(&bundle)
        .output()
        .expect("codesign runs");
    assert!(signed.status.success(), "{signed:?}");
    bundle
}
