use serde_json::{Value, json};

pub(super) fn modifiers(keys: &str) -> u8 {
    keys.split('+')
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "alt" | "option" => 1,
            "control" | "ctrl" => 2,
            "meta" | "cmd" | "command" => 4,
            "shift" => 8,
            _ => 0,
        })
        .fold(0, |mask, flag| mask | flag)
}

pub(crate) fn key(chord: &str) -> Result<Value, String> {
    let (held, key) = chord.rsplit_once('+').unwrap_or(("", chord));
    let modifiers = modifiers(held);
    let (key, code, vk) = match key {
        "Enter" | "Return" => ("Enter", "Enter", 13),
        "Tab" => ("Tab", "Tab", 9),
        "Escape" | "Esc" => ("Escape", "Escape", 27),
        "Backspace" => ("Backspace", "Backspace", 8),
        "Delete" => ("Delete", "Delete", 46),
        "ArrowLeft" | "Left" => ("ArrowLeft", "ArrowLeft", 37),
        "ArrowUp" | "Up" => ("ArrowUp", "ArrowUp", 38),
        "ArrowRight" | "Right" => ("ArrowRight", "ArrowRight", 39),
        "ArrowDown" | "Down" => ("ArrowDown", "ArrowDown", 40),
        "Home" => ("Home", "Home", 36),
        "End" => ("End", "End", 35),
        "PageUp" => ("PageUp", "PageUp", 33),
        "PageDown" => ("PageDown", "PageDown", 34),
        "Space" | "Spacebar" => (" ", "Space", 32),
        key if key.len() == 1 && key.as_bytes()[0].is_ascii_alphanumeric() => {
            let vk = key.as_bytes()[0].to_ascii_uppercase();
            let prefix = if vk.is_ascii_digit() { "Digit" } else { "Key" };
            let code = format!("{prefix}{}", char::from(vk));
            let text = if modifiers & 7 != 0 {
                String::new()
            } else if modifiers & 8 != 0 {
                key.to_ascii_uppercase()
            } else {
                key.to_owned()
            };
            return Ok(key_params(key, &code, vk, modifiers, &text));
        }
        _ => return Err(format!("The page key {key:?} is unsupported.")),
    };
    let text = if modifiers & 7 != 0 {
        ""
    } else if key == "Enter" {
        "\r"
    } else if key == " " {
        " "
    } else {
        ""
    };
    Ok(key_params(key, code, vk, modifiers, text))
}

fn key_params(key: &str, code: &str, vk: u8, modifiers: u8, text: &str) -> Value {
    let mut params = json!({
        "type": if text.is_empty() { "rawKeyDown" } else { "keyDown" },
        "modifiers": modifiers, "key": key, "code": code, "windowsVirtualKeyCode": vk,
        "text": text,
    });
    if modifiers & 6 != 0 && key.eq_ignore_ascii_case("a") {
        params["commands"] = json!(["SelectAll"]);
    }
    params
}
