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
    let mut commands: Vec<&str> = Vec::new();
    if modifiers & 6 != 0 && key.eq_ignore_ascii_case("a") {
        commands.push("SelectAll");
    }
    if cfg!(target_os = "macos") {
        commands.extend(mac_commands(modifiers, key));
    }
    if !commands.is_empty() {
        params["commands"] = json!(commands);
    }
    params
}

/// The editing a Mac makes of a chord from a real keyboard, through AppKit's key bindings and the Edit menu. The agent's keys reach
/// the page past both, and on a Mac a page did nothing for ⌘⇧↓ or ⌘Z alone (2026-12-10). The clipboard's chords are left out:
/// the agent's keys never read or write the person's clipboard.
fn mac_commands(modifiers: u8, key: &str) -> &'static [&'static str] {
    const ALT: u8 = 1;
    const META: u8 = 4;
    const SHIFT: u8 = 8;
    const ALT_SHIFT: u8 = ALT | SHIFT;
    const META_SHIFT: u8 = META | SHIFT;
    match (modifiers, key.to_ascii_lowercase().as_str()) {
        (META, "z") => &["Undo"],
        (META_SHIFT, "z") => &["Redo"],
        (META, "arrowup") => &["MoveToBeginningOfDocument"],
        (META_SHIFT, "arrowup") => &["MoveToBeginningOfDocumentAndModifySelection"],
        (META, "arrowdown") => &["MoveToEndOfDocument"],
        (META_SHIFT, "arrowdown") => &["MoveToEndOfDocumentAndModifySelection"],
        (META, "arrowleft") => &["MoveToBeginningOfLine"],
        (META_SHIFT, "arrowleft") => &["MoveToBeginningOfLineAndModifySelection"],
        (META, "arrowright") => &["MoveToEndOfLine"],
        (META_SHIFT, "arrowright") => &["MoveToEndOfLineAndModifySelection"],
        (ALT, "arrowleft") => &["MoveWordLeft"],
        (ALT_SHIFT, "arrowleft") => &["MoveWordLeftAndModifySelection"],
        (ALT, "arrowright") => &["MoveWordRight"],
        (ALT_SHIFT, "arrowright") => &["MoveWordRightAndModifySelection"],
        (ALT, "arrowup") => &["MoveToBeginningOfParagraph"],
        (ALT_SHIFT, "arrowup") => &["MoveToBeginningOfParagraphAndModifySelection"],
        (ALT, "arrowdown") => &["MoveToEndOfParagraph"],
        (ALT_SHIFT, "arrowdown") => &["MoveToEndOfParagraphAndModifySelection"],
        (ALT, "backspace") => &["DeleteWordBackward"],
        (META, "backspace") => &["DeleteToBeginningOfLine"],
        (ALT, "delete") => &["DeleteWordForward"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_macs_chords_carry_the_editing_its_keyboard_gives_them() {
        let commands = |chord: &str| {
            let (held, key) = chord.rsplit_once('+').unwrap_or(("", chord));
            mac_commands(modifiers(held), key)
        };
        assert_eq!(
            commands("Meta+Shift+ArrowDown"),
            ["MoveToEndOfDocumentAndModifySelection"]
        );
        assert_eq!(commands("Meta+ArrowDown"), ["MoveToEndOfDocument"]);
        assert_eq!(commands("Meta+z"), ["Undo"]);
        assert_eq!(commands("Meta+Shift+z"), ["Redo"]);
        assert_eq!(
            commands("Alt+Shift+ArrowLeft"),
            ["MoveWordLeftAndModifySelection"]
        );
        assert_eq!(commands("Alt+Backspace"), ["DeleteWordBackward"]);
        for chord in [
            "Meta+c",
            "Meta+x",
            "Meta+v",
            "Control+End",
            "End",
            "Shift+Home",
            "Backspace",
            "Meta+a",
        ] {
            assert!(commands(chord).is_empty(), "{chord}");
        }
    }

    #[test]
    fn select_all_is_given_its_command_and_a_mac_its_chords_too() {
        let params = key("Control+a").unwrap();
        assert_eq!(params["commands"], json!(["SelectAll"]));
        let params = key("Meta+Shift+ArrowDown").unwrap();
        if cfg!(target_os = "macos") {
            assert_eq!(
                params["commands"],
                json!(["MoveToEndOfDocumentAndModifySelection"])
            );
        } else {
            assert!(params.get("commands").is_none());
        }
        assert!(key("Enter").unwrap().get("commands").is_none());
    }
}
