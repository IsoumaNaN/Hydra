use global_hotkey::hotkey::{Code, HotKey, Modifiers};

/// Parses a human-readable shortcut string such as `"Alt+Space"`, `"Ctrl+Shift+V"`,
/// `"Ctrl+Alt+K"`, `"Super+Space"`, `"F1"`..`"F12"`, or `"Ctrl+Comma"` into a `HotKey`.
pub fn parse_hotkey(shortcut: &str) -> Result<HotKey, String> {
    let trimmed = shortcut.trim();
    if trimmed.is_empty() {
        return Err("Hotkey cannot be empty".to_string());
    }

    let mut mods = Modifiers::empty();
    let mut main_key: Option<Code> = None;

    for raw_part in trimmed.split('+') {
        let token = raw_part.trim();
        if token.is_empty() {
            return Err(format!("Invalid empty token in hotkey '{trimmed}'"));
        }

        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "commandorcontrol" | "cmdorctrl" => mods |= Modifiers::CONTROL,
            "alt" | "option" => mods |= Modifiers::ALT,
            "shift" => mods |= Modifiers::SHIFT,
            "super" | "win" | "windows" | "meta" | "cmd" | "command" => mods |= Modifiers::META,
            other => {
                let code = parse_key_code(other)
                    .ok_or_else(|| format!("Unsupported key '{token}' in hotkey '{trimmed}'"))?;
                if main_key.is_some() {
                    return Err(format!(
                        "Hotkey '{trimmed}' specifies more than one non-modifier key"
                    ));
                }
                main_key = Some(code);
            }
        }
    }

    let key = main_key.ok_or_else(|| format!("Hotkey '{trimmed}' is missing a main key"))?;
    let mods_opt = if mods.is_empty() { None } else { Some(mods) };
    Ok(HotKey::new(mods_opt, key))
}

fn parse_key_code(token: &str) -> Option<Code> {
    match token {
        // Letters (both `"a"` and `"keya"`)
        "a" | "keya" => Some(Code::KeyA),
        "b" | "keyb" => Some(Code::KeyB),
        "c" | "keyc" => Some(Code::KeyC),
        "d" | "keyd" => Some(Code::KeyD),
        "e" | "keye" => Some(Code::KeyE),
        "f" | "keyf" => Some(Code::KeyF),
        "g" | "keyg" => Some(Code::KeyG),
        "h" | "keyh" => Some(Code::KeyH),
        "i" | "keyi" => Some(Code::KeyI),
        "j" | "keyj" => Some(Code::KeyJ),
        "k" | "keyk" => Some(Code::KeyK),
        "l" | "keyl" => Some(Code::KeyL),
        "m" | "keym" => Some(Code::KeyM),
        "n" | "keyn" => Some(Code::KeyN),
        "o" | "keyo" => Some(Code::KeyO),
        "p" | "keyp" => Some(Code::KeyP),
        "q" | "keyq" => Some(Code::KeyQ),
        "r" | "keyr" => Some(Code::KeyR),
        "s" | "keys" => Some(Code::KeyS),
        "t" | "keyt" => Some(Code::KeyT),
        "u" | "keyu" => Some(Code::KeyU),
        "v" | "keyv" => Some(Code::KeyV),
        "w" | "keyw" => Some(Code::KeyW),
        "x" | "keyx" => Some(Code::KeyX),
        "y" | "keyy" => Some(Code::KeyY),
        "z" | "keyz" => Some(Code::KeyZ),

        // Digits (both `"0"` and `"digit0"`)
        "0" | "digit0" => Some(Code::Digit0),
        "1" | "digit1" => Some(Code::Digit1),
        "2" | "digit2" => Some(Code::Digit2),
        "3" | "digit3" => Some(Code::Digit3),
        "4" | "digit4" => Some(Code::Digit4),
        "5" | "digit5" => Some(Code::Digit5),
        "6" | "digit6" => Some(Code::Digit6),
        "7" | "digit7" => Some(Code::Digit7),
        "8" | "digit8" => Some(Code::Digit8),
        "9" | "digit9" => Some(Code::Digit9),

        // Function keys
        "f1" => Some(Code::F1),
        "f2" => Some(Code::F2),
        "f3" => Some(Code::F3),
        "f4" => Some(Code::F4),
        "f5" => Some(Code::F5),
        "f6" => Some(Code::F6),
        "f7" => Some(Code::F7),
        "f8" => Some(Code::F8),
        "f9" => Some(Code::F9),
        "f10" => Some(Code::F10),
        "f11" => Some(Code::F11),
        "f12" => Some(Code::F12),

        // Whitespace / editing / navigation
        "space" | "spacebar" => Some(Code::Space),
        "tab" => Some(Code::Tab),
        "enter" | "return" => Some(Code::Enter),
        "escape" | "esc" => Some(Code::Escape),
        "backspace" => Some(Code::Backspace),
        "delete" | "del" => Some(Code::Delete),
        "insert" | "ins" => Some(Code::Insert),
        "home" => Some(Code::Home),
        "end" => Some(Code::End),
        "pageup" | "pgup" => Some(Code::PageUp),
        "pagedown" | "pgdn" => Some(Code::PageDown),
        "up" | "arrowup" => Some(Code::ArrowUp),
        "down" | "arrowdown" => Some(Code::ArrowDown),
        "left" | "arrowleft" => Some(Code::ArrowLeft),
        "right" | "arrowright" => Some(Code::ArrowRight),

        // Punctuation
        "comma" | "," => Some(Code::Comma),
        "period" | "." => Some(Code::Period),
        "slash" | "/" => Some(Code::Slash),
        "backslash" | "\\" => Some(Code::Backslash),
        "backquote" | "grave" | "`" => Some(Code::Backquote),
        "minus" | "-" => Some(Code::Minus),
        "equal" | "equals" | "=" => Some(Code::Equal),
        "bracketleft" | "[" => Some(Code::BracketLeft),
        "bracketright" | "]" => Some(Code::BracketRight),
        "semicolon" | ";" => Some(Code::Semicolon),
        "quote" | "'" => Some(Code::Quote),

        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_shortcuts_and_aliases() {
        let hk = parse_hotkey("Alt+Space").unwrap();
        assert_eq!(hk.mods, Modifiers::ALT);
        assert_eq!(hk.key, Code::Space);

        let cb = parse_hotkey("Ctrl+Shift+V").unwrap();
        assert_eq!(cb.mods, Modifiers::CONTROL | Modifiers::SHIFT);
        assert_eq!(cb.key, Code::KeyV);

        let combo = parse_hotkey("  ctrl + alt + k ").unwrap();
        assert_eq!(combo.mods, Modifiers::CONTROL | Modifiers::ALT);
        assert_eq!(combo.key, Code::KeyK);

        let sup = parse_hotkey("Super+Space").unwrap();
        assert_eq!(sup.mods, Modifiers::META);
        assert_eq!(sup.key, Code::Space);

        let f_key = parse_hotkey("Ctrl+F12").unwrap();
        assert_eq!(f_key.mods, Modifiers::CONTROL);
        assert_eq!(f_key.key, Code::F12);

        let punct = parse_hotkey("Ctrl+Comma").unwrap();
        assert_eq!(punct.mods, Modifiers::CONTROL);
        assert_eq!(punct.key, Code::Comma);

        let backtick = parse_hotkey("Alt+Backquote").unwrap();
        assert_eq!(backtick.mods, Modifiers::ALT);
        assert_eq!(backtick.key, Code::Backquote);

        let digit = parse_hotkey("Alt+Shift+5").unwrap();
        assert_eq!(digit.mods, Modifiers::ALT | Modifiers::SHIFT);
        assert_eq!(digit.key, Code::Digit5);
    }

    #[test]
    fn rejects_invalid_hotkeys() {
        assert!(parse_hotkey("").is_err());
        assert!(parse_hotkey("   ").is_err());
        assert!(parse_hotkey("Ctrl+Alt").is_err());
        assert!(parse_hotkey("Ctrl++K").is_err());
        assert!(parse_hotkey("Ctrl+A+B").is_err());
        assert!(parse_hotkey("Ctrl+NotAKey").is_err());
    }
}
