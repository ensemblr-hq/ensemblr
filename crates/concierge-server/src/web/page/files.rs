use std::{collections::HashSet, fmt::Write};

use concierge_sync::wire::{PublishedEntry, PublishedEntryKind};

use super::{CopyPage, Preview, escape};

pub(super) fn render(page: &CopyPage<'_>, entries: &[PublishedEntry], html: &mut String) {
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    let mut created_files = HashSet::new();
    for entry in entries {
        if let PublishedEntryKind::Output { file, created } = entry.kind {
            let Ok(index) = usize::try_from(file) else {
                continue;
            };
            if seen.insert(index) {
                files.push(index);
            }
            if created {
                created_files.insert(index);
            }
        }
    }
    if files.is_empty() {
        return;
    }
    html.push_str("<section class=outputs><h3>Outputs</h3>");
    for index in files {
        let Some(file) = page.copy.files.get(index) else {
            continue;
        };
        let preview = page.previews.get(index).unwrap_or(&Preview::Missing);
        let path = escape(&file.path);
        let url = format!("/p/{}/files/{index}", escape(page.id));
        let size = size(file.size);
        let kind = file
            .path
            .rsplit('.')
            .next()
            .filter(|ext| *ext != file.path && !ext.is_empty())
            .unwrap_or("file")
            .to_ascii_uppercase();
        let meta = format!(
            "{} · {}{}",
            escape(&kind),
            size,
            if created_files.contains(&index) {
                " · created"
            } else {
                ""
            }
        );
        match preview {
            Preview::Picture => {
                let _ = write!(
                    html,
                    "<article class=file><a href=\"{url}\"><img src=\"{url}\" alt=\"{path}\"></a><strong>{path}</strong><small>{meta}</small><a href=\"{url}?download\">Download</a></article>"
                );
            }
            Preview::Text(lines) => {
                let _ = write!(
                    html,
                    "<article class=file><a href=\"{url}\"><strong>{path}</strong></a><small>{meta}</small><details><summary>First lines</summary><pre>{}</pre></details><a href=\"{url}?download\">Download</a></article>",
                    escape(lines)
                );
            }
            Preview::Other => {
                let _ = write!(
                    html,
                    "<article class=file><a href=\"{url}\"><strong>{path}</strong></a><small>{meta}</small><a href=\"{url}?download\">Download</a></article>"
                );
            }
            Preview::Missing => {
                let _ = write!(
                    html,
                    "<article class=file><strong>{path}</strong><small>{meta} · Not on the server, so it can't be shown or downloaded.</small></article>"
                );
            }
        }
    }
    html.push_str("</section>");
}

fn size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    if bytes < 1024 * 1024 {
        return format!("{} KB", bytes.div_ceil(1024));
    }
    format!("{} MB", bytes.div_ceil(1024 * 1024))
}
