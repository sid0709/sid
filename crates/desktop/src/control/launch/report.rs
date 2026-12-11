use super::*;

/// How to reach the Sid that is up, as one object.
pub(super) fn ready_json(
    plan: &Plan,
    pid: u32,
    ready: &Ready,
    folder_goes: bool,
    detached: bool,
) -> Value {
    let mut env = serde_json::Map::new();
    env.insert(
        "SID_DATA_DIR".into(),
        json!(plan.data_dir.display().to_string()),
    );
    if let Some(cdp) = &ready.cdp {
        env.insert("SID_CDP_URL".into(), json!(cdp.url()));
        if let Some(websocket) = &cdp.websocket {
            env.insert("SID_CDP_WS".into(), json!(websocket));
        }
    }
    json!({
        "v": 1,
        "ok": true,
        "pid": pid,
        "sid": ready.status["sid"],
        "data_dir": plan.data_dir.display().to_string(),
        "socket": plan.socket().display().to_string(),
        "log": plan.log().display().to_string(),
        "temporary": folder_goes,
        "detached": detached,
        "cdp": ready.cdp.as_ref().map(|cdp| json!({
            "port": cdp.port,
            "url": cdp.url(),
            "websocket": cdp.websocket,
        })),
        "env": env,
    })
}

pub(super) fn say_ready(plan: &Plan, pid: u32, ready: &Ready, folder_goes: bool, detached: bool) {
    let mut out = io::stdout().lock();
    let version = ready.status["sid"].as_str().unwrap_or("?");
    let _ = writeln!(out, "Sid {version} is running (pid {pid}).");
    let _ = writeln!(out, "  data folder  {}", plan.data_dir.display());
    if let Some(cdp) = &ready.cdp {
        let _ = writeln!(out, "  DevTools     {}", cdp.url());
        if let Some(websocket) = &cdp.websocket {
            let _ = writeln!(out, "  websocket    {websocket}");
        }
    }
    let _ = writeln!(
        out,
        "In another terminal:  export SID_DATA_DIR={}\n                      sid open example.com",
        plan.data_dir.display()
    );
    let _ = writeln!(
        out,
        "{}",
        match (detached, folder_goes) {
            (true, true) => "Quit it with sid quit; that deletes the temporary data folder.",
            (true, false) => "Quit it with sid quit.",
            (false, true) => "Ctrl-C quits Sid and deletes the temporary data folder.",
            (false, false) => "Ctrl-C quits Sid; the data folder stays.",
        }
    );
}
