use super::*;

/// `sid quit`: quits the Sid that `sid launch` started, and deletes its temporary data folder; or a
/// Sid in debug mode, whose program builds it anew and starts it again (docs/debug-relay.md), and
/// whose data folder stays.
pub(crate) fn quit(
    data: &Path,
    session: &mut Session,
    patience: Duration,
) -> Result<Value, Failure> {
    let status = session.call("status", json!({}))?;
    if status["automation"] != true && status["debug"] != true {
        return Err(Failure::new(
            FAILED,
            "not_owned",
            "This Sid was not started with sid launch and is not in debug mode: quit it from its own menu.",
        ));
    }
    let pid = status["pid"]
        .as_i64()
        .and_then(|pid| i32::try_from(pid).ok());
    match session.call("quit", json!({})) {
        Ok(_) => {}
        // Sid may close the connection while it answers.
        Err(failure) if failure.code == NOT_REACHABLE => {}
        Err(failure) => return Err(failure),
    }
    if let Some(pid) = pid {
        let deadline = Instant::now() + patience;
        while process_exists(pid) {
            if Instant::now() >= deadline {
                return Err(Failure::new(
                    TIMEOUT,
                    "timeout",
                    format!(
                        "Sid (pid {pid}) did not quit within {} s.",
                        patience.as_secs()
                    ),
                ));
            }
            thread::sleep(STEP);
        }
    }
    // Only a folder that sid launch made, and marked, is ever deleted.
    let removed = data.join(TEMPORARY_MARK).is_file() && fs::remove_dir_all(data).is_ok();
    Ok(json!({ "quit": true, "removed_data_dir": removed }))
}
