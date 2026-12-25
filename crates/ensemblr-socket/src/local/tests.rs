use super::*;

/// Last logical owners release both claims even when inherited descriptors remain open.
#[test]
fn last_owner_unlocks() {
    for reverse in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let socket = root.path().join("daemon.sock");
        let lock = SocketLock::take(&socket).unwrap();
        let share = lock.clone();
        let LockedPath { _lock: held, .. } = &*lock.0;
        let inherited = held.0.try_clone().unwrap();
        let data = DataLock::take(root.path()).unwrap();
        let DataLock { _lock: held_data } = &data;
        let inherited_data = held_data.0.try_clone().unwrap();
        if reverse {
            drop(share);
            assert!(SocketLock::take(&socket).is_err());
            drop(lock);
        } else {
            drop(lock);
            assert!(SocketLock::take(&socket).is_err());
            drop(share);
        }
        drop(data);
        let _next = SocketLock::take(&socket).unwrap();
        let _data = DataLock::take(root.path()).unwrap();
        drop((inherited, inherited_data));
    }
}

/// A listener removes its own inode, retains claims across closure and cannot bind twice.
#[tokio::test]
async fn listener_owns_only_its_inode() {
    let root = tempfile::tempdir().unwrap();
    let socket = root.path().join("daemon.sock");
    let lock = SocketLock::take(&socket).unwrap();
    let listener = lock.clone().bind().unwrap();
    assert!(lock.clone().bind().is_err());
    assert_eq!(fs::metadata(&socket).unwrap().mode() & 0o777, 0o600);
    fs::remove_file(&socket).unwrap();
    let replacement = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    drop(listener);
    assert!(socket.exists());
    assert!(SocketLock::take(&socket).is_err());
    drop(lock);
    assert!(matches!(
        SocketLock::take(&socket).unwrap().bind(),
        Err(SocketError::InUse(_))
    ));
    drop(replacement);
    let listener = SocketLock::take(&socket).unwrap().bind().unwrap();
    drop(listener);
    assert!(!socket.exists());
}

/// Links cannot redirect claims or truncate unrelated data.
#[test]
fn linked_locks_are_refused() {
    let root = tempfile::tempdir().unwrap();
    let socket = root.path().join("daemon.sock");
    let lock = root.path().join("daemon.sock.lock");
    let unrelated = root.path().join("unrelated");
    fs::write(&unrelated, b"keep").unwrap();
    std::os::unix::fs::symlink(&unrelated, &lock).unwrap();
    assert!(SocketLock::take(&socket).is_err());
    fs::remove_file(&lock).unwrap();
    fs::hard_link(&unrelated, &lock).unwrap();
    assert!(SocketLock::take(&socket).is_err());
    assert_eq!(fs::read(&unrelated).unwrap(), b"keep");
}

/// The private listener exposes the same-user peer and its available kernel PID.
#[tokio::test]
async fn accepts_own_user() {
    let root = tempfile::tempdir().unwrap();
    let socket = root.path().join("daemon.sock");
    let listener = SocketLock::take(&socket).unwrap().bind().unwrap();
    let _peer = UnixStream::connect(&socket).await.unwrap();
    let (stream, pid) = listener.accept().await.unwrap();
    assert_eq!(stream.peer_cred().unwrap().uid(), own_uid());
    assert_eq!(pid, Some(std::process::id().try_into().unwrap()));
}

/// Saturating a live backlog cannot make startup block or unlink that listener.
#[tokio::test]
async fn full_backlog_is_not_stale() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("daemon.sock");
    let live = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let before = fs::symlink_metadata(&path).unwrap();
    let mut peers = Vec::new();
    for _ in 0..1024 {
        let peer = socket(AddressFamily::UNIX, SocketType::STREAM, None).unwrap();
        rustix::fs::fcntl_setfl(&peer, rustix::fs::OFlags::NONBLOCK).unwrap();
        let address = SocketAddrUnix::new(&path).unwrap();
        let connected = connect(&peer, &address);
        peers.push(peer);
        if connected.is_err() {
            break;
        }
    }
    assert!(SocketLock::take(&path).unwrap().bind().is_err());
    let after = fs::symlink_metadata(&path).unwrap();
    assert_eq!((before.dev(), before.ino()), (after.dev(), after.ino()));
    drop((live, peers));
}

/// Private parents are prepared and links or ordinary files are never replaced.
#[tokio::test]
async fn untrusted_and_occupied_paths_are_left_alone() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("run");
    let path = directory.join("daemon.sock");
    drop(SocketLock::take(&path).unwrap());
    assert_eq!(fs::metadata(&directory).unwrap().mode() & 0o777, 0o700);
    fs::set_permissions(&directory, Permissions::from_mode(0o755)).unwrap();
    drop(SocketLock::take(&path).unwrap());
    assert_eq!(fs::metadata(&directory).unwrap().mode() & 0o777, 0o700);
    fs::write(&path, "keep").unwrap();
    assert!(matches!(
        SocketLock::take(&path).unwrap().bind(),
        Err(SocketError::Occupied(_))
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), "keep");
    let link = root.path().join("linked");
    std::os::unix::fs::symlink(&directory, &link).unwrap();
    assert!(matches!(
        SocketLock::take(&link.join("daemon.sock")),
        Err(SocketError::Untrusted(_))
    ));
    let socket_link = directory.join("other.sock");
    std::os::unix::fs::symlink(&path, &socket_link).unwrap();
    assert!(matches!(
        SocketLock::take(&socket_link).unwrap().bind(),
        Err(SocketError::Occupied(_))
    ));
    assert_eq!(fs::read_to_string(&path).unwrap(), "keep");
}
