use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use account::{
    AccountConfig, HttpRequest, HttpResponse, KdfParams, Transport,
    crypto::b64_encode,
    protocol::WireRecord,
    record::seal_record,
    transport::{HttpStream, Method},
};
use serde_json::json;

use super::*;

const SECRET: &str = "generated-test-password-41";

/// An account server that keeps what is pushed and lists it back in order, as sid-server does.
#[derive(Default)]
struct Server {
    /// Every record the server holds, in the order it took them: `(collection, record)`, the newest per id.
    records: Mutex<Vec<(String, WireRecord)>>,
    seq: Mutex<u64>,
    pushes: Mutex<Vec<(String, WireRecord)>>,
    refuse: AtomicBool,
}

#[derive(Deserialize)]
struct Push {
    records: Vec<WireRecord>,
}

impl Server {
    fn keep(&self, collection: &str, mut record: WireRecord) -> u64 {
        let mut seq = self.seq.lock().unwrap();
        *seq += 1;
        record.seq = Some(*seq);
        let mut records = self.records.lock().unwrap();
        records.retain(|(kept, old)| !(kept == collection && old.id == record.id));
        records.push((collection.into(), record));
        *seq
    }

    /// A record another device of the account wrote.
    fn write_elsewhere(&self, collection: Collection, record: &PlainRecord) {
        let mut wire = seal_record(
            &AccountKey::from_bytes([7; 32]),
            "test-account",
            collection,
            record,
        )
        .unwrap();
        wire.device = "other-device".into();
        self.keep(collection.name(), wire);
    }

    fn pushed(&self) -> Vec<(String, WireRecord)> {
        self.pushes.lock().unwrap().clone()
    }
}

impl Transport for Server {
    fn execute(&self, request: HttpRequest) -> account::Result<HttpResponse> {
        let (path, query) = request.url.split_once('?').unwrap_or((&request.url, ""));
        let collection = path
            .strip_prefix("https://sync.example/v1/sync/")
            .expect("vault sync must only pull and push")
            .to_owned();
        let body = match request.method {
            Method::Get => {
                let after: u64 = query
                    .split('&')
                    .find_map(|pair| pair.strip_prefix("after="))
                    .unwrap()
                    .parse()
                    .unwrap();
                let records: Vec<_> = self
                    .records
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|(kept, record)| *kept == collection && record.seq.unwrap() > after)
                    .map(|(_, record)| record.clone())
                    .collect();
                let head = *self.seq.lock().unwrap();
                json!({ "records": records, "next": head.max(after), "head": head })
            }
            Method::Post => {
                let push: Push = serde_json::from_slice(request.body.as_deref().unwrap()).unwrap();
                let mut results = Vec::new();
                for record in push.records {
                    self.pushes
                        .lock()
                        .unwrap()
                        .push((collection.clone(), record.clone()));
                    if self.refuse.load(Ordering::Relaxed) {
                        results.push(
                            json!({ "id": record.id, "status": "rejected", "error": "too_large" }),
                        );
                    } else {
                        let id = record.id.clone();
                        let seq = self.keep(&collection, record);
                        results.push(json!({ "id": id, "status": "applied", "seq": seq }));
                    }
                }
                json!({ "results": results, "head": *self.seq.lock().unwrap(), "epoch": 0 })
            }
            method => panic!("vault sync must not send {method:?}"),
        };
        Ok(HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: serde_json::to_vec(&body).unwrap(),
        })
    }

    fn stream(&self, _: HttpRequest) -> account::Result<HttpStream> {
        panic!("vault sync must use pull and push")
    }
}

fn signed_in(server: Arc<Server>) -> Account {
    let mut config = AccountConfig::new("https://sync.example", "Sid", "ios");
    config.transport = Some(server);
    Account::resume(
        config,
        SessionState {
            server: "https://sync.example".into(),
            account_id: "test-account".into(),
            device_id: "test-device".into(),
            device_name: "Sid".into(),
            platform: "ios".into(),
            email: "person@example.org".into(),
            kdf: KdfParams::standard(),
            account_key: b64_encode([7; 32]),
            device_secret: b64_encode([9; 32]),
            access_token: "test-access".into(),
            access_expires_at: u64::MAX,
            refresh_token: "test-refresh".into(),
            refresh_expires_at: u64::MAX,
            keys_bound_to_account: false,
        },
    )
    .unwrap()
}

fn new_library() -> (tempfile::TempDir, MobileLibrary) {
    let folder = tempfile::tempdir().unwrap();
    let library = MobileLibrary::new(folder.path().join("library.json").to_string_lossy().into());
    (folder, library)
}

fn login(id: &str, password: &str) -> MobileVaultLogin {
    MobileVaultLogin {
        id: id.into(),
        origin: "https://accounts.example.org".into(),
        username: "person@example.org".into(),
        password: password.into(),
        totp: None,
    }
}

fn address(id: &str, city: &str) -> MobileVaultAddress {
    MobileVaultAddress {
        id: id.into(),
        name: "Kim Example".into(),
        organization: String::new(),
        street: "1 Test Street\nFlat 2".into(),
        city: city.into(),
        region: String::new(),
        postal: "12345".into(),
        country: "KR".into(),
        tel: String::new(),
        email: String::new(),
    }
}

fn snapshot(
    logins: Vec<MobileVaultLogin>,
    addresses: Vec<MobileVaultAddress>,
) -> MobileVaultSnapshot {
    MobileVaultSnapshot { logins, addresses }
}

const BOTH: [Collection; 2] = [Collection::Passwords, Collection::Autofill];

#[test]
fn the_choices_name_the_kinds_to_sync() {
    assert!(MobileVaultSyncChoices::default().collections().is_empty());
    let both = MobileVaultSyncChoices {
        passwords: true,
        addresses: true,
    };
    assert_eq!(both.collections(), BOTH);
}

#[test]
fn a_password_and_an_address_have_the_ids_the_mac_gives_them() {
    let account = signed_in(Arc::new(Server::default()));
    let ids = account.record_ids();
    let mac = PasswordRecord {
        origin: "https://accounts.example.org".into(),
        username: "person@example.org".into(),
        password: SECRET.into(),
        totp: None,
    };
    let expected = ids.keyed(Collection::Passwords, &serde_json::to_string(&mac).unwrap());
    assert_eq!(
        encode_login(&login("L1", SECRET), &ids).unwrap().id,
        expected
    );
    let encoded = encode_address(&address("A1", "Seoul"), &ids).unwrap();
    let record = AddressRecord::from_record(&encoded).unwrap();
    assert_eq!(
        encoded.id,
        ids.keyed(Collection::Autofill, &record.first_merge_key())
    );
    assert_eq!(record.street, "1 Test Street\nFlat 2");

    // What is not the account's to sync is never sent, and never removed.
    let mut app = login("L2", SECRET);
    app.origin = "android://example".into();
    assert!(encode_login(&app, &ids).is_none());
    assert!(encode_login(&login("L3", ""), &ids).is_none());
    assert!(
        plan(
            Collection::Passwords,
            &snapshot(vec![app], vec![]),
            &[],
            &ids
        )
        .is_empty()
    );
}

#[test]
fn a_first_sync_sends_the_vault_sealed_and_the_next_sends_nothing() {
    let server = Arc::new(Server::default());
    let account = signed_in(server.clone());
    let (_folder, library) = new_library();
    let vault = snapshot(vec![login("L1", SECRET)], vec![address("A1", "Seoul")]);
    assert!(
        refresh(&account, &library, &vault, &BOTH)
            .unwrap()
            .is_empty()
    );
    let pushed = server.pushed();
    assert_eq!(pushed.len(), 2);
    for (_, wire) in &pushed {
        assert!(!wire.payload.contains(SECRET) && !wire.payload.contains("Kim Example"));
    }

    let session = account.session_state().unwrap();
    let file = Checkpoint::new(&library, &session, &account.record_ids()).unwrap();
    let sealed = std::fs::read(&file.path).unwrap();
    assert!(
        !sealed
            .windows(SECRET.len())
            .any(|bytes| bytes == SECRET.as_bytes())
    );

    assert!(
        refresh(&account, &library, &vault, &BOTH)
            .unwrap()
            .is_empty()
    );
    assert_eq!(server.pushed().len(), 2, "an unchanged vault sends nothing");
}

#[test]
fn a_password_from_another_device_is_added_once_and_not_sent_back() {
    let server = Arc::new(Server::default());
    let account = signed_in(server.clone());
    let ids = account.record_ids();
    server.write_elsewhere(
        Collection::Passwords,
        &encode_login(&login("", SECRET), &ids).unwrap(),
    );
    let (_folder, library) = new_library();
    let edits = refresh(
        &account,
        &library,
        &snapshot(vec![], vec![]),
        &[Collection::Passwords],
    )
    .unwrap();
    assert_eq!(
        edits,
        [MobileVaultEdit::AddLogin {
            login: login("", SECRET)
        }]
    );

    // The app kept it under its own id.
    let kept = snapshot(vec![login("L9", SECRET)], vec![]);
    assert!(
        refresh(&account, &library, &kept, &[Collection::Passwords])
            .unwrap()
            .is_empty()
    );
    assert!(server.pushed().is_empty());
}

#[test]
fn deletions_travel_both_ways() {
    let server = Arc::new(Server::default());
    let account = signed_in(server.clone());
    let ids = account.record_ids();
    let (_folder, library) = new_library();
    let both = snapshot(
        vec![login("L1", SECRET), login("L2", "another-test-password")],
        vec![],
    );
    assert!(
        refresh(&account, &library, &both, &[Collection::Passwords])
            .unwrap()
            .is_empty()
    );

    // Removed here: a deletion goes up.
    let one = snapshot(vec![login("L2", "another-test-password")], vec![]);
    assert!(
        refresh(&account, &library, &one, &[Collection::Passwords])
            .unwrap()
            .is_empty()
    );
    let gone = encode_login(&login("", SECRET), &ids).unwrap();
    let (_, last) = server.pushed().pop().unwrap();
    assert_eq!((last.id.as_str(), last.deleted), (gone.id.as_str(), true));

    // Removed elsewhere: the vault is asked to remove its record.
    let other = encode_login(&login("", "another-test-password"), &ids).unwrap();
    server.write_elsewhere(
        Collection::Passwords,
        &PlainRecord::tombstone(&other.id, now_ms() + 60_000, other.schema),
    );
    let edits = refresh(&account, &library, &one, &[Collection::Passwords]).unwrap();
    assert_eq!(edits, [MobileVaultEdit::Remove { id: "L2".into() }]);
}

#[test]
fn an_address_changed_elsewhere_is_written_over_the_one_here() {
    let server = Arc::new(Server::default());
    let account = signed_in(server.clone());
    let ids = account.record_ids();
    let (_folder, library) = new_library();
    let here = snapshot(vec![], vec![address("A1", "Seoul")]);
    assert!(
        refresh(&account, &library, &here, &[Collection::Autofill])
            .unwrap()
            .is_empty()
    );

    let mut moved = encode_address(&address("", "Busan"), &ids).unwrap();
    moved.updated_at = now_ms() + 60_000;
    server.write_elsewhere(Collection::Autofill, &moved);
    let edits = refresh(&account, &library, &here, &[Collection::Autofill]).unwrap();
    assert_eq!(
        edits,
        [MobileVaultEdit::SaveAddress {
            replacing: Some("A1".into()),
            address: address("A1", "Busan"),
        }]
    );
}

#[test]
fn a_record_the_server_refuses_stops_the_pass_before_anything_is_removed() {
    let server = Arc::new(Server::default());
    server.refuse.store(true, Ordering::Relaxed);
    let account = signed_in(server.clone());
    let (_folder, library) = new_library();
    let vault = snapshot(vec![login("L1", SECRET)], vec![]);
    assert!(refresh(&account, &library, &vault, &[Collection::Passwords]).is_err());
}
