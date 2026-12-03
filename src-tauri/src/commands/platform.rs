use tauri::command;

/// True when `flatpak_id` (the value of `FLATPAK_ID`) marks a Flatpak sandbox.
pub fn flatpak_id_set(flatpak_id: Option<&std::ffi::OsStr>) -> bool {
    flatpak_id.is_some_and(|id| !id.is_empty())
}

/// True when the app runs inside a Flatpak sandbox. Flatpak sets `FLATPAK_ID` for every app it
/// runs, and Flathub delivers updates there, so the self-updater stays off.
pub fn running_in_flatpak() -> bool {
    flatpak_id_set(std::env::var_os("FLATPAK_ID").as_deref())
}

/// Whether this is a Flatpak build; the frontend skips the updater `check()` when it is.
#[command]
pub async fn is_flatpak() -> bool {
    running_in_flatpak()
}

#[cfg(test)]
mod tests {
    use super::flatpak_id_set;
    use std::ffi::OsStr;

    #[test]
    fn flatpak_id_marks_flatpak() {
        assert!(flatpak_id_set(Some(OsStr::new("io.github.casavargas.DebridDownloader"))));
    }

    #[test]
    fn missing_or_empty_flatpak_id_is_not_flatpak() {
        assert!(!flatpak_id_set(None));
        assert!(!flatpak_id_set(Some(OsStr::new(""))));
    }
}
