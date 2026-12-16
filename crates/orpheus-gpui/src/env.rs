//! Environment cleanup for daemon & spawned editors when launched outside a shell.

use std::path::{Path, PathBuf};

pub fn appimage() -> Option<PathBuf> {
    let appdir = std::env::var_os("APPDIR")?;
    let inside = std::env::current_exe().is_ok_and(|exe| exe.starts_with(&appdir));
    std::env::var_os("APPIMAGE")
        .filter(|_| inside)
        .map(PathBuf::from)
}

/// Call before spawning any threads in the daemon process.
pub fn prepare_daemon() {
    if appimage().is_some() {
        leave_appimage();
    }
    #[cfg(target_os = "macos")]
    if let Some(path) = login_shell_path() {
        // SAFETY: called at daemon startup before spawning threads.
        unsafe { std::env::set_var("PATH", path) };
    }
}

fn leave_appimage() {
    let Some(appdir) = std::env::var_os("APPDIR").map(PathBuf::from) else {
        return;
    };
    for (key, cleaned) in cleaned_vars(&appdir) {
        // SAFETY: called at daemon startup before spawning threads.
        unsafe {
            match cleaned {
                Some(cleaned) => std::env::set_var(&key, cleaned),
                None => std::env::remove_var(&key),
            }
        }
    }
    for key in APPIMAGE_VARS {
        // SAFETY: called at daemon startup before spawning threads.
        unsafe { std::env::remove_var(key) };
    }
}

const APPIMAGE_VARS: [&str; 4] = ["APPDIR", "APPIMAGE", "ARGV0", "OWD"];

fn cleaned_vars(appdir: &Path) -> Vec<(String, Option<String>)> {
    std::env::vars()
        .filter_map(|(key, value)| {
            let cleaned = without(&value, appdir);
            (cleaned.as_deref() != Some(value.as_str())).then_some((key, cleaned))
        })
        .collect()
}

pub fn leave_appimage_for(command: &mut std::process::Command) {
    let Some(appdir) = std::env::var_os("APPDIR").map(PathBuf::from) else {
        return;
    };
    if appimage().is_none() {
        return;
    }
    for (key, cleaned) in cleaned_vars(&appdir) {
        match cleaned {
            Some(cleaned) => command.env(&key, cleaned),
            None => command.env_remove(&key),
        };
    }
    for key in APPIMAGE_VARS {
        command.env_remove(key);
    }
}

fn without(value: &str, dir: &Path) -> Option<String> {
    if !value.contains(&*dir.to_string_lossy()) {
        return Some(value.to_string());
    }
    let kept: Vec<_> = value
        .split(':')
        .filter(|entry| !entry.is_empty() && !Path::new(entry).starts_with(dir))
        .collect();
    (!kept.is_empty()).then(|| kept.join(":"))
}

#[cfg(target_os = "macos")]
fn login_shell_path() -> Option<String> {
    use std::process::{Command, Stdio};

    const MARK: &str = "__ORPHEUS_PATH__";
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let output = Command::new(shell)
            .args(["-ilc", &format!("printf '{MARK}%s{MARK}' \"$PATH\"")])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        let _ = send.send(output);
    });
    let output = receive
        .recv_timeout(std::time::Duration::from_secs(5))
        .ok()?
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let path = text.split(MARK).nth(1)?;
    (!path.is_empty()).then(|| path.to_string())
}
