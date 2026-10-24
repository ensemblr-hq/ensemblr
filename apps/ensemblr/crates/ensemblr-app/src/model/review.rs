//! Builder C: what the review views show, as plain data folded from the
//! daemon's answers (plan §3.1): the Changes rows (flat or by folder,
//! Conflicts first), the All files tree, the code surface's rows (from
//! `ensemblr_core::review::rows`, with tabs expanded, hidden characters,
//! wrap segments and thread rows), the Checks sections, the merge dialog's
//! sections, a Markdown document's frontmatter and links, and a file's
//! language. No GPUI, no I/O. C declares its own submodules here
//! (`model/review/*.rs`).
