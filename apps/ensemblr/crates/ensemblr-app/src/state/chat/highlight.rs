//! Code highlighted off the UI thread (phase 8, Builder A; ADR 0108; the
//! plan's §3.4): a `Global` LRU of highlights by language, code and theme,
//! filled by a worker on the background executor with `gpui-component`'s
//! tree-sitter highlighter, behind Ensemblr's own
//! `TextViewDefaults::with_code_block_highlighter`, which answers from the
//! cache and queues a miss. Installed after every theme change. Phase 10's
//! diff extends it.
