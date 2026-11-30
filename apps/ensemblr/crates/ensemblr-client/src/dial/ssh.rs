//! The SSH route (ADR 0193): the system's `ssh` running the other Machine's
//! `ensemblr daemon pipe`.
//!
//! The command line is `ssh -T` with the user's own configuration (never
//! `StrictHostKeyChecking` or anything else that weakens it), multiplexed
//! through a `ControlPath` in the app's run folder so a re-dial doesn't log
//! in again. Whatever the login shell prints before the pipe's banner is
//! discarded; the child's stdout and stdin then are the connection.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{self, Cursor};
use std::path::PathBuf;
use std::pin::Pin;
use std::process::Stdio;
use std::task::{Context, Poll};
use std::time::Duration;

use ensemblr_core::product::{Channel, Product};
use ensemblr_protocol::pipe::{BANNER_SEARCH_MAX, Banner};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWrite, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, Command};
use tokio::task::JoinHandle;

use super::{Dial, DialError, Dialing, Reader, Writer};

/// How many of `ssh`'s last lines of standard error an error carries.
const STDERR_LINES: usize = 20;

/// How long `ssh` waits to connect before it gives up.
const CONNECT_TIMEOUT_SECONDS: u32 = 15;

/// How long the dial waits for the banner once `ssh` runs: well past the
/// remote `ensemblr`'s own wait for its daemon to start, so only a login
/// that never reaches it (a shell rc file reading stdin) runs out.
const BANNER_PATIENCE: Duration = Duration::from_mins(1);

/// The same while `ssh` may be asking the user for a password through the
/// askpass, which the user answers at their own pace.
const BANNER_PATIENCE_ASKING: Duration = Duration::from_mins(5);

/// Where to log in: what the user typed in the Add Environment dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshTarget {
    /// A host name, an address, or an alias from the user's `~/.ssh/config`.
    pub host: String,
    /// The user to log in as; `None` lets `ssh` decide.
    pub user: Option<String>,
    /// The port; `None` is `ssh`'s default.
    pub port: Option<u16>,
    /// `-i <file>`; `None` lets `ssh` pick, from the agent or its config.
    pub identity: Option<PathBuf>,
}

impl SshTarget {
    /// `ssh://user@host:port`, as the Environments list shows it.
    #[must_use]
    pub fn describe(&self) -> String {
        let user = self
            .user
            .as_ref()
            .map(|user| format!("{user}@"))
            .unwrap_or_default();
        let port = self.port.map(|port| format!(":{port}")).unwrap_or_default();
        format!("ssh://{user}{}{port}", self.host)
    }
}

/// The askpass `ssh` runs: this app's own executable with one variable set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Askpass {
    /// The program `SSH_ASKPASS` names.
    pub program: PathBuf,
    /// The channel's askpass variable and its value, `<socket>\t<token>`.
    pub variable: (String, String),
}

/// Reaches a daemon on another Machine through the system's `ssh` running
/// `ensemblr daemon pipe` there (ADR 0193).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshDial {
    /// Where to log in.
    pub target: SshTarget,
    /// The remote command; `None` is the default script.
    pub command: Option<String>,
    /// How `ssh` asks for a password or passphrase; `None` lets `ssh` fail
    /// instead of asking.
    pub askpass: Option<Askpass>,
    /// `-F <file>`: tests only. Production never passes it.
    pub config_file: Option<PathBuf>,
    /// Extra `-o` options: tests only (`UserKnownHostsFile`,
    /// `IdentitiesOnly`, `IdentityAgent=none`).
    pub options: Vec<String>,
    /// The folder the `ControlPath` sockets go in: [`super::ssh_control_dir`]
    /// of `<run>/ssh`.
    pub control_dir: PathBuf,
}

impl SshDial {
    /// The program's arguments, in `ssh`'s order. Test options come first:
    /// `ssh` keeps the first value it sees for an option, so they override
    /// the defaults below.
    fn arguments(&self, command: &str) -> Vec<OsString> {
        let mut args: Vec<OsString> = vec!["-T".into()];
        if let Some(config) = &self.config_file {
            args.extend(["-F".into(), config.into()]);
        }
        for option in &self.options {
            args.extend(["-o".into(), option.into()]);
        }
        let batch = if self.askpass.is_some() { "no" } else { "yes" };
        let control_path = self.control_dir.join("%C");
        for option in [
            format!("BatchMode={batch}"),
            "ControlMaster=auto".to_owned(),
            "ControlPersist=10m".to_owned(),
            format!("ControlPath={}", control_path.display()),
            "ServerAliveInterval=15".to_owned(),
            "ServerAliveCountMax=3".to_owned(),
            format!("ConnectTimeout={CONNECT_TIMEOUT_SECONDS}"),
        ] {
            args.extend(["-o".into(), option.into()]);
        }
        if let Some(port) = self.target.port {
            args.extend(["-p".into(), port.to_string().into()]);
        }
        if let Some(identity) = &self.target.identity {
            args.extend(["-i".into(), identity.into()]);
        }
        if let Some(user) = &self.target.user {
            args.extend(["-l".into(), user.into()]);
        }
        args.push(self.target.host.clone().into());
        args.push(command.into());
        args
    }

    fn failure(&self, status: Option<i32>, stderr: impl Into<String>) -> DialError {
        DialError::Ssh {
            target: self.target.describe(),
            status,
            stderr: stderr.into(),
        }
    }

    async fn open(&self) -> Result<(Reader, Writer), DialError> {
        // A host or user that starts with `-` would be an option to `ssh`.
        if self.target.host.starts_with('-')
            || self.target.host.is_empty()
            || self
                .target
                .user
                .as_deref()
                .is_some_and(|u| u.starts_with('-'))
        {
            return Err(self.failure(None, "that isn't a host name or a user name"));
        }
        super::control::prepare(&self.control_dir).map_err(|error| {
            self.failure(None, format!("{}: {error}", self.control_dir.display()))
        })?;
        let ours = Product::built().channel;
        let command = self
            .command
            .clone()
            .unwrap_or_else(|| default_command(ours));
        let mut ssh = Command::new("ssh");
        ssh.args(self.arguments(&command))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(askpass) = &self.askpass {
            ssh.env("SSH_ASKPASS", &askpass.program)
                .env("SSH_ASKPASS_REQUIRE", "force")
                .env(&askpass.variable.0, &askpass.variable.1);
        }
        let mut child = ssh
            .spawn()
            .map_err(|error| self.failure(None, format!("couldn't run ssh: {error}")))?;
        let (Some(stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(self.failure(None, "ssh has no standard streams"));
        };
        let stderr = tokio::spawn(last_lines(stderr));
        let patience = if self.askpass.is_some() {
            BANNER_PATIENCE_ASKING
        } else {
            BANNER_PATIENCE
        };
        let found = tokio::time::timeout(patience, async {
            match read_banner(stdout).await {
                Ok(found) => Ok(found),
                Err(BannerError::Closed) => Err(self.ended(&mut child, stderr).await),
                Err(BannerError::Flood) => Err(self.failure(
                    None,
                    format!("no Ensemblr banner in the first {BANNER_SEARCH_MAX} bytes"),
                )),
                Err(BannerError::Io(error)) => Err(self.failure(None, error.to_string())),
            }
        })
        .await;
        let (banner, rest, stdout) = found.map_err(|_elapsed| {
            self.failure(
                None,
                format!("no Ensemblr banner within {} s", patience.as_secs()),
            )
        })??;
        match banner {
            Banner::Failed(failure) => Err(DialError::Pipe {
                target: self.target.describe(),
                failure,
            }),
            Banner::Ready { channel, .. } if channel != ours => Err(DialError::Channel {
                target: self.target.describe(),
                theirs: channel,
                ours,
            }),
            Banner::Ready { .. } => Ok((
                Box::new(Cursor::new(rest).chain(stdout)),
                Box::new(PipeWriter {
                    stdin,
                    _child: child,
                }),
            )),
        }
    }

    /// `ssh` ended before the banner: say why.
    async fn ended(&self, child: &mut Child, stderr: JoinHandle<String>) -> DialError {
        let status = child.wait().await.ok().and_then(|status| status.code());
        let stderr = stderr.await.unwrap_or_default();
        if stderr.contains("unrecognized subcommand") {
            return DialError::NoPipe {
                target: self.target.describe(),
            };
        }
        self.failure(status, stderr)
    }
}

impl Dial for SshDial {
    fn dial(&self) -> Dialing<'_> {
        Box::pin(self.open())
    }

    fn describe(&self) -> String {
        self.target.describe()
    }
}

/// The remote command that runs `ensemblr daemon pipe` under the login
/// shell, so `PATH` is the user's. The Mac app's CLI is in its bundle, not
/// on `PATH`, so the bundle's is tried too.
#[must_use]
pub(super) fn default_command(channel: Channel) -> String {
    let app = channel.spec().mac_support_dir;
    format!(
        "exec \"$SHELL\" -lc 'for c in ensemblr \"/Applications/{app}.app/Contents/MacOS/ensemblr\" \
         \"$HOME/Applications/{app}.app/Contents/MacOS/ensemblr\"; do command -v \"$c\" >/dev/null 2>&1 \
         && exec \"$c\" daemon pipe; done; echo \"ENSEMBLR-PIPE-FAILED \
         {{\\\"kind\\\":\\\"spawn\\\",\\\"message\\\":\\\"ensemblr is not installed or is not on PATH\\\",\
         \\\"log_tail\\\":[]}}\"; exit 1'"
    )
}

enum BannerError {
    Closed,
    Flood,
    Io(io::Error),
}

/// Reads `stdout` until a line is the banner; returns it, the bytes read
/// past it, and the stream.
async fn read_banner<R: AsyncRead + Unpin>(
    mut stdout: R,
) -> Result<(Banner, Vec<u8>, R), BannerError> {
    let mut seen: Vec<u8> = Vec::new();
    let mut from = 0;
    let mut chunk = [0u8; 4096];
    loop {
        while let Some(end) = seen
            .get(from..)
            .and_then(|tail| tail.iter().position(|byte| *byte == b'\n'))
        {
            let end = from + end;
            let line =
                String::from_utf8_lossy(seen.get(from..end).unwrap_or_default()).into_owned();
            if let Some(banner) = Banner::parse(&line) {
                let rest = seen.split_off(end + 1);
                return Ok((banner, rest, stdout));
            }
            from = end + 1;
        }
        if seen.len() > BANNER_SEARCH_MAX {
            return Err(BannerError::Flood);
        }
        match stdout.read(&mut chunk).await {
            Ok(0) => return Err(BannerError::Closed),
            Ok(read) => seen.extend(chunk.iter().take(read)),
            Err(error) => return Err(BannerError::Io(error)),
        }
    }
}

/// Reads `stderr` to its end, so `ssh` never blocks on it, and keeps the
/// last lines.
async fn last_lines(stderr: ChildStderr) -> String {
    let mut lines = BufReader::new(stderr).lines();
    let mut last: VecDeque<String> = VecDeque::new();
    while let Ok(Some(line)) = lines.next_line().await {
        if last.len() == STDERR_LINES {
            last.pop_front();
        }
        last.push_back(line);
    }
    Vec::from(last).join("\n")
}

/// The child's stdin, which also owns the child: dropping the connection
/// ends `ssh`.
struct PipeWriter {
    stdin: ChildStdin,
    _child: Child,
}

impl AsyncWrite for PipeWriter {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stdin).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stdin).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stdin).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn dial() -> SshDial {
        SshDial {
            target: SshTarget {
                host: "box".to_owned(),
                user: Some("ada".to_owned()),
                port: Some(2222),
                identity: Some(PathBuf::from("/k")),
            },
            command: None,
            askpass: None,
            config_file: Some(PathBuf::from("/c")),
            options: vec!["ControlPersist=no".to_owned()],
            control_dir: PathBuf::from("/run/ssh"),
        }
    }

    #[test]
    fn the_command_line_has_the_documented_shape() {
        let args: Vec<String> = dial()
            .arguments("cmd")
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();

        assert_eq!(args[..5], ["-T", "-F", "/c", "-o", "ControlPersist=no"]);
        assert!(args.contains(&"ControlPath=/run/ssh/%C".to_owned()));
        assert!(args.contains(&"BatchMode=yes".to_owned()));
        assert_eq!(
            args[args.len() - 8..args.len() - 2],
            ["-p", "2222", "-i", "/k", "-l", "ada"]
        );
        assert_eq!(args[args.len() - 2..], ["box", "cmd"]);
    }

    #[tokio::test]
    async fn a_host_that_looks_like_an_option_is_refused() {
        let mut dial = dial();
        dial.target.host = "-oProxyCommand=x".to_owned();

        let error = dial.open().await.err().map(|error| error.to_string());

        assert!(error.is_some_and(|error| error.contains("isn't a host name")));
    }

    #[tokio::test]
    async fn the_banner_is_found_past_login_noise_and_the_bytes_after_it_are_kept() {
        let ready = Banner::Ready {
            version: 1,
            channel: Channel::Release,
        };
        let frame = [0_u8, 0, 0, 3, b'{', b'}', b'\n'];
        let mut stdout = b"Welcome to box\r\nmotd line\n".to_vec();
        stdout.extend_from_slice(format!("{}\n", ready.line()).as_bytes());
        stdout.extend_from_slice(&frame);

        let Ok((banner, rest, _)) = read_banner(stdout.as_slice()).await else {
            panic!("no banner found");
        };

        assert_eq!(banner, ready);
        assert_eq!(rest, frame);
    }

    #[test]
    fn the_default_command_runs_the_login_shell_and_names_the_channel_app() {
        let command = default_command(Channel::Release);

        assert!(command.starts_with("exec \"$SHELL\" -lc '"));
        assert!(command.contains("/Applications/Ensemblr.app/Contents/MacOS/ensemblr"));
        assert!(command.contains("daemon pipe"));
    }
}
