//! `ensemblr-feed`: writes one release's feed document on stdout, for the
//! release workflow (ADR 0220).

use std::path::PathBuf;
use std::process::ExitCode;

use chrono::{DateTime, Utc};
use clap::Parser;
use ensemblr_update::{App, Arch, FeedDocument, Platform, Source, Target};

/// The options the release workflow passes.
#[derive(Debug, Parser)]
#[command(
    name = "ensemblr-feed",
    about = "Prints a release's feed document on stdout"
)]
struct Args {
    /// The app the release is of: `ensemblr` or `concierge`.
    #[arg(long)]
    app: App,
    /// The release's version, without a `v`.
    #[arg(long)]
    version: String,
    /// The platform: `darwin` or `linux`.
    #[arg(long)]
    platform: Platform,
    /// The architecture: `arm64` or `x64`.
    #[arg(long)]
    arch: Arch,
    /// A file holding the release notes.
    #[arg(long)]
    notes_file: PathBuf,
    /// When the release was made, RFC 3339; now when omitted.
    #[arg(long)]
    pub_date: Option<String>,
}

/// Builds the document `args` ask for.
///
/// # Errors
///
/// A sentence saying what was wrong with the notes file, the date, the
/// platform and architecture, or the version.
fn document(args: &Args) -> Result<FeedDocument, String> {
    let notes = std::fs::read_to_string(&args.notes_file)
        .map_err(|error| format!("can't read {}: {error}", args.notes_file.display()))?;
    let notes = strip_one_newline(&notes);
    let pub_date = args
        .pub_date
        .as_deref()
        .map(|text| {
            DateTime::parse_from_rfc3339(text)
                .map(|date| date.with_timezone(&Utc))
                .map_err(|error| format!("--pub-date is not RFC 3339: {error}"))
        })
        .transpose()?;
    let target = Target::new(args.platform, args.arch).map_err(|error| error.to_string())?;
    FeedDocument::for_release(
        &Source::github(),
        args.app,
        &args.version,
        target,
        notes,
        pub_date,
    )
    .map_err(|error| error.to_string())
}

/// `notes` without one trailing newline, as an editor leaves a file: Ensemblr
/// 0.2's documents carry none.
fn strip_one_newline(notes: &str) -> &str {
    notes
        .strip_suffix("\r\n")
        .or_else(|| notes.strip_suffix('\n'))
        .unwrap_or(notes)
}

/// Prints the document, or says on stderr why it can't and exits with 1.
fn main() -> ExitCode {
    match document(&Args::parse()) {
        Ok(document) => {
            print!("{}", document.to_json());
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("ensemblr-feed: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_trailing_newline_goes_and_no_more() {
        assert_eq!(strip_one_newline("notes\n"), "notes");
        assert_eq!(strip_one_newline("notes\r\n"), "notes");
        assert_eq!(strip_one_newline("notes\n\n"), "notes\n");
        assert_eq!(strip_one_newline("notes"), "notes");
        assert_eq!(strip_one_newline(""), "");
    }
}
