//! The bridge from `127.0.0.1:<port>` to the proxy's Unix socket.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::thread;
use std::time::Duration;

/// The pause after a failed `accept`, so a descriptor shortage can't spin.
const ACCEPT_BACKOFF: Duration = Duration::from_millis(100);

/// Bridges every connection `listener` accepts, each on its own threads.
pub(crate) fn accept_loop(listener: &TcpListener, socket: &Path) {
    for incoming in listener.incoming() {
        match incoming {
            Ok(connection) => {
                let socket = socket.to_owned();
                thread::spawn(move || bridge(connection, &socket));
            }
            Err(error) => {
                eprintln!("concierge-sandbox-init: couldn't accept a connection: {error}");
                thread::sleep(ACCEPT_BACKOFF);
            }
        }
    }
}

/// Copies both ways between one TCP connection and the proxy socket.
fn bridge(connection: TcpStream, socket: &Path) {
    let proxy = match UnixStream::connect(socket) {
        Ok(proxy) => proxy,
        Err(error) => {
            eprintln!(
                "concierge-sandbox-init: couldn't reach the proxy at {}: {error}",
                socket.display()
            );
            return;
        }
    };
    let (Ok(connection_in), Ok(proxy_out)) = (connection.try_clone(), proxy.try_clone()) else {
        eprintln!("concierge-sandbox-init: couldn't duplicate a connection");
        return;
    };
    let outbound = thread::spawn(move || {
        pump(connection_in, proxy_out, |proxy| {
            proxy.shutdown(Shutdown::Write)
        });
    });
    pump(proxy, connection, |connection| {
        connection.shutdown(Shutdown::Write)
    });
    if outbound.join().is_err() {
        eprintln!("concierge-sandbox-init: a bridge thread panicked");
    }
}

/// Copies until `from` ends or fails, then half-closes `to`, so the other side
/// sees the end of the stream and can finish its reply.
fn pump<R: Read, W: Write>(mut from: R, mut to: W, finish: impl FnOnce(W) -> io::Result<()>) {
    // A reset or a closed peer ends a bridged connection as often as a clean
    // end does, and neither is worth a line on the Task's stderr.
    let _ = io::copy(&mut from, &mut to).and_then(|_| to.flush());
    let _ = finish(to);
}
