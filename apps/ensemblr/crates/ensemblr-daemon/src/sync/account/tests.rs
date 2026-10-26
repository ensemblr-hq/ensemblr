use std::os::unix::fs::PermissionsExt as _;

use ensemblr_core::{AccountId, EmailAddress, MachineId};
use uuid::Uuid;

use super::AccountFile;

fn file() -> AccountFile {
    AccountFile {
        server: "https://sync.example.com".to_owned(),
        email: EmailAddress::parse("ada@example.com").unwrap(),
        account: AccountId::from_uuid(Uuid::from_u128(1)),
        machine: MachineId::from_uuid(Uuid::from_u128(2)),
        token: "secret-token".to_owned(),
        key: "secret-key".to_owned(),
    }
}

#[test]
fn the_account_file_is_the_users_alone_and_reads_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data/account.json");
    assert_eq!(AccountFile::read(&path).unwrap(), None);

    file().write(&path).unwrap();
    file().write(&path).unwrap();

    assert_eq!(AccountFile::read(&path).unwrap(), Some(file()));
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert!(!path.with_extension("json.tmp").exists());
    let shown = format!("{:?}", file());
    assert!(!shown.contains("secret"), "{shown}");
}
