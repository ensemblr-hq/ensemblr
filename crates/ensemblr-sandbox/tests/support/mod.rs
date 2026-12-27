//! What the live tests of a sandboxed Harness share.

use std::env;
use std::path::PathBuf;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Child;
use tokio::time::timeout;

/// The first directory of `PATH` that holds `program`.
pub(crate) fn found(program: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|directory| directory.join(program))
        .find(|path| path.is_file())
}

/// Stops `child` and returns what it wrote to its standard error.
pub(crate) async fn stop(child: &mut Child) -> String {
    child.start_kill().unwrap();
    let mut text = String::new();
    let mut stderr = BufReader::new(child.stderr.take().unwrap());
    let _ = timeout(Duration::from_secs(2), async {
        let mut line = String::new();
        while stderr.read_line(&mut line).await.unwrap_or(0) > 0 {
            text.push_str(&line);
            line.clear();
        }
    })
    .await;
    text
}
