//! The app's side of askpass (phase 19 §8.2, ADR 0190): a listener on a
//! Unix socket beside the single-instance one, a one-time token per dial,
//! and what to do with each question `ssh` asks. A password or passphrase is
//! answered from the app's keyring, else asked in a dialog; the secret never
//! reaches the Environment.

use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ensemblr_client::Askpass;
use ensemblr_core::EnvironmentId;
use ensemblr_core::product::{Channel, Product};
use ensemblr_secrets::{Key, Secret, Store};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::askpass::{LINE_MAX, Reply, Request, variable};

/// How long a connection may sit idle before the listener drops it.
const READ_WAIT: Duration = Duration::from_secs(10);

/// What `ssh` is asking for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PromptKind {
    /// `user@host's password:`.
    Password,
    /// `Enter passphrase for key '<file>':`.
    Passphrase {
        /// The key file `ssh` names.
        file: String,
    },
    /// `Are you sure you want to continue connecting (yes/no/[fingerprint])?`
    HostKey,
    /// Two-factor, keyboard-interactive, anything else: shown verbatim.
    Other,
}

impl PromptKind {
    /// What `prompt` is, by `ssh`'s own words, or by its `confirm` kind.
    pub(crate) fn of(prompt: &str, kind: Option<&str>) -> Self {
        let lower = prompt.to_lowercase();
        if kind == Some("confirm") || lower.contains("are you sure you want to continue connecting")
        {
            return Self::HostKey;
        }
        if let Some(file) = passphrase_file(prompt) {
            return Self::Passphrase { file };
        }
        if lower.trim_end().ends_with("password:") || lower.contains("'s password") {
            return Self::Password;
        }
        Self::Other
    }

    /// The text `ssh` takes for a "yes".
    pub(crate) const YES: &'static str = "yes";
    /// And for a "no".
    pub(crate) const NO: &'static str = "no";
}

/// The key file in `Enter passphrase for key '<file>':`.
fn passphrase_file(prompt: &str) -> Option<String> {
    let rest = prompt.split("passphrase for").nth(1)?;
    let rest = rest.trim().trim_start_matches("key").trim();
    let rest = rest.trim_end_matches(':').trim();
    let file = rest.trim_matches('\'').trim_matches('"');
    (!file.is_empty()).then(|| file.to_owned())
}

/// The prefix of every keyring key of an Environment's ssh secrets.
pub(crate) fn keys_of(env: EnvironmentId) -> Key {
    Key::new(format!("ssh:{env}:"))
}

/// The keyring key of an Environment's password (§8.2).
pub(crate) fn password_key(env: EnvironmentId) -> Key {
    Key::new(format!("ssh:{env}:password"))
}

/// The keyring key of the passphrase of the key at `file`: the digest of
/// its path, so a path never sits in a key name.
pub(crate) fn passphrase_key(env: EnvironmentId, file: &str) -> Key {
    use sha2::{Digest as _, Sha256};
    let digest = Sha256::digest(file.as_bytes());
    Key::new(format!("ssh:{env}:passphrase:{}", hex(&digest)))
}

/// The key a `kind` is remembered under for `env`, when it can be.
pub(crate) fn key_for(kind: &PromptKind, env: EnvironmentId) -> Option<Key> {
    match kind {
        PromptKind::Password => Some(password_key(env)),
        PromptKind::Passphrase { file } => Some(passphrase_key(env, file)),
        PromptKind::HostKey | PromptKind::Other => None,
    }
}

/// Whom a dial's questions are about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Context {
    /// What to call it in a dialog: the host, or the Machine's name.
    pub(crate) label: String,
    /// Its id, when it is known: keys the keyring. An Environment being
    /// added has none until its first connection.
    pub(crate) env: Option<EnvironmentId>,
}

/// One question, waiting for an answer.
pub(crate) struct Incoming {
    /// Whom it is about.
    pub(crate) context: Context,
    /// `ssh`'s words.
    pub(crate) prompt: String,
    /// What it is.
    pub(crate) kind: PromptKind,
    /// The dial's token: tells two dials of one Environment apart.
    pub(crate) token: String,
    /// The asking `ssh`'s pid, when its askpass told: tells a wrong-password
    /// re-ask (same process) from a fresh login (new process).
    pub(crate) ssh: Option<u32>,
    reply: Sender<Option<String>>,
}

impl Incoming {
    /// A question nobody is waiting on, for fixtures.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn detached(context: Context, prompt: &str) -> Self {
        let (reply, _waiting) = channel();
        Self {
            kind: PromptKind::of(prompt, None),
            prompt: prompt.to_owned(),
            context,
            token: String::new(),
            ssh: None,
            reply,
        }
    }

    /// Tells `ssh` `answer`, or that the user declined.
    pub(crate) fn answer(self, answer: Option<String>) {
        // The program may have been killed meanwhile: nothing to tell.
        let _gone = self.reply.send(answer);
    }
}

type Tokens = Arc<Mutex<HashMap<String, Context>>>;

/// The Environments whose user refused a question and hasn't asked to try
/// again: `ssh` is told no for them without a dialog (see [`Broker::forgive`]).
type Declined = Arc<Mutex<HashSet<EnvironmentId>>>;

/// The listener and the tokens it accepts.
pub(crate) struct Broker {
    socket: PathBuf,
    tokens: Tokens,
    declined: Declined,
    requests: Mutex<Option<UnboundedReceiver<Incoming>>>,
}

static BROKER: OnceLock<Option<Broker>> = OnceLock::new();

impl Broker {
    /// The app's broker, started the first time: its socket is under
    /// `folder`, which is the user's own (0700). `None` when the socket
    /// can't be made; the dials then fail instead of asking.
    pub(crate) fn global(folder: &Path) -> Option<&'static Self> {
        BROKER
            .get_or_init(|| match Self::start(folder) {
                Ok(broker) => Some(broker),
                Err(error) => {
                    tracing::warn!(%error, "askpass has no socket: ssh can't ask for passwords");
                    None
                }
            })
            .as_ref()
    }

    /// The broker, if it was started.
    pub(crate) fn running() -> Option<&'static Self> {
        BROKER.get().and_then(Option::as_ref)
    }

    fn start(folder: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(folder)?;
        let socket = folder.join(format!("askpass-{}.sock", std::process::id()));
        // A socket left by a process that died with this id.
        let _stale = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket)?;
        std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))?;
        let tokens: Tokens = Arc::default();
        let declined: Declined = Arc::default();
        let (sender, receiver) = unbounded_channel();
        let (accepting, refusing) = (Arc::clone(&tokens), Arc::clone(&declined));
        std::thread::Builder::new()
            .name("askpass".to_owned())
            .spawn(move || accept(&listener, &accepting, &refusing, &sender))?;
        Ok(Self {
            socket,
            tokens,
            declined,
            requests: Mutex::new(Some(receiver)),
        })
    }

    /// A dial's askpass: this program with the variable naming the socket
    /// and a fresh token that answers for `context`.
    pub(crate) fn issue(&self, context: Context) -> Option<Askpass> {
        let token = token()?;
        self.tokens.lock().ok()?.insert(token.clone(), context);
        Some(Askpass {
            program: std::env::current_exe().ok()?,
            variable: (
                variable(Product::built().channel).to_owned(),
                format!("{}\t{token}", self.socket.display()),
            ),
        })
    }

    /// Forgets `token`'s dial: its questions are refused from now on.
    pub(crate) fn revoke(&self, askpass: &Askpass) {
        let (_, value) = &askpass.variable;
        if let (Some((_, token)), Ok(mut tokens)) = (value.split_once('\t'), self.tokens.lock()) {
            tokens.remove(token);
        }
    }

    /// Whether `token`'s dial still asks: a revoked one (an Add stopped or
    /// finished) keeps nothing the user answers late.
    pub(crate) fn is_live(&self, token: &str) -> bool {
        self.tokens
            .lock()
            .is_ok_and(|tokens| tokens.keys().any(|live| same(live, token)))
    }

    /// Lets `env`'s questions reach the user again. A refused question
    /// (Cancel, a closed dialog, "no" to a host key) silences its Environment,
    /// or the app's redial would ask again every 2 to 30 s for good; the
    /// user's own Reconnect, edit or add ends the silence.
    pub(crate) fn forgive(&self, env: EnvironmentId) {
        if let Ok(mut declined) = self.declined.lock() {
            declined.remove(&env);
        }
    }

    /// The questions, once: the window's handler takes them.
    pub(crate) fn take_requests(&self) -> Option<UnboundedReceiver<Incoming>> {
        self.requests.lock().ok()?.take()
    }
}

impl Drop for Broker {
    fn drop(&mut self) {
        let _gone = std::fs::remove_file(&self.socket);
    }
}

/// A token nobody can guess: 128 bits of the system's randomness.
fn token() -> Option<String> {
    let mut bytes = [0_u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .ok()?;
    Some(hex(&bytes))
}

/// `bytes` as lowercase hexadecimal.
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _written = write!(out, "{byte:02x}");
        out
    })
}

/// Compares in time that doesn't depend on where the strings differ.
pub(crate) fn same(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    let mut diff = left.len() ^ right.len();
    for (at, byte) in left.iter().enumerate() {
        diff |= usize::from(*byte ^ right.get(at).copied().unwrap_or(0));
    }
    diff == 0
}

fn accept(
    listener: &UnixListener,
    tokens: &Tokens,
    declined: &Declined,
    sender: &UnboundedSender<Incoming>,
) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let (tokens, declined, sender) = (Arc::clone(tokens), Arc::clone(declined), sender.clone());
        let spawned = std::thread::Builder::new()
            .name("askpass-ask".to_owned())
            .spawn(move || {
                if let Err(error) = serve(&stream, &tokens, &declined, &sender) {
                    tracing::debug!(%error, "an askpass question ended without an answer");
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "couldn't serve an askpass question");
        }
    }
}

/// One question: read it, check its token, hand it to the app, and write
/// back what the app says.
fn serve(
    stream: &UnixStream,
    tokens: &Tokens,
    declined: &Declined,
    sender: &UnboundedSender<Incoming>,
) -> io::Result<()> {
    stream.set_read_timeout(Some(READ_WAIT))?;
    let mut line = String::new();
    BufReader::new(stream.take(LINE_MAX)).read_line(&mut line)?;
    let request: Request = serde_json::from_str(&line).map_err(io::Error::other)?;
    let context = tokens.lock().ok().and_then(|tokens| {
        tokens
            .iter()
            .find(|(token, _)| same(token, &request.token))
            .map(|(token, context)| (token.clone(), context.clone()))
    });
    let answer = match context {
        None => None,
        Some((token, context)) => {
            let env = context.env;
            let kind = PromptKind::of(&request.prompt, request.kind.as_deref());
            let silenced = env.is_some_and(|env| {
                declined
                    .lock()
                    .is_ok_and(|declined| declined.contains(&env))
            });
            if silenced {
                None
            } else {
                let (reply, waiting) = channel();
                let refusal = matches!(kind, PromptKind::HostKey).then_some(PromptKind::NO);
                let incoming = Incoming {
                    kind,
                    prompt: request.prompt,
                    context,
                    token,
                    ssh: request.ssh,
                    reply,
                };
                if sender.send(incoming).is_err() {
                    None
                } else {
                    // The user may take a while; `ssh` has its own limit.
                    let said = waiting.recv();
                    let refused = match &said {
                        Ok(None) => true,
                        Ok(Some(answer)) => refusal == Some(answer.as_str()),
                        // The app went away: nobody refused anything.
                        Err(_) => false,
                    };
                    if let (true, Some(env), Ok(mut declined)) = (refused, env, declined.lock()) {
                        declined.insert(env);
                    }
                    said.ok().flatten()
                }
            }
        }
    };
    let mut out = serde_json::to_string(&Reply { answer }).map_err(io::Error::other)?;
    out.push('\n');
    let mut stream = stream;
    stream.write_all(out.as_bytes())
}

/// Answers the user asked to keep while an Environment was being added,
/// before it had an id to key them by.
static PARKED: Mutex<Vec<(PromptKind, String)>> = Mutex::new(Vec::new());

/// Holds `value` until [`take_parked`].
pub(crate) fn park(kind: PromptKind, value: String) {
    if let Ok(mut parked) = PARKED.lock() {
        parked.push((kind, value));
    }
}

/// Drops what [`park`] held: an Add that ended without saving keeps nothing.
pub(crate) fn discard_parked() {
    drop(take_parked());
}

/// What [`park`] held, emptied.
pub(crate) fn take_parked() -> Vec<(PromptKind, String)> {
    PARKED
        .lock()
        .map(|mut parked| std::mem::take(&mut *parked))
        .unwrap_or_default()
}

/// The keyring's service name for this channel, as the daemon's.
const fn service(channel: Channel) -> &'static str {
    match channel {
        Channel::Release => "ensemblr",
        Channel::Dev => "ensemblr-next",
    }
}

/// The app's keyring, where it has one.
pub(crate) async fn keyring() -> Option<Store> {
    Store::open(service(Product::built().channel)).await.ok()
}

/// What the keyring holds for `key`.
pub(crate) async fn recalled(store: &Store, key: &Key) -> Option<String> {
    let secret = store.get(key).await.ok().flatten()?;
    secret.as_str().map(str::to_owned)
}

/// Keeps `value` under `key`.
pub(crate) async fn remember(store: &Store, key: &Key, label: &str, value: &str) {
    let secret = Secret::from(value.to_owned());
    if let Err(error) = store.set(key, label, &secret).await {
        tracing::warn!(%error, "couldn't keep an ssh secret in the keychain");
    }
}

/// Deletes `key` from the keyring: the answer in it was refused.
pub(crate) async fn forget(store: &Store, key: &Key) {
    if let Err(error) = store.delete(key).await {
        tracing::warn!(%error, "couldn't forget a refused ssh secret");
    }
}

/// How soon `ssh` asking again for an answer just sent from the keyring
/// means it refused it: it asks at once after a wrong one, and the app's
/// redials come within 30 s.
const REFUSED_WITHIN: Duration = Duration::from_secs(60);

/// When each remembered answer was last sent, per dial and per `ssh`
/// process: two routes to one Machine share its keys but log in apart, and a
/// fresh login (a redial, a dropped transport) is a new `ssh` that asks
/// again within `REFUSED_WITHIN` without having refused anything. `ssh`
/// re-prompts a wrong password in-process, so only the same pid is a refusal.
/// An older askpass sends no pid (`None`), which matches itself: per dial.
#[derive(Default)]
pub(crate) struct Recalls(HashMap<(String, Option<u32>, Key), Instant>);

/// How many fresh `ssh` logins of one dial get a remembered answer within
/// `REFUSED_WITHIN`: an `ssh` that exits after one wrong password (sshd's
/// tries spent on keys, `NumberOfPasswordPrompts 1`) never asks twice, so
/// only this bound stops a stale answer going out on every redial.
const FRESH_SENDS: usize = 2;

impl Recalls {
    /// Whether `key`'s remembered answer may be sent to `token`'s dial, asked
    /// by `ssh`, at `now`. `false` when that same `ssh` was sent it within
    /// `REFUSED_WITHIN` (it was refused), or `FRESH_SENDS` other ones of the
    /// dial were: the next one sent is the user's.
    pub(crate) fn may_send(
        &mut self,
        token: &str,
        ssh: Option<u32>,
        key: &Key,
        now: Instant,
    ) -> bool {
        // An older send tells nothing: keep only the last minute's.
        self.0
            .retain(|_, sent| now.saturating_duration_since(*sent) < REFUSED_WITHIN);
        let at = (token.to_owned(), ssh, key.clone());
        if self.0.remove(&at).is_some() {
            return false;
        }
        let fresh = (self.0.keys())
            .filter(|(sent_to, _, sent)| sent_to == token && sent == key)
            .count();
        if fresh >= FRESH_SENDS {
            return false;
        }
        self.0.insert(at, now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    #[test]
    fn ssh_s_questions_are_told_apart() {
        assert_eq!(
            PromptKind::of("me@build's password: ", None),
            PromptKind::Password
        );
        assert_eq!(
            PromptKind::of(
                "Enter passphrase for key '/home/me/.ssh/id_ed25519': ",
                None
            ),
            PromptKind::Passphrase {
                file: "/home/me/.ssh/id_ed25519".to_owned()
            }
        );
        assert_eq!(
            PromptKind::of(
                "The authenticity of host 'x' can't be established.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ",
                None
            ),
            PromptKind::HostKey
        );
        assert_eq!(
            PromptKind::of("Verification code: ", None),
            PromptKind::Other
        );
    }

    #[test]
    fn keys_follow_the_environment_and_never_hold_a_path() {
        assert_eq!(
            password_key(env(5)).as_str(),
            format!("ssh:{}:password", env(5))
        );
        let one = passphrase_key(env(5), "/home/me/.ssh/id_a");
        let other = passphrase_key(env(5), "/home/me/.ssh/id_b");
        assert_ne!(one, other);
        assert!(!one.as_str().contains("id_a"));
        assert!(key_for(&PromptKind::HostKey, env(5)).is_none());
        assert!(
            password_key(env(5))
                .as_str()
                .starts_with(keys_of(env(5)).as_str())
        );
        assert!(one.as_str().starts_with(keys_of(env(5)).as_str()));
    }

    #[test]
    fn a_remembered_answer_sent_twice_in_a_row_was_refused() {
        let key = password_key(env(5));
        let start = Instant::now();
        let mut recalls = Recalls::default();
        assert!(recalls.may_send("a", Some(7), &key, start));
        assert!(!recalls.may_send("a", Some(7), &key, start + Duration::from_secs(5)));
        // After the refusal, the next one is the user's.
        assert!(recalls.may_send("a", Some(7), &key, start + Duration::from_secs(6)));
        // One long after is fine.
        assert!(recalls.may_send("a", Some(7), &key, start + Duration::from_secs(600)));
    }

    #[test]
    fn a_fresh_ssh_login_on_the_same_dial_gets_the_remembered_answer_again() {
        let key = password_key(env(5));
        let start = Instant::now();
        let mut recalls = Recalls::default();
        assert!(recalls.may_send("a", Some(1), &key, start));
        assert!(recalls.may_send("a", Some(2), &key, start + Duration::from_secs(5)));
        assert!(!recalls.may_send("a", Some(2), &key, start + Duration::from_secs(6)));
        // An older askpass sends no pid: per dial, as before.
        assert!(recalls.may_send("a", None, &key, start));
        assert!(!recalls.may_send("a", None, &key, start + Duration::from_secs(1)));
    }

    #[test]
    fn a_stale_answer_goes_to_two_fresh_logins_a_minute_then_the_user_is_asked() {
        let key = password_key(env(5));
        let start = Instant::now();
        let mut recalls = Recalls::default();
        // Each `ssh` exits after one wrong answer; the app redials.
        assert!(recalls.may_send("a", Some(1), &key, start));
        assert!(recalls.may_send("a", Some(2), &key, start + Duration::from_secs(2)));
        assert!(!recalls.may_send("a", Some(3), &key, start + Duration::from_secs(6)));
        // Another dial's logins count apart.
        assert!(recalls.may_send("b", Some(4), &key, start + Duration::from_secs(6)));
        // A minute on, the old sends are gone and a fresh login gets it.
        assert!(recalls.may_send("a", Some(5), &key, start + Duration::from_secs(70)));
        assert_eq!(recalls.0.len(), 1, "sends older than a minute are dropped");
    }

    #[test]
    fn two_routes_to_one_machine_each_get_the_remembered_answer() {
        let key = password_key(env(5));
        let start = Instant::now();
        let mut recalls = Recalls::default();
        assert!(recalls.may_send("lan", Some(7), &key, start));
        assert!(recalls.may_send("tailscale", Some(7), &key, start + Duration::from_secs(1)));
    }

    #[test]
    fn a_revoked_dial_is_no_longer_live() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let broker = Broker::start(dir.path()).expect("starts");
        let askpass = broker
            .issue(Context {
                label: "build".to_owned(),
                env: None,
            })
            .expect("a token");
        let token = askpass
            .variable
            .1
            .split_once('\t')
            .expect("a token")
            .1
            .to_owned();
        assert!(broker.is_live(&token));
        broker.revoke(&askpass);
        assert!(!broker.is_live(&token));
    }

    #[test]
    fn tokens_compare_whole() {
        assert!(same("abc", "abc"));
        assert!(!same("abc", "abd"));
        assert!(!same("abc", "abcd"));
        assert!(!same("", "a"));
    }

    #[test]
    fn a_question_with_a_good_token_reaches_the_app_and_its_answer_reaches_ssh() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let broker = Broker::start(dir.path()).expect("starts");
        let mut requests = broker.take_requests().expect("the receiver");
        let askpass = broker
            .issue(Context {
                label: "build".to_owned(),
                env: Some(env(9)),
            })
            .expect("a token");
        let target = askpass.variable.1.clone();
        let asking = std::thread::spawn(move || {
            crate::askpass::ask(&target, "me@build's password: ", None).expect("answers")
        });
        let incoming = loop {
            if let Ok(incoming) = requests.try_recv() {
                break incoming;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(incoming.kind, PromptKind::Password);
        assert_eq!(incoming.context.env, Some(env(9)));
        incoming.answer(Some("hunter2".to_owned()));
        assert_eq!(asking.join().expect("joins"), Some("hunter2".to_owned()));
    }

    fn ask_in_thread(
        target: &str,
        prompt: &'static str,
    ) -> std::thread::JoinHandle<Option<String>> {
        let target = target.to_owned();
        std::thread::spawn(move || crate::askpass::ask(&target, prompt, None).expect("answers"))
    }

    fn next(requests: &mut UnboundedReceiver<Incoming>) -> Incoming {
        let started = Instant::now();
        loop {
            if let Ok(incoming) = requests.try_recv() {
                return incoming;
            }
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "no question came"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_refused_question_silences_its_environment_until_it_is_forgiven() {
        const PROMPT: &str = "me@whopper's password: ";
        let dir = tempfile::tempdir().expect("a temporary directory");
        let broker = Broker::start(dir.path()).expect("starts");
        let mut requests = broker.take_requests().expect("the receiver");
        let context = |n| Context {
            label: "Whopper".to_owned(),
            env: Some(env(n)),
        };
        let target = broker.issue(context(9)).expect("a token").variable.1;
        let other = broker.issue(context(8)).expect("a token").variable.1;

        // The user cancels the first question.
        let first = ask_in_thread(&target, PROMPT);
        next(&mut requests).answer(None);
        assert_eq!(first.join().expect("joins"), None);

        // The redial's next question is refused at once, with no dialog.
        let again = ask_in_thread(&target, PROMPT).join().expect("joins");
        assert_eq!(again, None);
        assert!(requests.try_recv().is_err(), "the app was asked again");

        // Another Environment is asked as before.
        let neighbour = ask_in_thread(&other, PROMPT);
        next(&mut requests).answer(Some("pw".to_owned()));
        assert_eq!(neighbour.join().expect("joins"), Some("pw".to_owned()));

        // Reconnect by hand: asked again.
        broker.forgive(env(9));
        let third = ask_in_thread(&target, PROMPT);
        next(&mut requests).answer(Some("pw".to_owned()));
        assert_eq!(third.join().expect("joins"), Some("pw".to_owned()));
    }

    #[test]
    fn declining_a_host_key_also_silences_its_environment() {
        const PROMPT: &str = "Are you sure you want to continue connecting (yes/no)? ";
        let dir = tempfile::tempdir().expect("a temporary directory");
        let broker = Broker::start(dir.path()).expect("starts");
        let mut requests = broker.take_requests().expect("the receiver");
        let target = broker
            .issue(Context {
                label: "Whopper".to_owned(),
                env: Some(env(9)),
            })
            .expect("a token")
            .variable
            .1;
        let first = ask_in_thread(&target, PROMPT);
        next(&mut requests).answer(Some(PromptKind::NO.to_owned()));
        assert_eq!(first.join().expect("joins"), Some("no".to_owned()));
        assert_eq!(ask_in_thread(&target, PROMPT).join().expect("joins"), None);
        assert!(requests.try_recv().is_err());
    }

    #[test]
    fn a_question_with_a_wrong_token_is_refused_and_never_reaches_the_app() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let broker = Broker::start(dir.path()).expect("starts");
        let mut requests = broker.take_requests().expect("the receiver");
        let target = format!("{}\tnot-a-token", broker.socket.display());
        let answer = crate::askpass::ask(&target, "password:", None).expect("answers");
        assert_eq!(answer, None);
        assert!(requests.try_recv().is_err());
    }
}
