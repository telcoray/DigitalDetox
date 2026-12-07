//! Language detection and translations for the Windows UI (English and Italian).
//!
//! Follows the user's Windows display language automatically via `GetUserDefaultUILanguage`:
//! Italian on an Italian Windows, English everywhere else.

#[cfg(not(test))]
use std::sync::OnceLock;

/// Windows primary language ID for Italian (`LANG_ITALIAN` in winnt.h)
const LANG_ITALIAN: u16 = 0x10;

/// True when the UI should be shown in Italian.
/// During unit tests this stays false so existing assertions don't depend on the host OS locale.
pub fn is_italian() -> bool {
    #[cfg(test)]
    {
        false
    }
    #[cfg(not(test))]
    {
        static ITALIAN: OnceLock<bool> = OnceLock::new();
        *ITALIAN.get_or_init(detect_italian)
    }
}

#[cfg(not(test))]
fn detect_italian() -> bool {
    let lang_id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    is_italian_lang_id(lang_id)
}

fn is_italian_lang_id(lang_id: u16) -> bool {
    (lang_id & 0x03ff) == LANG_ITALIAN
}

/// Picks `it` when running in Italian, `en` otherwise.
pub fn pick<'a>(en: &'a str, it: &'a str) -> &'a str {
    if is_italian() { it } else { en }
}

/// Translates pairing failure reasons emitted by `src/sync/mod.rs`.
pub fn pairing_failed(reason: &'static str) -> &'static str {
    if !is_italian() {
        return reason;
    }
    match reason {
        "Wrong code. Check it and try again." => "Codice errato. Controllalo e riprova.",
        "The other device entered a different code." => "L'altro dispositivo ha inserito un codice diverso.",
        "The code has expired." => "Il codice è scaduto.",
        "No device answered. Is it showing the code, on the same network?" => {
            "Nessun dispositivo ha risposto. Mostra il codice sulla stessa rete?"
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_italian_primary_language_id() {
        // it-IT (0x0410) and it-CH (0x0810)
        assert!(is_italian_lang_id(0x0410));
        assert!(is_italian_lang_id(0x0810));
        // en-US (0x0409) and en-GB (0x0809)
        assert!(!is_italian_lang_id(0x0409));
        assert!(!is_italian_lang_id(0x0809));
    }
}
