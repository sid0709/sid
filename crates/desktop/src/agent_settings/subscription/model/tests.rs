use super::*;
use sid_harness::ports::{Message, Role};
use std::os::unix::fs::PermissionsExt;

/// A program that stands in for `claude`: it reads the message from its input, and answers
/// as Claude Code does in `stream-json`. `body` is the shell that decides what it says.
fn program(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn model_with(subscription: Subscription, program: &Path) -> CliModel {
    CliModel::new(
        subscription,
        "anthropic/claude-sonnet-5.5",
        "none",
        Duration::from_secs(30),
    )
    .with_program(program)
}

fn request() -> ModelRequest {
    ModelRequest {
        messages: vec![
            Message {
                role: Role::System,
                text: "Say ok.".into(),
                ..Message::default()
            },
            Message {
                role: Role::User,
                text: "Go.".into(),
                images: vec!["data:image/png;base64,iVBORw0KGgo=".into()],
                ..Message::default()
            },
        ],
        ..ModelRequest::default()
    }
}

#[test]
fn a_call_runs_the_program_and_reads_the_answer_it_gives() {
    let temp = tempfile::tempdir().unwrap();
    // It checks what it was given: the model, the system file and a picture in the message.
    let stand_in = program(
        temp.path(),
        "claude",
        r#"
model=""; system=""
while [ $# -gt 0 ]; do
  case "$1" in
    --model) model="$2"; shift;;
    --system-prompt-file) system="$(cat "$2")"; shift;;
  esac
  shift
done
input="$(cat)"
case "$input" in *'"type":"image"'*) seen=picture;; *) seen=none;; esac
printf '%s\n' '{"type":"result","is_error":false,"result":"model='"$model"' system='"$system"' '"$seen"'","usage":{"input_tokens":5,"output_tokens":2},"modelUsage":{"claude-sonnet-5-5":{}}}'
"#,
    );
    let model = model_with(Subscription::Claude, &stand_in);
    let answer = model.complete(request()).unwrap();
    assert_eq!(
        answer.content,
        "model=claude-sonnet-5-5 system=Say ok. picture"
    );
    assert_eq!(answer.model, "claude-sonnet-5-5");
    assert_eq!(answer.usage.input_tokens, 5);
    assert_eq!(answer.finish_reason, "stop");
    assert_eq!(answer.attempts, 1);
    assert_eq!(model.name(), "claude-sonnet-5-5");
}

/// A request with a history, whose end the harness marked for the cache.
fn history() -> ModelRequest {
    let message = |role, text: &str, cache| Message {
        role,
        text: text.into(),
        cache,
        ..Message::default()
    };
    ModelRequest {
        messages: vec![
            message(Role::System, "Drive.", true),
            message(Role::User, "Look 1.", false),
            message(Role::Assistant, "Clicked.", true),
            message(Role::User, "Look 2.", false),
        ],
        ..ModelRequest::default()
    }
}

#[test]
fn the_end_of_the_history_is_marked_for_the_cache_with_the_program_kept_to_five_minutes() {
    let temp = tempfile::tempdir().unwrap();
    let stand_in = program(
        temp.path(),
        "claude",
        r#"
input="$(cat)"
case "$input" in *'"cache_control":{"type":"ephemeral"}'*) mark=marked;; *) mark=plain;; esac
printf '%s\n' '{"type":"result","is_error":false,"result":"'"$mark"' '"$FORCE_PROMPT_CACHING_5M"'","usage":{"input_tokens":5,"output_tokens":2}}'
"#,
    );
    let model = model_with(Subscription::Claude, &stand_in);
    assert_eq!(model.complete(history()).unwrap().content, "marked 1");
    // One question alone has no history to keep.
    assert_eq!(model.complete(request()).unwrap().content, "plain 1");
}

#[test]
fn a_provider_that_refuses_the_mark_is_asked_again_without_it_and_not_given_it_again() {
    let temp = tempfile::tempdir().unwrap();
    let counter = temp.path().join("count");
    let stand_in = program(
        temp.path(),
        "claude",
        &format!(
            r#"
input="$(cat)"
case "$input" in
  *cache_control*) echo marked >> "{count}"
    printf '%s\n' '{{"type":"result","is_error":true,"api_error_status":400,"result":"API Error: 400 A maximum of 4 blocks with cache_control may be provided. Found 5."}}';;
  *) echo plain >> "{count}"
    printf '%s\n' '{{"type":"result","is_error":false,"result":"ok","usage":{{"input_tokens":5,"output_tokens":2}}}}';;
esac
"#,
            count = counter.display()
        ),
    );
    let model = model_with(Subscription::Claude, &stand_in);
    assert_eq!(model.complete(history()).unwrap().content, "ok");
    assert_eq!(model.complete(history()).unwrap().content, "ok");
    let calls = fs::read_to_string(&counter).unwrap();
    assert_eq!(
        calls.lines().collect::<Vec<_>>(),
        ["marked", "plain", "plain"]
    );
}

#[test]
fn a_program_that_is_signed_out_says_so_and_is_asked_only_once() {
    let temp = tempfile::tempdir().unwrap();
    let counter = temp.path().join("count");
    let stand_in = program(
        temp.path(),
        "claude",
        &format!(
            r#"
echo x >> "{}"
cat > /dev/null
printf '%s\n' '{{"type":"result","is_error":true,"api_error_status":401,"result":"Invalid API key · Please run /login"}}'
"#,
            counter.display()
        ),
    );
    let model = model_with(Subscription::Claude, &stand_in);
    let error = model.complete(request()).err().unwrap();
    assert_eq!(error.kind, ErrorKind::BadRequest);
    assert!(error.message.contains("claude auth login"));
    assert_eq!(fs::read_to_string(&counter).unwrap().lines().count(), 1);
}

#[test]
fn a_model_asked_once_is_not_asked_again_when_it_is_too_slow() {
    let temp = tempfile::tempdir().unwrap();
    let counter = temp.path().join("count");
    let stand_in = program(
        temp.path(),
        "claude",
        &format!("echo x >> \"{}\"\nexec sleep 30", counter.display()),
    );
    // Two seconds, not less: on a loaded machine (other builds) the stand-in took more than 300 ms
    // to start, and was given up on before it had counted itself.
    let model = CliModel::new(Subscription::Claude, "", "none", Duration::from_secs(2))
        .once_only()
        .with_program(&stand_in);
    let error = model.complete(request()).err().unwrap();
    assert_eq!(error.kind, ErrorKind::Transport);
    assert_eq!(fs::read_to_string(&counter).unwrap().lines().count(), 1);
}

/// Asks the real Claude Code, signed in on this computer, to read a picture and answer in
/// JSON. It spends a few tokens of the person's plan, so it runs only when asked:
/// `cargo test -p desktop live_claude -- --ignored`.
#[test]
#[ignore = "starts the real program and spends a few tokens of the plan"]
fn live_claude_reads_a_picture_and_answers_in_json() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let mut png = Vec::new();
    image::RgbImage::from_pixel(32, 32, image::Rgb([220, 30, 30]))
        .write_to(&mut io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let model = CliModel::new(
        Subscription::Claude,
        "haiku",
        "none",
        Duration::from_secs(120),
    );
    let answer = model
        .complete(ModelRequest {
            messages: vec![
                Message {
                    role: Role::System,
                    text: "You answer with only one JSON object, like {\"color\":\"blue\"}.".into(),
                    ..Message::default()
                },
                Message {
                    role: Role::User,
                    text: "What is the main color of this picture?".into(),
                    images: vec![format!("data:image/png;base64,{}", STANDARD.encode(&png))],
                    ..Message::default()
                },
            ],
            ..ModelRequest::default()
        })
        .unwrap();
    eprintln!("{answer:?}");
    assert!(
        answer.content.to_lowercase().contains("red"),
        "{}",
        answer.content
    );
    assert!(answer.usage.input_tokens > 0);
    assert!(answer.model.starts_with("claude"), "{}", answer.model);
}

/// A call of 2026-12-08 waited 180 s for Claude Code and was told only that it had: what the program had printed was thrown away
/// with it, and with it whether it had started, was retrying or had said nothing at all.
#[test]
fn a_program_that_is_given_up_on_says_what_it_had_written() {
    let temp = tempfile::tempdir().unwrap();
    let stand_in = program(
        temp.path(),
        "claude",
        r#"[ "$1" = "warm" ] && exit 0
printf '%s\n' '{"type":"system","subtype":"init"}'
printf '%s\n' '{"type":"system","subtype":"api_retry","attempt":2,"max_retries":10,"error_status":529,"retry_delay_ms":4000}'
echo "overloaded, waiting" >&2
exec sleep 30"#,
    );
    // The first start of a file that was just written can take the system a long while (it looks at it first), and the program is to
    // have said its words before the limit: it is started once before, to get that over.
    std::process::Command::new(&stand_in)
        .arg("warm")
        .status()
        .unwrap();
    let model = CliModel::new(Subscription::Claude, "", "none", Duration::from_secs(2))
        .once_only()
        .with_program(&stand_in);
    let error = model.complete(request()).err().unwrap();
    assert_eq!(error.kind, ErrorKind::Transport);
    assert!(
        error.message.contains("did not answer within 2 seconds"),
        "{}",
        error.message
    );
    assert!(
        error.message.contains(
            "It had written: system:init, system:api_retry (attempt 2/10, status 529, wait 4000 ms); on its error stream: \"overloaded, waiting\"."
        ),
        "{}",
        error.message
    );
}

#[test]
fn a_program_that_never_answers_is_given_up_on() {
    let temp = tempfile::tempdir().unwrap();
    let stand_in = program(temp.path(), "claude", "exec sleep 30");
    let model = CliModel::new(Subscription::Claude, "", "none", Duration::from_millis(300))
        .with_program(&stand_in);
    let started = Instant::now();
    let error = model.complete(request()).err().unwrap();
    assert_eq!(error.kind, ErrorKind::Transport);
    assert!(error.message.contains("did not answer"));
    assert!(started.elapsed() < Duration::from_secs(60));
}

#[test]
fn a_call_that_stops_writing_is_made_once_more_and_answers() {
    let temp = tempfile::tempdir().unwrap();
    let counter = temp.path().join("count");
    let stand_in = program(
        temp.path(),
        "claude",
        &format!(
            r#"
echo x >> "{0}"
cat > /dev/null
if [ $(( $(wc -l < "{0}") )) -lt 2 ]; then
  printf '%s\n' '{{"type":"system","subtype":"init"}}'
  exec sleep 30
fi
printf '%s\n' '{{"type":"result","is_error":false,"result":"ok","usage":{{"input_tokens":1,"output_tokens":1}}}}'
"#,
            counter.display()
        ),
    );
    let model = CliModel::new(Subscription::Claude, "", "none", Duration::from_secs(60))
        .with_program(&stand_in)
        .with_silence(Duration::from_secs(2));
    let started = Instant::now();
    let answer = model.complete(request()).unwrap();
    assert_eq!(answer.content, "ok");
    assert_eq!(fs::read_to_string(&counter).unwrap().lines().count(), 2);
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
}
