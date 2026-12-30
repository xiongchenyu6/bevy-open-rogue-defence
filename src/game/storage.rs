//! Where the campaign and the battle that waits outlive the program: a file on a computer, the storage of the page in
//! a browser, and nowhere in tests and captures.

#[derive(Clone, Debug, Default)]
pub(super) enum Storage {
    #[default]
    Memory,
    #[cfg(not(target_arch = "wasm32"))]
    File(std::path::PathBuf),
    #[cfg(target_arch = "wasm32")]
    Browser(&'static str),
}

impl Storage {
    /// What the campaign has brought. A capture leaves the player's own alone.
    pub(super) fn campaign(capture: bool) -> Result<Self, String> {
        #[cfg(target_arch = "wasm32")]
        return Ok(item(capture, "rogue_commander_campaign_v1"));
        #[cfg(not(target_arch = "wasm32"))]
        Ok(file(capture)?.map_or(Self::Memory, Self::File))
    }

    /// The battle that waits, beside it.
    pub(super) fn run(capture: bool) -> Result<Self, String> {
        #[cfg(target_arch = "wasm32")]
        return Ok(item(capture, "rogue_commander_run_v1"));
        #[cfg(not(target_arch = "wasm32"))]
        Ok(file(capture)?.map_or(Self::Memory, |path| Self::File(path.with_extension("run"))))
    }

    pub(super) fn is_memory(&self) -> bool {
        matches!(self, Self::Memory)
    }

    /// What was written last, or nothing.
    pub(super) fn read(&self) -> Result<Option<String>, String> {
        match self {
            Self::Memory => Ok(None),
            #[cfg(not(target_arch = "wasm32"))]
            Self::File(path) => match std::fs::read_to_string(path) {
                Ok(text) => Ok(Some(text)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(format!("Could not read {}: {error}", path.display())),
            },
            #[cfg(target_arch = "wasm32")]
            Self::Browser(item) => browser()?
                .get_item(item)
                .map_err(|_| format!("Could not read {item}")),
        }
    }

    pub(super) fn write(&self, text: &str) -> Result<(), String> {
        match self {
            Self::Memory => Ok(()),
            #[cfg(not(target_arch = "wasm32"))]
            Self::File(path) => write_file(path, text)
                .map_err(|error| format!("Could not write {}: {error}", path.display())),
            #[cfg(target_arch = "wasm32")]
            Self::Browser(item) => browser()?
                .set_item(item, text)
                .map_err(|_| format!("Could not write {item}")),
        }
    }

    pub(super) fn remove(&self) -> Result<(), String> {
        match self {
            Self::Memory => Ok(()),
            #[cfg(not(target_arch = "wasm32"))]
            Self::File(path) => match std::fs::remove_file(path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(format!("Could not remove {}: {error}", path.display()))
                }
                _ => Ok(()),
            },
            #[cfg(target_arch = "wasm32")]
            Self::Browser(item) => browser()?
                .remove_item(item)
                .map_err(|_| format!("Could not remove {item}")),
        }
    }
}

/// Tells whether a text is as it was written.
pub(super) fn checksum(text: &str) -> u64 {
    text.bytes().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

/// The file of the campaign: ROGUE_CAMPAIGN_SAVE, or one among the player's settings.
#[cfg(not(target_arch = "wasm32"))]
fn file(capture: bool) -> Result<Option<std::path::PathBuf>, String> {
    use std::{env::var_os, path::PathBuf};
    if cfg!(test) {
        return Ok(None);
    }
    if let Some(path) = var_os("ROGUE_CAMPAIGN_SAVE") {
        return Ok(Some(path.into()));
    }
    if capture {
        return Ok(None);
    }
    var_os("XDG_CONFIG_HOME")
        .or_else(|| var_os("APPDATA"))
        .map(PathBuf::from)
        .or_else(|| var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|root| Some(root.join("rogue-commander").join("campaign-v1.save")))
        .ok_or_else(|| "There is no folder for the player's settings".into())
}

#[cfg(target_arch = "wasm32")]
fn item(capture: bool, name: &'static str) -> Storage {
    if capture {
        Storage::Memory
    } else {
        Storage::Browser(name)
    }
}

/// The old file stays whole until the new one is.
#[cfg(not(target_arch = "wasm32"))]
fn write_file(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    std::fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".rogue-{}-{}.tmp",
        std::process::id(),
        SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

#[cfg(target_arch = "wasm32")]
fn browser() -> Result<web_sys::Storage, String> {
    web_sys::window()
        .ok_or("Browser window unavailable")?
        .local_storage()
        .map_err(|_| "Browser storage unavailable")?
        .ok_or_else(|| "Browser storage disabled".into())
}
