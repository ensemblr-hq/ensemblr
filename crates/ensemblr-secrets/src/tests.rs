use super::{Key, Secret, Store, StoreError, StoreKind};

#[tokio::test]
async fn memory_keeps_replaces_and_forgets_a_secret() {
    let store = Store::memory();
    let key = Key::new("linear:a:access");
    assert_eq!(store.kind(), StoreKind::Memory);
    assert_eq!(store.get(&key).await, Ok(None));
    store
        .set(&key, "label", &Secret::from("one".to_owned()))
        .await
        .unwrap();
    store
        .set(&key, "label", &Secret::from("two".to_owned()))
        .await
        .unwrap();
    let held = store.get(&key).await.unwrap().unwrap();
    assert_eq!(held.as_str(), Some("two"));
    store.delete(&key).await.unwrap();
    store.delete(&key).await.unwrap();
    assert_eq!(store.get(&key).await, Ok(None));
}

#[tokio::test]
async fn delete_prefix_takes_only_its_family() {
    let store = Store::memory();
    for name in ["linear:a:access", "linear:a:refresh", "linear:b:access"] {
        store
            .set(&Key::new(name), "label", &Secret::from(name.to_owned()))
            .await
            .unwrap();
    }
    assert_eq!(store.delete_prefix(&Key::new("linear:a:")).await, Ok(2));
    assert!(
        store
            .get(&Key::new("linear:b:access"))
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(store.get(&Key::new("linear:a:access")).await, Ok(None));
}

#[tokio::test]
async fn entries_prefix_returns_only_its_family_without_exposing_values_in_debug() {
    let store = Store::memory();
    for name in ["linear:a:access", "linear:a:refresh", "linear:b:access"] {
        store
            .set(
                &Key::new(name),
                "label",
                &Secret::from(format!("value-{name}")),
            )
            .await
            .unwrap();
    }

    let entries = store.entries_prefix(&Key::new("linear:a:")).await.unwrap();
    assert_eq!(entries.len(), 2);
    assert!(
        entries
            .iter()
            .all(|(key, _)| key.as_str().starts_with("linear:a:"))
    );
    assert!(!format!("{entries:?}").contains("value-linear"));
}

#[test]
fn no_error_and_no_secret_shows_a_value() {
    let secret = Secret::from("hunter22".to_owned());
    assert_eq!(format!("{secret:?}"), "Secret(..)");
    let error = StoreError::Io(std::io::ErrorKind::PermissionDenied);
    assert!(!error.to_string().contains("hunter22"));
}

#[tokio::test]
async fn a_failing_memory_store_refuses_every_call() {
    let store = Store::memory_failing(StoreError::NoKeyring);
    let key = Key::new("env:app::API_KEY");
    let value = Secret::from("value".to_owned());
    assert_eq!(store.kind(), StoreKind::Memory);
    assert_eq!(store.get(&key).await, Err(StoreError::NoKeyring));
    assert_eq!(
        store.set(&key, "label", &value).await,
        Err(StoreError::NoKeyring)
    );
    assert_eq!(store.delete(&key).await, Err(StoreError::NoKeyring));
    assert_eq!(store.delete_prefix(&key).await, Err(StoreError::NoKeyring));
}

#[cfg(target_os = "linux")]
mod weak {
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    use super::super::file::{KEY_FILE, KEYRING};
    use super::{Key, Secret, Store, StoreError, StoreKind};

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    async fn store_with_value(dir: &Path) -> Store {
        let store = Store::open_weak(dir).await.unwrap();
        store
            .set(&Key::new("k"), "k", &Secret::from("value".to_owned()))
            .await
            .unwrap();
        store
    }

    #[tokio::test]
    async fn the_weak_file_keeps_its_secrets_across_a_reopen() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("secrets");
        let store = Store::open_weak(&dir).await.unwrap();
        assert_eq!(store.kind(), StoreKind::WeakFile);
        for name in [
            "infisical:a:client-secret",
            "infisical:a:fallback:x",
            "env:app::KEY",
        ] {
            store
                .set(
                    &Key::new(name),
                    name,
                    &Secret::from(format!("{name}-value")),
                )
                .await
                .unwrap();
        }
        drop(store);

        let store = Store::open_weak(&dir).await.unwrap();
        let held = store.get(&Key::new("env:app::KEY")).await.unwrap().unwrap();
        assert_eq!(held.as_str(), Some("env:app::KEY-value"));
        assert_eq!(store.delete_prefix(&Key::new("infisical:a:")).await, Ok(2));
        assert_eq!(
            store.get(&Key::new("infisical:a:fallback:x")).await,
            Ok(None)
        );
        store.delete(&Key::new("env:app::KEY")).await.unwrap();
        assert_eq!(store.get(&Key::new("env:app::KEY")).await, Ok(None));
    }

    #[tokio::test]
    async fn the_weak_files_are_the_users_alone() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("secrets");
        let _store = store_with_value(&dir).await;

        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join(KEY_FILE)), 0o600);
        assert_eq!(mode(&dir.join(KEYRING)), 0o600);
        let raw = std::fs::read(dir.join(KEYRING)).unwrap();
        assert!(!raw.windows(5).any(|window| window == b"value"));
    }

    #[tokio::test]
    async fn reopening_the_weak_store_repairs_file_permissions() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("secrets");
        let store = store_with_value(&dir).await;
        drop(store);
        for path in [&dir, &dir.join(KEY_FILE), &dir.join(KEYRING)] {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o777)).unwrap();
        }

        let store = Store::open_weak(&dir).await.unwrap();
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join(KEY_FILE)), 0o600);
        assert_eq!(mode(&dir.join(KEYRING)), 0o600);
        assert_eq!(
            store.get(&Key::new("k")).await.unwrap().unwrap().as_str(),
            Some("value")
        );
    }

    #[tokio::test]
    async fn the_weak_store_rejects_a_symlinked_directory_without_changing_its_target() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("target");
        std::fs::create_dir(&target).unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).unwrap();
        let dir = temp.path().join("secrets");
        std::os::unix::fs::symlink(&target, &dir).unwrap();

        assert!(Store::open_weak(&dir).await.is_err());
        assert_eq!(mode(&target), 0o755);
        assert!(!target.join(KEY_FILE).exists());
    }

    #[tokio::test]
    async fn the_weak_store_rejects_symlinked_files_without_changing_their_targets() {
        for name in [KEY_FILE, KEYRING] {
            let temp = tempfile::tempdir().unwrap();
            let dir = temp.path().join("secrets");
            std::fs::create_dir(&dir).unwrap();
            let target = temp.path().join("target");
            std::fs::write(&target, [42; 32]).unwrap();
            std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
            std::os::unix::fs::symlink(&target, dir.join(name)).unwrap();

            assert!(Store::open_weak(&dir).await.is_err(), "{name}");
            assert_eq!(mode(&target), 0o644);
            assert_eq!(std::fs::read(&target).unwrap(), [42; 32]);
        }
    }

    #[tokio::test]
    async fn the_weak_store_rejects_nonregular_files() {
        for name in [KEY_FILE, KEYRING] {
            let temp = tempfile::tempdir().unwrap();
            let dir = temp.path().join("secrets");
            std::fs::create_dir(&dir).unwrap();
            std::fs::create_dir(dir.join(name)).unwrap();

            assert_eq!(
                Store::open_weak(&dir).await.unwrap_err(),
                StoreError::Corrupt,
                "{name}"
            );
        }
    }

    #[tokio::test]
    async fn weak_store_replacements_and_deletes_survive_reopening() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("secrets");
        let key = Key::new("env:app::KEY");
        let store = Store::open_weak(&dir).await.unwrap();
        store
            .set(&key, "key", &Secret::from("first".to_owned()))
            .await
            .unwrap();
        store
            .set(&key, "key", &Secret::from("replacement".to_owned()))
            .await
            .unwrap();
        drop(store);

        let store = Store::open_weak(&dir).await.unwrap();
        assert_eq!(
            store.get(&key).await.unwrap().unwrap().as_str(),
            Some("replacement")
        );
        store.delete(&key).await.unwrap();
        drop(store);

        let store = Store::open_weak(&dir).await.unwrap();
        assert_eq!(store.get(&key).await, Ok(None));
        assert_eq!(mode(&dir.join(KEYRING)), 0o600);
    }

    #[tokio::test]
    async fn a_truncated_weak_file_is_corrupt() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("secrets");
        let store = store_with_value(&dir).await;
        drop(store);
        let keyring = dir.join(KEYRING);
        let bytes = std::fs::read(&keyring).unwrap();
        std::fs::write(&keyring, &bytes[..bytes.len() / 2]).unwrap();

        assert_eq!(
            Store::open_weak(&dir).await.unwrap_err(),
            StoreError::Corrupt
        );
    }

    #[tokio::test]
    async fn a_weak_file_without_its_key_is_corrupt_and_kept() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("secrets");
        let store = Store::open_weak(&dir).await.unwrap();
        store
            .set(&Key::new("k"), "k", &Secret::from("value".to_owned()))
            .await
            .unwrap();
        drop(store);
        std::fs::remove_file(dir.join(KEY_FILE)).unwrap();

        assert_eq!(
            Store::open_weak(&dir).await.unwrap_err(),
            StoreError::Corrupt
        );
        assert!(!dir.join(KEY_FILE).exists());
    }

    /// The variable `open_reaches_no_keyring_without_a_session_bus` sets
    /// for the child it starts.
    const CHILD: &str = "ENSEMBLR_SECRETS_TEST_NO_BUS";

    #[test]
    fn open_reaches_no_keyring_without_a_session_bus() {
        // In a child of its own, so this process's bus address stays.
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::weak::open_in_a_child_without_a_bus",
                "--ignored",
                "--nocapture",
            ])
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
            .env(CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{stdout}");
        assert!(stdout.contains("1 passed"), "{stdout}");
    }

    #[tokio::test]
    #[ignore = "run by open_reaches_no_keyring_without_a_session_bus in a child"]
    async fn open_in_a_child_without_a_bus() {
        assert_eq!(std::env::var(CHILD).as_deref(), Ok("1"));
        assert_eq!(
            Store::open("dev.ensemblr.app-test").await.unwrap_err(),
            StoreError::NoKeyring
        );
    }
}

#[cfg(target_os = "macos")]
mod keychain {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use super::{Key, Secret, Store, StoreError, StoreKind};

    #[tokio::test]
    async fn a_keychain_call_stuck_on_a_prompt_gives_up_as_locked() {
        // The login Keychain waits for a person to answer; with nobody at
        // the screen the call must still end, not hold its caller forever.
        let (release, stuck) = std::sync::mpsc::channel::<()>();
        let call = crate::macos::within(Duration::from_millis(50), move || {
            let _ = stuck.recv();
            Ok(())
        });
        let answer = tokio::time::timeout(Duration::from_secs(30), call)
            .await
            .expect("the call gives up while the prompt is still open");
        assert_eq!(answer, Err(StoreError::Locked));
        drop(release);
    }

    #[tokio::test]
    async fn a_keychain_call_that_answers_in_time_keeps_its_answer() {
        let answer = crate::macos::within(Duration::from_secs(60), || Ok(7)).await;
        assert_eq!(answer, Ok(7));
    }

    #[tokio::test]
    async fn macos_has_no_weak_file_fallback() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(
            Store::open_weak(temp.path()).await.unwrap_err(),
            StoreError::NoKeyring
        );
        assert!(!temp.path().join("secrets.keyring").exists());
        assert!(!temp.path().join("secrets.key").exists());
    }

    #[tokio::test]
    #[ignore = "isolated integration smoke: reads and writes the login Keychain"]
    async fn keychain_survives_a_reopen_and_manages_a_family() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let service = Box::leak(
            format!(
                "ensemblr-secrets-integration-{}-{nonce}",
                std::process::id()
            )
            .into_boxed_str(),
        );
        let access = Key::new("linear:test:access");
        let refresh = Key::new("linear:test:refresh");
        let other = Key::new("env:test:VALUE");

        let store = Store::open(service).await.unwrap();
        assert_eq!(store.kind(), StoreKind::Keychain);
        assert_eq!(store.get(&access).await, Ok(None));
        store
            .set(
                &access,
                "Linear access token",
                &Secret::from("access-value".to_owned()),
            )
            .await
            .unwrap();
        store
            .set(
                &access,
                "Renamed Linear access token",
                &Secret::from("replacement-value".to_owned()),
            )
            .await
            .unwrap();
        store
            .set(
                &refresh,
                "Linear refresh token",
                &Secret::from("refresh-value".to_owned()),
            )
            .await
            .unwrap();
        store
            .set(
                &other,
                "Environment value",
                &Secret::from("other-value".to_owned()),
            )
            .await
            .unwrap();
        drop(store);

        let store = Store::open(service).await.unwrap();
        let held = store.get(&access).await.unwrap().unwrap();
        assert_eq!(held.as_str(), Some("replacement-value"));
        let family = store
            .entries_prefix(&Key::new("linear:test:"))
            .await
            .unwrap();
        assert_eq!(family.len(), 2);
        assert_eq!(store.delete_prefix(&Key::new("linear:test:")).await, Ok(2));
        assert_eq!(store.get(&access).await, Ok(None));
        assert!(store.get(&other).await.unwrap().is_some());
        store.delete(&other).await.unwrap();
        store.delete(&other).await.unwrap();
    }
}
