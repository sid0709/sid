//! Temporary debug logs for the MotionMark and JetStream failures.

use std::{
    io::Write,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::Value;

pub fn log(hypothesis_id: &str, location: &str, message: &str, data: Value) {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let line = serde_json::json!({
        "sessionId": "dc65d6",
        "timestamp": timestamp,
        "hypothesisId": hypothesis_id,
        "location": location,
        "message": message,
        "data": data,
        "runId": "pre-fix"
    });
    // #region agent log
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("/Users/robin/Desktop/Utils/sid/.cursor/debug-dc65d6.log")
    {
        let _ = writeln!(file, "{line}");
    }
    // #endregion
}
