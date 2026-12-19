//! Where Mistral Shell keeps its files: %APPDATA%\MistralShell

use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("MistralShell");
    let _ = std::fs::create_dir_all(&dir);
    dir
}
