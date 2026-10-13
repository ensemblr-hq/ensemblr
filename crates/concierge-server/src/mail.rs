//! Mailing codes: over SMTP, to the log for trying the server out, or to
//! memory for tests.

use std::env;
use std::fmt;
use std::fs;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use concierge_core::{EmailAddress, SignInCode};
use concierge_sync::wire::CODE_LIFETIME;
use lettre::message::header::ContentType;
use lettre::message::{Mailbox, Message};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport as _, Tokio1Executor};

use crate::config::{MailConfig, MailTransport, SmtpConfig, SmtpSecurity};

/// The variable that holds the SMTP password, over `password_file`.
pub const SMTP_PASSWORD_VARIABLE: &str = "CONCIERGE_SERVER_SMTP_PASSWORD";
/// How long one email may take to hand over.
const SEND_TIMEOUT: Duration = Duration::from_secs(30);

/// One email with a code in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeMail {
    /// Where it goes.
    pub to: EmailAddress,
    /// The code.
    pub code: SignInCode,
    /// The server's address, as the config gives it, if it does.
    pub server: Option<String>,
}

impl CodeMail {
    /// The subject line, which leads with the code so it shows in a
    /// notification.
    #[must_use]
    pub fn subject(&self) -> String {
        format!("{} is your Concierge code", self.code.as_str())
    }

    /// The text of the email.
    #[must_use]
    pub fn text(&self) -> String {
        let server = self.server.as_deref().map_or_else(
            || "a Concierge Sync server".to_owned(),
            |address| format!("the Concierge Sync server at {address}"),
        );
        let minutes = CODE_LIFETIME.as_secs() / 60;
        format!(
            "{code} is your code to sign in to {server}.\n\
             \n\
             Type it into Concierge. It works once, for {minutes} minutes.\n\
             \n\
             If you didn't ask for a code, ignore this email. Nobody can \
             sign in without it.\n",
            code = self.code.as_str(),
        )
    }
}

/// The email couldn't be handed over.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct MailError(String);

impl MailError {
    /// A failure described by `message`.
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

/// What [`Mailer::send`] returns.
pub type SendFuture<'a> = Pin<Box<dyn Future<Output = Result<(), MailError>> + Send + 'a>>;

/// Something that mails codes.
pub trait Mailer: Send + Sync + fmt::Debug {
    /// Mails `mail`, returning once it is handed over.
    fn send(&self, mail: CodeMail) -> SendFuture<'_>;
}

/// The mailer the config asks for.
///
/// # Errors
///
/// [`MailError`] when the SMTP settings can't make a transport, or the
/// password file can't be read.
pub fn mailer_from_config(config: &MailConfig) -> Result<Arc<dyn Mailer>, MailError> {
    match (config.transport, &config.smtp) {
        (MailTransport::Log, _) => {
            tracing::warn!(
                "mail.transport is \"log\": codes go to this log and to no inbox, so anyone who reads it can sign in as anyone"
            );
            Ok(Arc::new(LogMailer))
        }
        (MailTransport::Smtp, Some(smtp)) => Ok(Arc::new(SmtpMailer::new(smtp)?)),
        (MailTransport::Smtp, None) => Err(MailError::new(
            "mail.transport is \"smtp\" but there is no [mail.smtp] section",
        )),
    }
}

/// Mails codes over SMTP.
pub struct SmtpMailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl fmt::Debug for SmtpMailer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpMailer")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl SmtpMailer {
    /// A mailer for `config`, reading the password now.
    ///
    /// # Errors
    ///
    /// [`MailError`] when the sender isn't one, a username has no password,
    /// or the password file can't be read.
    pub fn new(config: &SmtpConfig) -> Result<Self, MailError> {
        let from: Mailbox = config
            .from
            .parse()
            .map_err(|error| MailError::new(format!("mail.smtp.from isn't a sender: {error}")))?;
        let builder = match config.security {
            SmtpSecurity::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&config.host),
            SmtpSecurity::Starttls => {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&config.host)
            }
            SmtpSecurity::None => Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(
                &config.host,
            )),
        }
        .map_err(|error| MailError::new(format!("can't use mail.smtp.host: {error}")))?;
        let mut builder = builder.port(config.port()).timeout(Some(SEND_TIMEOUT));
        if let Some(username) = &config.username {
            let password = smtp_password(config)?;
            builder = builder.credentials(Credentials::new(username.clone(), password));
        }
        Ok(Self {
            transport: builder.build(),
            from,
        })
    }
}

/// The SMTP password: the variable's value, else the file's.
fn smtp_password(config: &SmtpConfig) -> Result<String, MailError> {
    if let Ok(password) = env::var(SMTP_PASSWORD_VARIABLE) {
        return Ok(password);
    }
    let Some(path) = &config.password_file else {
        return Err(MailError::new(format!(
            "mail.smtp.username is set, but neither mail.smtp.password_file nor {SMTP_PASSWORD_VARIABLE} gives a password"
        )));
    };
    fs::read_to_string(path)
        .map(|password| password.trim().to_owned())
        .map_err(|error| {
            MailError::new(format!(
                "couldn't read mail.smtp.password_file {}: {error}",
                path.display()
            ))
        })
}

impl Mailer for SmtpMailer {
    fn send(&self, mail: CodeMail) -> SendFuture<'_> {
        Box::pin(async move {
            let to: Mailbox = mail
                .to
                .as_str()
                .parse()
                .map_err(|error| MailError::new(format!("can't mail {}: {error}", mail.to)))?;
            let message = Message::builder()
                .from(self.from.clone())
                .to(to)
                .subject(mail.subject())
                .header(ContentType::TEXT_PLAIN)
                .body(mail.text())
                .map_err(|error| MailError::new(format!("couldn't write the email: {error}")))?;
            self.transport
                .send(message)
                .await
                .map(drop)
                .map_err(|error| MailError::new(format!("the SMTP server refused it: {error}")))
        })
    }
}

/// Writes codes to the log at warn level instead of mailing them. For
/// trying the server out.
#[derive(Debug, Clone, Copy, Default)]
pub struct LogMailer;

impl Mailer for LogMailer {
    fn send(&self, mail: CodeMail) -> SendFuture<'_> {
        tracing::warn!(to = %mail.to, code = mail.code.as_str(), "a code, written to the log instead of mailed");
        Box::pin(async { Ok(()) })
    }
}

/// Keeps every email in memory instead of mailing it. For tests, this
/// crate's and the daemon's: [`RecordingMailer::last_code`] reads the code
/// a test would otherwise find in an inbox.
#[derive(Debug, Default)]
pub struct RecordingMailer {
    sent: Mutex<Vec<CodeMail>>,
    failing: Mutex<bool>,
}

impl RecordingMailer {
    /// A mailer with nothing sent.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The code most recently mailed to `to`.
    #[must_use]
    pub fn last_code(&self, to: &EmailAddress) -> Option<SignInCode> {
        self.sent()
            .into_iter()
            .rev()
            .find(|mail| mail.to == *to)
            .map(|mail| mail.code)
    }

    /// Every email so far, the first first.
    #[must_use]
    pub fn sent(&self) -> Vec<CodeMail> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Makes every send from now on fail, or succeed again.
    pub fn set_failing(&self, failing: bool) {
        *self.failing.lock().unwrap_or_else(PoisonError::into_inner) = failing;
    }
}

impl Mailer for RecordingMailer {
    fn send(&self, mail: CodeMail) -> SendFuture<'_> {
        let result = if *self.failing.lock().unwrap_or_else(PoisonError::into_inner) {
            Err(MailError::new("the recording mailer was told to fail"))
        } else {
            self.sent
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(mail);
            Ok(())
        };
        Box::pin(async move { result })
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{EmailAddress, SignInCode};

    use super::CodeMail;

    #[test]
    fn the_email_names_the_server_the_code_and_how_long_it_works() {
        let mail = CodeMail {
            to: EmailAddress::parse("ada@example.com").unwrap(),
            code: SignInCode::parse("012345").unwrap(),
            server: Some("https://sync.example.com".to_owned()),
        };
        assert_eq!(mail.subject(), "012345 is your Concierge code");
        let text = mail.text();
        assert!(text.contains("012345"), "{text}");
        assert!(text.contains("https://sync.example.com"), "{text}");
        assert!(text.contains("10 minutes"), "{text}");
        assert!(text.contains("ignore this email"), "{text}");
    }
}
