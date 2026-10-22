//! A Published copy's files: what its page previews of them, and
//! `GET /p/{id}/files/{n}`, which sends them (ADR 0095).

use std::collections::HashMap;
use std::io::ErrorKind;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use concierge_sync::wire::PublishedCopy;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use tokio::fs::File;
use tokio::io::AsyncReadExt as _;

use concierge_published::Preview;

use super::page;
use super::{Access, WebError, access, html, not_found, secure};
use crate::api::{ApiError, AppState};
use crate::store::StoredCopy;

/// How many bytes of a text file its preview reads.
const PREVIEW_BYTES: usize = 4096;
/// How many lines of it the preview shows.
const PREVIEW_LINES: usize = 6;

/// The policy an SVG goes out with, so a script in it never runs.
const SVG_POLICY: &str = "sandbox; default-src 'none'; style-src 'unsafe-inline'";

/// What the browser may do with a file.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    /// A picture, drawn inline as this type.
    Picture(&'static str),
    /// An SVG, drawn inline under [`SVG_POLICY`].
    Svg,
    /// Text, shown as `text/plain`.
    Text,
    /// Anything else, which downloads.
    Other,
}

/// Which kind of file `path` names, by its extension.
fn kind_of(path: &str) -> Kind {
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some((_, extension)) = name.rsplit_once('.') else {
        return Kind::Other;
    };
    match extension.to_ascii_lowercase().as_str() {
        "png" => Kind::Picture("image/png"),
        "jpg" | "jpeg" => Kind::Picture("image/jpeg"),
        "gif" => Kind::Picture("image/gif"),
        "webp" => Kind::Picture("image/webp"),
        "avif" => Kind::Picture("image/avif"),
        "bmp" => Kind::Picture("image/bmp"),
        "ico" => Kind::Picture("image/x-icon"),
        "svg" => Kind::Svg,
        "md" | "markdown" | "txt" | "csv" | "tsv" | "json" | "jsonl" | "yaml" | "yml" | "toml"
        | "xml" | "html" | "htm" | "css" | "js" | "mjs" | "ts" | "tsx" | "jsx" | "rs" | "py"
        | "sh" | "log" | "sql" | "ini" | "cfg" | "conf" | "c" | "h" | "cpp" | "go" | "java"
        | "rb" | "php" | "swift" | "kt" | "lua" | "tex" | "rst" | "diff" | "patch" => Kind::Text,
        _ => Kind::Other,
    }
}

/// What the page can show of each of the copy's files, by the same place.
pub(super) async fn previews(
    state: &AppState,
    stored: &StoredCopy,
    copy: &PublishedCopy,
) -> Vec<Preview> {
    let mut previews = Vec::with_capacity(copy.files.len());
    for (number, file) in copy.files.iter().enumerate() {
        let blob = stored
            .blobs
            .iter()
            .find(|(held, _)| usize::try_from(*held).is_ok_and(|held| held == number));
        let Some((_, hash)) = blob else {
            previews.push(Preview::Missing);
            continue;
        };
        let path = state.0.blobs.path(stored.account, hash);
        previews.push(match kind_of(&file.path) {
            _ if !tokio::fs::try_exists(&path).await.unwrap_or(false) => Preview::Missing,
            Kind::Picture(_) | Kind::Svg => Preview::Picture,
            Kind::Text => text_preview(&path).await.unwrap_or(Preview::Other),
            Kind::Other => Preview::Other,
        });
    }
    previews
}

/// The first lines of the text file at `path`, if it is UTF-8.
async fn text_preview(path: &std::path::Path) -> Option<Preview> {
    let file = File::open(path).await.ok()?;
    let mut bytes = Vec::with_capacity(PREVIEW_BYTES);
    file.take(PREVIEW_BYTES as u64)
        .read_to_end(&mut bytes)
        .await
        .ok()?;
    let cut = bytes.len() == PREVIEW_BYTES;
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => text,
        // A character cut in half by the limit is not a reason to give up.
        Err(error) if cut && error.error_len().is_none() => {
            std::str::from_utf8(bytes.get(..error.valid_up_to())?).ok()?
        }
        Err(_) => return None,
    };
    let lines: Vec<&str> = text.lines().take(PREVIEW_LINES).collect();
    Some(Preview::Text(lines.join("\n")))
}

/// The characters of a file name that go through percent-encoding in a
/// `Content-Disposition`.
const FILE_NAME: &AsciiSet = &NON_ALPHANUMERIC.remove(b'.').remove(b'-').remove(b'_');

/// `GET /p/{id}/files/{n}[?download]`.
pub(super) async fn serve(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, number)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, WebError> {
    let stored = match access(&state, &headers, &id).await? {
        Access::Missing => return Ok(not_found()),
        Access::SignIn => {
            return Ok(html(StatusCode::FORBIDDEN, &page::sign_in_page(&id, None)));
        }
        Access::Open(stored) => stored,
    };
    let Ok(number) = number.parse::<u32>() else {
        return Ok(not_found());
    };
    let copy: PublishedCopy =
        serde_json::from_str(&stored.document).map_err(|error| ApiError::internal(&error))?;
    let place = usize::try_from(number).ok();
    let file = place.and_then(|place| copy.files.get(place));
    let blob = stored.blobs.iter().find(|(held, _)| *held == number);
    let (Some(file), Some((_, hash))) = (file, blob) else {
        return Ok(not_found());
    };
    let opened = match File::open(state.0.blobs.path(stored.account, hash)).await {
        Ok(opened) => opened,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(not_found()),
        Err(error) => return Err(ApiError::internal(&error).into()),
    };
    let length = opened
        .metadata()
        .await
        .map_err(|error| ApiError::internal(&error))?
        .len();
    let mut response = Response::new(crate::blobs::body_of(opened));
    let kind = kind_of(&file.path);
    let attachment = query.contains_key("download") || kind == Kind::Other;
    let headers = response.headers_mut();
    secure(headers);
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    let content_type = match kind {
        Kind::Picture(mime) if !attachment => mime,
        Kind::Svg if !attachment => "image/svg+xml",
        Kind::Text if !attachment => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    };
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    if kind == Kind::Svg && !attachment {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(SVG_POLICY),
        );
    }
    if attachment {
        let name = file.path.rsplit('/').next().unwrap_or(&file.path);
        let disposition = format!(
            "attachment; filename*=UTF-8''{}",
            utf8_percent_encode(name, FILE_NAME)
        );
        if let Ok(value) = HeaderValue::try_from(disposition) {
            headers.insert(header::CONTENT_DISPOSITION, value);
        }
    }
    Ok(response.into_response())
}

#[cfg(test)]
mod tests {
    use super::{Kind, kind_of};

    #[test]
    fn a_file_is_sorted_by_its_extension_in_any_case() {
        assert_eq!(kind_of("a/b.PNG"), Kind::Picture("image/png"));
        assert_eq!(kind_of("logo.svg"), Kind::Svg);
        assert_eq!(kind_of("notes/plan.md"), Kind::Text);
        assert_eq!(kind_of("report.pdf"), Kind::Other);
        assert_eq!(kind_of("Makefile"), Kind::Other);
        assert_eq!(kind_of("dir.png/readme"), Kind::Other);
    }
}
