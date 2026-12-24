use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::models::{AppError, AppResult, PlaylistItem};
use crate::paths::{path_to_string, playlist_path};

pub fn clear_playlist() -> AppResult<()> {
    let path = playlist_path()?;
    if path.exists() {
        fs::remove_file(&path)?;
    }
    Ok(())
}

pub fn write_and_open_playlist(items: &[PlaylistItem]) -> AppResult<String> {
    if items.is_empty() {
        return Err(AppError::Message("Results list is empty".into()));
    }

    let path = playlist_path()?;
    let mut body = String::from("MPCPLAYLIST\n");
    for (i, item) in items.iter().enumerate() {
        let n = i + 1;
        let entry_type = if item.is_delimiter { 1 } else { 0 };
        body.push_str(&format!("{n},type,{entry_type}\n"));
        body.push_str(&format!("{n},filename,{}\n", item.path));
    }
    fs::write(&path, body)?;

    open_with_mpc(&path)?;
    Ok(path.to_string_lossy().into_owned())
}

pub fn open_path(path: &str) -> AppResult<()> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", "", path])
            .spawn()
            .map_err(|e| AppError::Message(format!("Failed to open file: {e}")))?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| AppError::Message(format!("Failed to open file: {e}")))?;
        return Ok(());
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| AppError::Message(format!("Failed to open file: {e}")))?;
        Ok(())
    }
}

/// Open the parent folder in the file manager and select `path` (Explorer /select).
pub fn reveal_in_folder(path: &str) -> AppResult<()> {
    let p = PathBuf::from(path);
    if !p.exists() {
        return Err(AppError::Message(format!("Path not found: {path}")));
    }

    #[cfg(target_os = "windows")]
    {
        explorer_select_command(&p)?
            .spawn()
            .map_err(|e| AppError::Message(format!("Failed to open file location: {e}")))?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-R", path])
            .spawn()
            .map_err(|e| AppError::Message(format!("Failed to open file location: {e}")))?;
        return Ok(());
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let parent = p
            .parent()
            .ok_or_else(|| AppError::Message("No parent folder".into()))?;
        Command::new("xdg-open")
            .arg(parent)
            .spawn()
            .map_err(|e| AppError::Message(format!("Failed to open file location: {e}")))?;
        Ok(())
    }
}

/// Explorer expects `/select,"C:\folder\file.ext"`. Rust `Command::arg` quotes the
/// whole `/select,path` token when the path has a space, and Explorer then opens
/// Documents instead of the file's folder.
#[cfg(target_os = "windows")]
fn explorer_select_command(path: &std::path::Path) -> AppResult<Command> {
    use std::ffi::OsString;
    use std::os::windows::process::CommandExt;

    let win_path = path_to_string(path);
    if win_path.contains('"') {
        return Err(AppError::Message(
            "Path contains a quote and cannot be shown in Explorer".into(),
        ));
    }

    let mut quoted = OsString::from("\"");
    quoted.push(&win_path);
    quoted.push("\"");

    let explorer = std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("explorer.exe"))
        .unwrap_or_else(|| PathBuf::from("explorer.exe"));

    let mut command = Command::new(explorer);
    command.arg("/select,").raw_arg(quoted);
    Ok(command)
}

fn open_with_mpc(playlist: &PathBuf) -> AppResult<()> {
    let candidates = [
        "mpc-hc64.exe",
        "mpc-hc.exe",
        "mpc-be64.exe",
        "mpc-be.exe",
        "MPC-HC64.exe",
        "MPC-HC.exe",
        "MPC-BE64.exe",
        "MPC-BE.exe",
    ];

    for name in candidates {
        if let Ok(status) = Command::new(name).arg(playlist).spawn() {
            drop(status);
            return Ok(());
        }
    }

    // Fall back to OS association for .mpcpl
    open_path(&playlist.to_string_lossy())
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn explorer_select_quotes_only_the_path() {
        let path = Path::new(r"D:\Media Library\Show, 2024\clip one.mp4");
        let command = explorer_select_command(path).unwrap();
        let args: Vec<String> = command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            vec![
                "/select,".to_string(),
                r#""D:\Media Library\Show, 2024\clip one.mp4""#.to_string(),
            ]
        );
    }
}
