use std::sync::{Mutex, OnceLock};

use account::{
    AccountConfig, HttpRequest, HttpResponse, KdfParams, Transport,
    crypto::b64_encode,
    protocol::WireRecord,
    record::seal_record,
    transport::{HttpStream, Method},
};
use browser_core::Bookmark;
use serde_json::json;

use super::*;

const URL: &str = "https://library.example/article";
const OTHER: &str = "https://library.example/other";
const READING: Collection = Collection::ReadingList;

#[derive(Default)]
struct Server {
    requests: Mutex<Vec<(Method, String)>>,
    remote: OnceLock<WireRecord>,
}

impl Transport for Server {
    fn execute(&self, request: HttpRequest) -> account::Result<HttpResponse> {
        self.requests
            .lock()
            .unwrap()
            .push((request.method, request.url.clone()));
        let after = request.url.contains("after=1&");
        assert_eq!(request.method, Method::Get);
        assert!(
            request
                .url
                .starts_with("https://sync.example/v1/sync/reading_list?")
        );
        let body = json!({ "records": if after { vec![] } else { vec![self.remote.get().unwrap()] }, "next": 1, "head": 1 });
        Ok(HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: serde_json::to_vec(&body).unwrap(),
        })
    }

    fn stream(&self, _: HttpRequest) -> account::Result<HttpStream> {
        panic!("library sync must use pull and push")
    }
}

fn sample_session(transport: Arc<Server>) -> Account {
    let mut config = AccountConfig::new("https://sync.example", "Sid", "ios");
    config.transport = Some(transport);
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

fn reading_record(ids: &RecordIds, address: &str) -> PlainRecord {
    ReadingListRecord {
        url: address.into(),
        title: "Read me".into(),
        added_at: 1234,
        read: true,
    }
    .to_record(ids.keyed(READING, address), 2345)
    .unwrap()
}

#[test]
fn reading_list_pull_round_trips_encrypted_and_does_not_echo_after_restart() {
    assert!(MobileLibrarySyncChoices::default().collections().is_empty());
    let choices = MobileLibrarySyncChoices {
        reading_list: true,
        ..Default::default()
    };
    assert_eq!(choices.collections(), [READING]);
    let server = Arc::new(Server::default());
    let account = sample_session(server.clone());
    let mut wire = seal_record(
        &AccountKey::from_bytes([7; 32]),
        "test-account",
        READING,
        &reading_record(&account.record_ids(), URL),
    )
    .unwrap();
    wire.device = "other-device".into();
    wire.seq = Some(1);
    server.remote.set(wire).unwrap();
    let (folder, library) = new_library();
    assert!(refresh(&account, &library, &choices.collections()).unwrap());
    assert_eq!(library.reading_list()[0].address, URL);
    let reopened = MobileLibrary::new(library.path.to_string_lossy().into());
    assert!(!refresh(&account, &reopened, &choices.collections()).unwrap());
    assert_eq!(reopened.reading_list()[0].address, URL);
    assert_eq!(server.requests.lock().unwrap().len(), 2);

    let session = account.session_state().unwrap();
    let ids = account.record_ids();
    let file = Checkpoint::new(&reopened, &session, &ids).unwrap();
    assert!(file.path.starts_with(folder.path()));
    let bytes = std::fs::read(&file.path).unwrap();
    assert!(
        !bytes
            .windows(URL.len())
            .any(|fragment| fragment == URL.as_bytes())
    );
    let mut other_session = session.clone();
    other_session.device_id = "different-device".into();
    let mut other = Checkpoint::new(&reopened, &other_session, &ids).unwrap();
    assert_ne!(other.path, file.path);
    other.path = file.path.clone();
    assert!(other.load(&other_session.device_id).is_err());
}

#[test]
fn a_local_delete_becomes_a_tombstone() {
    let (_folder, library) = new_library();
    let account = sample_session(Arc::new(Server::default()));
    let ids = account.record_ids();
    let mut state = State::new("test-device");
    state
        .records
        .apply(READING, vec![reading_record(&ids, URL)])
        .unwrap();
    let base = library.state().profile.clone();
    assert!(
        apply(&library, &base, &mut state, &[READING], &ids)
            .unwrap()
            .0
    );
    assert!(library.remove_from_reading_list(URL.into()));
    let edited = library.state().profile.clone();
    assert!(state.observe(READING, &edited, &ids, 9_000));
    let pending = state.records.changes_since(READING, 0, 3).unwrap().records;
    assert_eq!(pending.len(), 1);
    assert!(pending[0].deleted);
    assert_eq!(pending[0].id, ids.keyed(READING, URL));
}

#[test]
fn an_edit_during_a_pull_wins_over_the_stale_profile_snapshot() {
    let (_folder, library) = new_library();
    let account = sample_session(Arc::new(Server::default()));
    let ids = account.record_ids();
    let base = library.state().profile.clone();
    assert!(library.add_to_reading_list("My new edit".into(), OTHER.into()));
    let mut state = State::new("test-device");
    state
        .records
        .apply(READING, vec![reading_record(&ids, URL)])
        .unwrap();
    assert_eq!(
        apply(&library, &base, &mut state, &[READING], &ids).unwrap(),
        (false, false)
    );
    assert_eq!(library.reading_list()[0].address, OTHER);
    let edited = library.state().profile.clone();
    state.observe(READING, &edited, &ids, 4_000);
    assert!(
        apply(&library, &edited, &mut state, &[READING], &ids)
            .unwrap()
            .0
    );
    assert_eq!(library.reading_list().len(), 2);
}

#[test]
fn nested_bookmarks_keep_shared_ids_when_moved() {
    let account = sample_session(Arc::new(Server::default()));
    let ids = account.record_ids();
    let page = Link::new("Page", URL);
    let folder = |pages| Bookmark::Folder {
        title: "Folder".into(),
        pages,
        folders: vec![],
    };
    let mut profile = Profile {
        bookmarks: vec![folder(vec![page.clone()])],
        ..Profile::default()
    };
    let collection = Collection::Bookmarks;
    let mut state = State::new("test-device");
    state.observe(collection, &profile, &ids, 100);
    let moved_page = ids.keyed(
        collection,
        &format!("page\0{}\0{URL}", ids.keyed(collection, "folder\0\0Folder")),
    );
    profile.bookmarks = vec![Bookmark::Page(page), folder(vec![])];
    state.observe(collection, &profile, &ids, 200);
    let record = state.records.get(collection, &moved_page).unwrap();
    assert!(
        account::schema::BookmarkRecord::from_record(record)
            .unwrap()
            .parent
            .is_none()
    );
    assert_eq!(
        bookmarks::materialize(state.records.live(collection), &[]),
        profile.bookmarks
    );
}

#[test]
fn excluding_a_host_discards_queued_history_without_a_tombstone() {
    let account = sample_session(Arc::new(Server::default()));
    let ids = account.record_ids();
    let mut state = State::new("test-device");
    let mut profile = Profile::default();
    profile.record_visit("Read me", URL);
    state.observe(Collection::History, &profile, &ids, 10);
    assert!(!state.records.is_empty(Collection::History));
    profile
        .preferences
        .history_text
        .set_exclusions("library.example");
    state.observe(Collection::History, &profile, &ids, 20);
    assert!(state.records.is_empty(Collection::History));
    assert!(
        state
            .records
            .changes_since(Collection::History, 0, 1)
            .unwrap()
            .records
            .is_empty()
    );
    assert_eq!(profile.history[0].url, URL);
}
