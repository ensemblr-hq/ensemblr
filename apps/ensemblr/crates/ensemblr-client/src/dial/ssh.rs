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
use std::net::IpAddr;
use std::path::{Path, PathBuf};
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

    /// Returns whether this target has a host and any explicit user is nonempty.
    /// Neither may start with a dash, which SSH could interpret as an option.
    fn valid_destination(&self) -> bool {
        let valid = |part: &str| !part.is_empty() && !part.starts_with('-');
        valid(&self.host) && self.user.as_deref().is_none_or(valid)
    }

    /// Returns the SSH options for this target's explicit port, identity and user.
    fn arguments(&self) -> Vec<OsString> {
        let mut args = Vec::new();
        if let Some(port) = self.port {
            args.extend(["-p".into(), port.to_string().into()]);
        }
        if let Some(identity) = &self.identity {
            args.extend(["-i".into(), identity.into()]);
        }
        if let Some(user) = &self.user {
            args.extend(["-l".into(), user.into()]);
        }
        args
    }
}

/// How long SSH configuration evaluation and DNS resolution may take together.
const WEB_HOST_TIMEOUT: Duration = Duration::from_secs(3);

/// The most bytes accepted from the SSH configuration dump.
const SSH_CONFIG_MAX_BYTES: u64 = 64 * 1024;

/// The outcome of resolving a saved SSH destination for the browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebHost {
    /// A browser host to use.
    Host(String),
    /// A confirmed alias with no usable address.
    NoAddress,
}

/// Resolves the browser destination for `target`. Returns `None` if SSH did not establish its hostname.
/// Evaluates the user's configuration without logging in and runs its `Match exec` commands.
/// The deadline stops `ssh`. A command started by `Match exec` can outlive it.
pub async fn web_host(target: &SshTarget) -> Option<WebHost> {
    web_host_with(target, None, WEB_HOST_TIMEOUT).await
}

/// Resolves `target` using optional SSH `config` within `budget`, distinguishing an
/// inconclusive SSH query from an alias whose address could not be resolved.
async fn web_host_with(
    target: &SshTarget,
    config: Option<&Path>,
    budget: Duration,
) -> Option<WebHost> {
    use tokio::time::{Instant, timeout_at};

    if !target.valid_destination() {
        tracing::debug!("invalid SSH destination for browser lookup");
        return None;
    }
    let deadline = Instant::now() + budget;
    let hostname = match timeout_at(deadline, ssh_hostname(target, config)).await {
        Ok(Some(host)) => host,
        Ok(None) => {
            tracing::debug!("SSH browser hostname could not be determined");
            return None;
        }
        Err(_) => {
            tracing::debug!("SSH browser hostname query timed out");
            return None;
        }
    };
    if hostname.eq_ignore_ascii_case(&target.host) {
        return Some(WebHost::Host(target.host.clone()));
    }
    let address = if let Ok(ip) = hostname.parse::<IpAddr>() {
        best_web_address(std::iter::once(ip))
    } else {
        timeout_at(deadline, tokio::net::lookup_host((hostname.as_str(), 0)))
            .await
            .ok()
            .and_then(Result::ok)
            .and_then(|addresses| best_web_address(addresses.map(|address| address.ip())))
    };
    Some(address.map_or_else(
        || {
            tracing::debug!("SSH alias has no usable browser address");
            WebHost::NoAddress
        },
        |ip| WebHost::Host(ip.to_string()),
    ))
}

/// Returns the effective hostname for `target` under optional SSH `config`, if the query succeeds.
async fn ssh_hostname(target: &SshTarget, config: Option<&Path>) -> Option<String> {
    let mut ssh = Command::new("ssh");
    ssh.args(["-G", "-o", "BatchMode=yes"]);
    if let Some(config) = config {
        ssh.arg("-F").arg(config);
    }
    let mut child = ssh
        .args(target.arguments())
        .arg(&target.host)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .ok()?;
    let mut output = Vec::new();
    let size = child
        .stdout
        .take()?
        .take(SSH_CONFIG_MAX_BYTES)
        .read_to_end(&mut output)
        .await
        .ok()?;
    if size as u64 >= SSH_CONFIG_MAX_BYTES || !child.wait().await.ok()?.success() {
        return None;
    }
    config_hostname(std::str::from_utf8(&output).ok()?).map(str::to_owned)
}

/// Chooses the first usable IPv4 address in `addresses`, or the first usable IPv6 address.
/// Mapped IPv4 addresses follow the same rules as native IPv4 addresses.
fn best_web_address(addresses: impl Iterator<Item = IpAddr>) -> Option<IpAddr> {
    let mut first_ipv6 = None;
    for address in addresses.map(|ip| ip.to_canonical()) {
        if address.is_loopback() || address.is_unspecified() {
            continue;
        }
        match address {
            IpAddr::V4(_) => return Some(address),
            IpAddr::V6(ip) if !ip.is_unicast_link_local() => {
                first_ipv6.get_or_insert(address);
            }
            IpAddr::V6(_) => {}
        }
    }
    first_ipv6
}

/// Extracts the effective hostname from SSH configuration `output`.
fn config_hostname(output: &str) -> Option<&str> {
    output
        .lines()
        .find_map(|line| line.strip_prefix("hostname ").map(str::trim))
        .filter(|host| !host.is_empty())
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
    /// Returns SSH arguments for the remote `command`, in SSH order. Test options come first:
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
        args.extend(self.target.arguments());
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

    /// Opens this dial's SSH pipe and returns its streams, or the dial failure.
    async fn open(&self) -> Result<(Reader, Writer), DialError> {
        if !self.target.valid_destination() {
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

/// Builds the remote daemon pipe command for `channel`. It checks current
/// Mac bundles before the login shell's `PATH` and older bundles, since a
/// saved path to the old CLI can now resolve to the GUI.
#[must_use]
pub(super) fn default_command(channel: Channel) -> String {
    let app = channel.spec().mac_support_dir;
    format!(
        "exec \"$SHELL\" -lc 'for c in \
         \"/Applications/{app}.app/Contents/MacOS/ensemblr-cli\" \
         \"$HOME/Applications/{app}.app/Contents/MacOS/ensemblr-cli\" \
         ensemblr \
         \"/Applications/{app}.app/Contents/MacOS/ensemblr\" \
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

    /// Returns a fixture dial with a port, identity and user.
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

    /// Returns the browser lookup result for `host` under isolated SSH `config` and time `budget`.
    async fn lookup(host: &str, config: &str, budget: Duration) -> Option<WebHost> {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), config).unwrap();
        let target = SshTarget {
            host: host.to_owned(),
            identity: None,
            ..dial().target
        };
        web_host_with(&target, Some(file.path()), budget).await
    }

    const BUDGET: Duration = Duration::from_secs(60);

    #[tokio::test]
    async fn web_host_uses_an_ip_hostname() {
        assert_eq!(
            lookup("box", "Host box\n HostName 192.0.2.7\n", BUDGET).await,
            Some(WebHost::Host("192.0.2.7".to_owned()))
        );
    }

    #[test]
    fn web_host_picks_usable_ipv4_before_ipv6() {
        let addresses = [
            "::1",
            "2001:db8::1",
            "fe80::1",
            "127.0.0.2",
            "::ffff:127.0.0.3",
            "192.0.2.7",
            "192.0.2.8",
        ];
        assert_eq!(
            best_web_address(addresses.into_iter().map(|ip| ip.parse().unwrap())),
            Some("192.0.2.7".parse().unwrap())
        );
        let addresses = [
            "::",
            "::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "::ffff:0.0.0.0",
            "127.0.0.9",
            "0.0.0.0",
            "2001:db8::1",
            "2001:db8::2",
        ];
        assert_eq!(
            best_web_address(addresses.into_iter().map(|ip| ip.parse().unwrap())),
            Some("2001:db8::1".parse().unwrap())
        );
        assert_eq!(
            best_web_address(["::", "0.0.0.0"].into_iter().map(|ip| ip.parse().unwrap())),
            None
        );
    }

    #[tokio::test]
    async fn web_host_marks_loopback_dns_alias_as_unusable() {
        assert_eq!(
            lookup("box", "Host box\n HostName localhost\n", BUDGET).await,
            Some(WebHost::NoAddress)
        );
    }

    #[tokio::test]
    async fn web_host_marks_a_forwarded_loopback_alias_as_unusable() {
        assert_eq!(
            lookup("box", "Host box\n HostName 127.0.0.1\n", BUDGET).await,
            Some(WebHost::NoAddress)
        );
    }

    #[tokio::test]
    async fn web_host_preserves_the_typed_name_and_ip() {
        for host in ["LoCalHost", "192.0.2.7", "FD00::7", "127.0.0.1", "::1"] {
            assert_eq!(
                lookup(host, "", BUDGET).await,
                Some(WebHost::Host(host.to_owned()))
            );
        }
    }

    #[tokio::test]
    async fn web_host_marks_an_unresolved_alias_as_unusable() {
        assert_eq!(
            lookup("box", "Host box\n HostName ensemblr-test.invalid\n", BUDGET).await,
            Some(WebHost::NoAddress)
        );
    }

    #[tokio::test]
    async fn web_host_refuses_options_before_running_ssh() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("ran");
        let config = format!(
            "Match exec \"touch '{}'\"\n HostName 192.0.2.7\n",
            marker.display()
        );
        assert_eq!(lookup("-V", &config, BUDGET).await, None);
        assert!(!marker.exists());
    }

    #[tokio::test]
    async fn web_host_passes_the_user_and_port_to_ssh() {
        let config = "Match user ada exec \"test %p = 2222\"\n HostName 192.0.2.7\n";
        assert_eq!(
            lookup("box", config, BUDGET).await,
            Some(WebHost::Host("192.0.2.7".to_owned()))
        );
    }

    #[tokio::test]
    async fn web_host_times_out_a_hanging_match_exec() {
        let budget = Duration::from_millis(500);
        let start = std::time::Instant::now();
        let host = lookup(
            "box",
            "Match exec \"sleep 90\"\n HostName 192.0.2.7\n",
            budget,
        )
        .await;
        assert_eq!(host, None);
        assert!(start.elapsed() >= budget);
        assert!(start.elapsed() < BUDGET);
    }

    #[test]
    fn web_host_reads_only_the_hostname_line() {
        assert_eq!(
            config_hostname("host box\nhostname localhost\nport 22\n"),
            Some("localhost")
        );
        assert_eq!(config_hostname("host box\nport 22\n"), None);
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
    /// Checks the login shell command and the order of the new and legacy bundle paths.
    fn the_default_command_runs_the_login_shell_and_names_the_channel_app() {
        let command = default_command(Channel::Release);

        assert!(command.starts_with("exec \"$SHELL\" -lc '"));
        let on_path = command.find(" ensemblr ").unwrap();
        for root in ["/Applications", "$HOME/Applications"] {
            let prefix = format!("{root}/Ensemblr.app/Contents/MacOS");
            let current = command.find(&format!("\"{prefix}/ensemblr-cli\"")).unwrap();
            let legacy = command.find(&format!("\"{prefix}/ensemblr\"")).unwrap();
            assert!(current < on_path && on_path < legacy);
        }
        assert!(command.contains("daemon pipe"));
    }
}
