//! The icons the views draw: gpui-kit's default bundle, plus the Lucide
//! file and panel icons it leaves out (ISC licence,
//! `assets/icons/LICENSE-LUCIDE`), the Claude and Codex marks from Lobe
//! Icons (MIT licence, `assets/icons/LICENSE-LOBE-ICONS`), Pi's mark
//! from pi.dev, Linear's and GitLab's marks from Simple Icons (CC0-1.0,
//! `assets/icons/LICENSE-SIMPLE-ICONS`), padded to sit
//! on Lucide's grid, Kaneo's mark (MIT licence, `assets/icons/LICENSE-KANEO`)
//! and Infisical's (MIT licence, `assets/icons/LICENSE-INFISICAL`), and Ensemblr's symbolic mark, the 2026-11 brand's
//! two-line e (ADR 0137), which Ensemblr draws and Concierge draws as its
//! Ensemblr Bridge's icon (ADR 0186). The state marks'
//! pull request ready to merge is Lucide's git-pull-request with a check
//! for its base circle, drawn here from Lucide's own paths.
//!
//! gpui-kit can also embed the whole Lucide catalog, close to two thousand
//! icons; the app needs some seventy more than the default bundle has,
//! forty-one of them the run scripts' (phase 9).

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

/// The icons beyond gpui-kit's default bundle, by the path an `Icon` asks
/// for.
const EXTRA: &[(&str, &[u8])] = &[
    (
        "icons/infisical.svg",
        include_bytes!("../assets/icons/infisical.svg"),
    ),
    (
        "icons/kaneo.svg",
        include_bytes!("../assets/icons/kaneo.svg"),
    ),
    (
        "icons/ensemblr.svg",
        include_bytes!("../assets/icons/ensemblr.svg"),
    ),
    (
        "icons/claude.svg",
        include_bytes!("../assets/icons/claude.svg"),
    ),
    (
        "icons/codex.svg",
        include_bytes!("../assets/icons/codex.svg"),
    ),
    ("icons/pi.svg", include_bytes!("../assets/icons/pi.svg")),
    (
        "icons/linear.svg",
        include_bytes!("../assets/icons/linear.svg"),
    ),
    (
        "icons/gitlab.svg",
        include_bytes!("../assets/icons/gitlab.svg"),
    ),
    // A Project header's Create Workspace from…, and a held message's wait.
    ("icons/link.svg", include_bytes!("../assets/icons/link.svg")),
    (
        "icons/clock.svg",
        include_bytes!("../assets/icons/clock.svg"),
    ),
    // The activity popover's Show in conversation.
    (
        "icons/arrow-up-right.svg",
        include_bytes!("../assets/icons/arrow-up-right.svg"),
    ),
    (
        "icons/unfold-vertical.svg",
        include_bytes!("../assets/icons/unfold-vertical.svg"),
    ),
    (
        "icons/wrap-text.svg",
        include_bytes!("../assets/icons/wrap-text.svg"),
    ),
    (
        "icons/file-archive.svg",
        include_bytes!("../assets/icons/file-archive.svg"),
    ),
    (
        "icons/file-braces.svg",
        include_bytes!("../assets/icons/file-braces.svg"),
    ),
    (
        "icons/file-code.svg",
        include_bytes!("../assets/icons/file-code.svg"),
    ),
    (
        "icons/file-image.svg",
        include_bytes!("../assets/icons/file-image.svg"),
    ),
    (
        "icons/file-music.svg",
        include_bytes!("../assets/icons/file-music.svg"),
    ),
    (
        "icons/file-pen.svg",
        include_bytes!("../assets/icons/file-pen.svg"),
    ),
    (
        "icons/file-scan.svg",
        include_bytes!("../assets/icons/file-scan.svg"),
    ),
    (
        "icons/file-spreadsheet.svg",
        include_bytes!("../assets/icons/file-spreadsheet.svg"),
    ),
    (
        "icons/file-type.svg",
        include_bytes!("../assets/icons/file-type.svg"),
    ),
    (
        "icons/file-video-camera.svg",
        include_bytes!("../assets/icons/file-video-camera.svg"),
    ),
    (
        "icons/house.svg",
        include_bytes!("../assets/icons/house.svg"),
    ),
    (
        "icons/panel-left.svg",
        include_bytes!("../assets/icons/panel-left.svg"),
    ),
    (
        "icons/panel-right.svg",
        include_bytes!("../assets/icons/panel-right.svg"),
    ),
    (
        "icons/paperclip.svg",
        include_bytes!("../assets/icons/paperclip.svg"),
    ),
    (
        "icons/presentation.svg",
        include_bytes!("../assets/icons/presentation.svg"),
    ),
    ("icons/pin.svg", include_bytes!("../assets/icons/pin.svg")),
    (
        "icons/pin-off.svg",
        include_bytes!("../assets/icons/pin-off.svg"),
    ),
    (
        "icons/pencil.svg",
        include_bytes!("../assets/icons/pencil.svg"),
    ),
    (
        "icons/folder-input.svg",
        include_bytes!("../assets/icons/folder-input.svg"),
    ),
    (
        "icons/trash.svg",
        include_bytes!("../assets/icons/trash.svg"),
    ),
    (
        "icons/message-circle-question-mark.svg",
        include_bytes!("../assets/icons/message-circle-question-mark.svg"),
    ),
    (
        "icons/sticky-note.svg",
        include_bytes!("../assets/icons/sticky-note.svg"),
    ),
    (
        "icons/keyboard.svg",
        include_bytes!("../assets/icons/keyboard.svg"),
    ),
    (
        "icons/app-window.svg",
        include_bytes!("../assets/icons/app-window.svg"),
    ),
    ("icons/plug.svg", include_bytes!("../assets/icons/plug.svg")),
    (
        "icons/folder-plus.svg",
        include_bytes!("../assets/icons/folder-plus.svg"),
    ),
    (
        "icons/folder-search.svg",
        include_bytes!("../assets/icons/folder-search.svg"),
    ),
    (
        "icons/image.svg",
        include_bytes!("../assets/icons/image.svg"),
    ),
    // Rich answers (ADR 0132): a picture's placeholder, and a chart's View
    // data and View chart.
    (
        "icons/image-off.svg",
        include_bytes!("../assets/icons/image-off.svg"),
    ),
    (
        "icons/table.svg",
        include_bytes!("../assets/icons/table.svg"),
    ),
    (
        "icons/chart-column.svg",
        include_bytes!("../assets/icons/chart-column.svg"),
    ),
    (
        "icons/shield.svg",
        include_bytes!("../assets/icons/shield.svg"),
    ),
    ("icons/lock.svg", include_bytes!("../assets/icons/lock.svg")),
    (
        "icons/lock-open.svg",
        include_bytes!("../assets/icons/lock-open.svg"),
    ),
    // The run scripts' icons gpui-kit's bundle leaves out (phase 9): with
    // it and the ones above, every one of the 57 `[scripts.run]` names.
    (
        "icons/activity.svg",
        include_bytes!("../assets/icons/activity.svg"),
    ),
    (
        "icons/badge-check.svg",
        include_bytes!("../assets/icons/badge-check.svg"),
    ),
    (
        "icons/blocks.svg",
        include_bytes!("../assets/icons/blocks.svg"),
    ),
    ("icons/box.svg", include_bytes!("../assets/icons/box.svg")),
    ("icons/bug.svg", include_bytes!("../assets/icons/bug.svg")),
    (
        "icons/calculator.svg",
        include_bytes!("../assets/icons/calculator.svg"),
    ),
    (
        "icons/cloud.svg",
        include_bytes!("../assets/icons/cloud.svg"),
    ),
    ("icons/code.svg", include_bytes!("../assets/icons/code.svg")),
    ("icons/cog.svg", include_bytes!("../assets/icons/cog.svg")),
    (
        "icons/component.svg",
        include_bytes!("../assets/icons/component.svg"),
    ),
    (
        "icons/container.svg",
        include_bytes!("../assets/icons/container.svg"),
    ),
    (
        "icons/database.svg",
        include_bytes!("../assets/icons/database.svg"),
    ),
    (
        "icons/download.svg",
        include_bytes!("../assets/icons/download.svg"),
    ),
    (
        "icons/flame.svg",
        include_bytes!("../assets/icons/flame.svg"),
    ),
    (
        "icons/flask-conical.svg",
        include_bytes!("../assets/icons/flask-conical.svg"),
    ),
    (
        "icons/gauge.svg",
        include_bytes!("../assets/icons/gauge.svg"),
    ),
    (
        "icons/git-branch.svg",
        include_bytes!("../assets/icons/git-branch.svg"),
    ),
    (
        "icons/git-fork.svg",
        include_bytes!("../assets/icons/git-fork.svg"),
    ),
    (
        "icons/git-merge.svg",
        include_bytes!("../assets/icons/git-merge.svg"),
    ),
    (
        "icons/git-merge-conflict.svg",
        include_bytes!("../assets/icons/git-merge-conflict.svg"),
    ),
    (
        "icons/git-pull-request.svg",
        include_bytes!("../assets/icons/git-pull-request.svg"),
    ),
    (
        "icons/git-pull-request-closed.svg",
        include_bytes!("../assets/icons/git-pull-request-closed.svg"),
    ),
    (
        "icons/git-pull-request-draft.svg",
        include_bytes!("../assets/icons/git-pull-request-draft.svg"),
    ),
    (
        "icons/git-pull-request-ready.svg",
        include_bytes!("../assets/icons/git-pull-request-ready.svg"),
    ),
    (
        "icons/hammer.svg",
        include_bytes!("../assets/icons/hammer.svg"),
    ),
    ("icons/key.svg", include_bytes!("../assets/icons/key.svg")),
    (
        "icons/layers.svg",
        include_bytes!("../assets/icons/layers.svg"),
    ),
    (
        "icons/list-checks.svg",
        include_bytes!("../assets/icons/list-checks.svg"),
    ),
    (
        "icons/microscope.svg",
        include_bytes!("../assets/icons/microscope.svg"),
    ),
    (
        "icons/monitor.svg",
        include_bytes!("../assets/icons/monitor.svg"),
    ),
    (
        "icons/package.svg",
        include_bytes!("../assets/icons/package.svg"),
    ),
    (
        "icons/paintbrush.svg",
        include_bytes!("../assets/icons/paintbrush.svg"),
    ),
    (
        "icons/repeat.svg",
        include_bytes!("../assets/icons/repeat.svg"),
    ),
    (
        "icons/rocket.svg",
        include_bytes!("../assets/icons/rocket.svg"),
    ),
    ("icons/send.svg", include_bytes!("../assets/icons/send.svg")),
    // A queued message's grip, to drag it to another place.
    (
        "icons/grip-vertical.svg",
        include_bytes!("../assets/icons/grip-vertical.svg"),
    ),
    (
        "icons/server.svg",
        include_bytes!("../assets/icons/server.svg"),
    ),
    (
        "icons/shield-check.svg",
        include_bytes!("../assets/icons/shield-check.svg"),
    ),
    (
        "icons/smartphone.svg",
        include_bytes!("../assets/icons/smartphone.svg"),
    ),
    (
        "icons/sparkles.svg",
        include_bytes!("../assets/icons/sparkles.svg"),
    ),
    (
        "icons/terminal.svg",
        include_bytes!("../assets/icons/terminal.svg"),
    ),
    (
        "icons/test-tube.svg",
        include_bytes!("../assets/icons/test-tube.svg"),
    ),
    (
        "icons/history.svg",
        include_bytes!("../assets/icons/history.svg"),
    ),
    (
        "icons/rotate-ccw.svg",
        include_bytes!("../assets/icons/rotate-ccw.svg"),
    ),
    (
        "icons/timer.svg",
        include_bytes!("../assets/icons/timer.svg"),
    ),
    (
        "icons/trending-up.svg",
        include_bytes!("../assets/icons/trending-up.svg"),
    ),
    (
        "icons/upload.svg",
        include_bytes!("../assets/icons/upload.svg"),
    ),
    (
        "icons/webhook.svg",
        include_bytes!("../assets/icons/webhook.svg"),
    ),
    (
        "icons/circle-user.svg",
        include_bytes!("../assets/icons/circle-user.svg"),
    ),
    (
        "icons/external-link.svg",
        include_bytes!("../assets/icons/external-link.svg"),
    ),
    (
        "icons/folder-lock.svg",
        include_bytes!("../assets/icons/folder-lock.svg"),
    ),
    (
        "icons/folder-sync.svg",
        include_bytes!("../assets/icons/folder-sync.svg"),
    ),
    (
        "icons/sunrise.svg",
        include_bytes!("../assets/icons/sunrise.svg"),
    ),
    (
        "icons/users.svg",
        include_bytes!("../assets/icons/users.svg"),
    ),
    (
        "icons/wrench.svg",
        include_bytes!("../assets/icons/wrench.svg"),
    ),
    ("icons/zap.svg", include_bytes!("../assets/icons/zap.svg")),
    // A Workspace's menu.
    (
        "icons/archive.svg",
        include_bytes!("../assets/icons/archive.svg"),
    ),
    (
        "icons/arrow-right-left.svg",
        include_bytes!("../assets/icons/arrow-right-left.svg"),
    ),
    // A merged pull request's Continue, and a deployment preview no known
    // provider hosts.
    (
        "icons/fast-forward.svg",
        include_bytes!("../assets/icons/fast-forward.svg"),
    ),
    (
        "icons/globe.svg",
        include_bytes!("../assets/icons/globe.svg"),
    ),
    (
        "icons/square-kanban.svg",
        include_bytes!("../assets/icons/square-kanban.svg"),
    ),
    (
        "icons/user-plus.svg",
        include_bytes!("../assets/icons/user-plus.svg"),
    ),
    // A Linear issue on the Board.
    (
        "icons/circle-dot-dashed.svg",
        include_bytes!("../assets/icons/circle-dot-dashed.svg"),
    ),
    // A Linear issue's state in its list.
    (
        "icons/circle.svg",
        include_bytes!("../assets/icons/circle.svg"),
    ),
    (
        "icons/circle-dot.svg",
        include_bytes!("../assets/icons/circle-dot.svg"),
    ),
    (
        "icons/circle-slash.svg",
        include_bytes!("../assets/icons/circle-slash.svg"),
    ),
    // The Control layer's rows: naming, report, queue, models and Linear
    // each with a glyph of their own (Lucide, ISC).
    ("icons/tag.svg", include_bytes!("../assets/icons/tag.svg")),
    (
        "icons/message-square-text.svg",
        include_bytes!("../assets/icons/message-square-text.svg"),
    ),
    (
        "icons/list-ordered.svg",
        include_bytes!("../assets/icons/list-ordered.svg"),
    ),
    ("icons/cpu.svg", include_bytes!("../assets/icons/cpu.svg")),
    // The dock's and chat tabs'.
    (
        "icons/message-square.svg",
        include_bytes!("../assets/icons/message-square.svg"),
    ),
    // A sub-agent's tab and its row in the Agents panel: a Manager's bot,
    // a Leaf's leaf.
    ("icons/bot.svg", include_bytes!("../assets/icons/bot.svg")),
    ("icons/leaf.svg", include_bytes!("../assets/icons/leaf.svg")),
    (
        "icons/circle-dashed.svg",
        include_bytes!("../assets/icons/circle-dashed.svg"),
    ),
    (
        "icons/circle-stop.svg",
        include_bytes!("../assets/icons/circle-stop.svg"),
    ),
    (
        "icons/cloud-off.svg",
        include_bytes!("../assets/icons/cloud-off.svg"),
    ),
    (
        "icons/square-dot.svg",
        include_bytes!("../assets/icons/square-dot.svg"),
    ),
    (
        "icons/square-plus.svg",
        include_bytes!("../assets/icons/square-plus.svg"),
    ),
    (
        "icons/square-minus.svg",
        include_bytes!("../assets/icons/square-minus.svg"),
    ),
    (
        "icons/list-tree.svg",
        include_bytes!("../assets/icons/list-tree.svg"),
    ),
    ("icons/list.svg", include_bytes!("../assets/icons/list.svg")),
    (
        "icons/git-commit-vertical.svg",
        include_bytes!("../assets/icons/git-commit-vertical.svg"),
    ),
    (
        "icons/message-square-plus.svg",
        include_bytes!("../assets/icons/message-square-plus.svg"),
    ),
    (
        "icons/file-diff.svg",
        include_bytes!("../assets/icons/file-diff.svg"),
    ),
];

/// gpui-kit's default assets, with the extra icons in front.
#[derive(Debug)]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match EXTRA.iter().find(|(extra, _)| *extra == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(bytes))),
            None => gpui::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut found = gpui::assets::Assets.list(path)?;
        found.extend(
            EXTRA
                .iter()
                .filter(|(extra, _)| extra.starts_with(path))
                .map(|(extra, _)| SharedString::from(*extra)),
        );
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use gpui::AssetSource as _;
    use gpui::assets::IconName;

    use super::{Assets, EXTRA};

    #[test]
    fn every_extra_icon_loads_and_the_default_bundle_still_does() {
        for (path, _) in EXTRA {
            assert!(Assets.load(path).unwrap().is_some(), "{path}");
        }
        assert!(Assets.load("icons/file-text.svg").unwrap().is_some());
    }

    /// gpui-kit names every Lucide icon but bundles only some, and an icon
    /// it leaves out draws nothing: the public side's views name none of
    /// those.
    #[test]
    fn every_icon_a_view_names_loads() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut missing = Vec::new();
        for dir in ["crates", "apps/ensemblr/crates"] {
            missing_under(&root.join(dir), &mut missing);
        }
        assert!(
            missing.is_empty(),
            "gpui-kit's default bundle leaves these out; add them to `EXTRA`:\n{}",
            missing.join("\n")
        );
    }

    /// The icons the `.rs` files under `dir` name that don't load, as
    /// `file: path`. Only the code before a file's own tests counts.
    fn missing_under(dir: &Path, missing: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                missing_under(&path, missing);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let source = std::fs::read_to_string(&path).unwrap();
                let code = crate::source_scan::code_of(&source);
                for icon in named_icons(code) {
                    if Assets.load(&icon).unwrap().is_none() {
                        missing.push(format!("{}: {icon}", path.display()));
                    }
                }
            }
        }
    }

    /// The icon paths `code` names: by `assets::IconName::Variant`, and as
    /// `"icons/<name>.svg"` literals.
    fn named_icons(code: &str) -> Vec<String> {
        let by_name = code.split("assets::IconName::").skip(1).filter_map(|rest| {
            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric())
                .unwrap_or(rest.len());
            IconName::ALL
                .iter()
                .find(|icon| format!("{icon:?}") == rest[..end])
                .map(|icon| icon.path().to_string())
        });
        let by_path = code.split("\"icons/").skip(1).filter_map(|rest| {
            let name = &rest[..rest.find('"')?];
            let svg = Path::new(name).extension().is_some_and(|ext| ext == "svg");
            (svg && !name.contains('{')).then(|| format!("icons/{name}"))
        });
        by_name.chain(by_path).collect()
    }

    #[test]
    fn an_icon_is_named_by_its_variant_and_by_its_path() {
        let code = "Icon::new(gpui::assets::IconName::Link).path(\"icons/linear.svg\")\
                    .path(\"icons/hicolor/48x48/apps/zed.png\") format!(\"icons/{name}.svg\")";
        assert_eq!(named_icons(code), ["icons/link.svg", "icons/linear.svg"]);
    }
}
