//! Daemon connection, spawning, OS helpers, and external/browser editor launch.

#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use orpheus_core::client::Client;
use orpheus_core::launch::Programs;
use orpheus_core::{Config, daemon, platform};
use serde_json::Value;

use crate::env;

const MAX_ATTACHMENT: usize = 20 * 1024 * 1024;

pub fn config() -> Result<Config> {
    let (data_dir, root) = match std::env::var_os("ORPHEUS_HOME") {
        Some(dir) => (PathBuf::from(&dir).join("data"), PathBuf::from(dir)),
        None => {
            let home = platform::home_dir().context("cannot find the home folder")?;
            (platform::default_data_dir(&home), home.join(".orpheus"))
        }
    };
    let exe = std::env::current_exe()?.to_string_lossy().into_owned();
    Ok(Config {
        data_dir,
        bots_dir: root.join("bots"),
        worktrees_dir: root.join("worktrees"),
        cli_command: vec![exe, "cli".into()],
        programs: Programs::default(),
    })
}

/// Connects to the daemon, starting one if needed. Returns `(client, outdated)`.
pub fn connect(data_dir: &Path) -> Result<(Client, bool)> {
    let client = Client::new(data_dir);
    if let Ok(hello) = client.call("hello", Value::Null) {
        if hello["build"] == daemon::build_id() {
            return Ok((client, false));
        }
        if hello["running"] != 0 {
            return Ok((client, true));
        }
        let _ = client.call("shutdown", Value::Null);
    }
    let start = Instant::now();
    let mut spawned: Option<Instant> = None;
    while start.elapsed() < Duration::from_secs(8) {
        if spawned.is_none_or(|at| at.elapsed() > Duration::from_secs(1)) {
            spawn_daemon(data_dir)?;
            spawned = Some(Instant::now());
        }
        std::thread::sleep(Duration::from_millis(50));
        if client.call("hello", Value::Null).is_ok() {
            return Ok((client, false));
        }
    }
    bail!(
        "the Orpheus daemon did not start; see {}",
        data_dir.join("daemon.log").display()
    )
}

pub fn spawn_daemon(data_dir: &Path) -> Result<()> {
    std::fs::create_dir_all(data_dir)?;
    let log = std::fs::File::options()
        .create(true)
        .append(true)
        .open(data_dir.join("daemon.log"))?;
    let program = match env::appimage() {
        Some(file) => file,
        None => std::env::current_exe()?,
    };
    let mut command = Command::new(program);
    command
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    #[cfg(unix)]
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(
            platform::DETACHED_PROCESS
                | platform::CREATE_NEW_PROCESS_GROUP
                | platform::CREATE_NO_WINDOW,
        );
    }
    let mut child = command.spawn().context("starting the Orpheus daemon")?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub fn open_url(url: &str) -> Result<()> {
    if !url.starts_with("https://") && !url.starts_with("http://127.0.0.1:") {
        bail!("only https or local links can be opened");
    }
    #[cfg(windows)]
    let (opener, leading) = ("rundll32", Some("url.dll,FileProtocolHandler"));
    #[cfg(target_os = "macos")]
    let (opener, leading) = ("open", None::<&str>);
    #[cfg(not(any(windows, target_os = "macos")))]
    let (opener, leading) = ("xdg-open", None::<&str>);
    let mut child = platform::command(opener)
        .args(leading)
        .arg(url)
        .spawn()
        .with_context(|| format!("running {opener}"))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub fn save_attachment(data_dir: &Path, bytes: &[u8], extension: &str) -> Result<String> {
    if !["png", "jpeg", "jpg", "gif", "webp"].contains(&extension) {
        bail!("{extension} images are not supported");
    }
    if bytes.len() > MAX_ATTACHMENT {
        bail!("the image is larger than 20 MB");
    }
    let ext = if extension == "jpg" { "jpeg" } else { extension };
    let dir = data_dir.join("attachments");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{}.{ext}", uuid::Uuid::new_v4()));
    std::fs::write(&file, bytes)?;
    Ok(file.to_string_lossy().into_owned())
}

#[derive(Clone, PartialEq, Debug)]
pub struct FoundEditor {
    pub id: &'static str,
    pub label: &'static str,
    pub command: String,
}

const EDITORS: &[(&str, &str, &[&str], &str)] = &[
    (
        "zed",
        "Zed",
        &["zed", "zeditor"],
        "/Applications/Zed.app/Contents/MacOS/cli",
    ),
    (
        "code",
        "VS Code",
        &["code"],
        "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code",
    ),
    (
        "cursor",
        "Cursor",
        &["cursor"],
        "/Applications/Cursor.app/Contents/Resources/app/bin/cursor",
    ),
    (
        "codium",
        "VSCodium",
        &["codium"],
        "/Applications/VSCodium.app/Contents/Resources/app/bin/codium",
    ),
    (
        "subl",
        "Sublime Text",
        &["subl"],
        "/Applications/Sublime Text.app/Contents/SharedSupport/bin/subl",
    ),
];

fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(home) = platform::home_dir() {
        dirs.push(home.join(".local/bin"));
    }
    #[cfg(not(windows))]
    for extra in ["/usr/local/bin", "/opt/homebrew/bin", "/snap/bin"] {
        dirs.push(extra.into());
    }
    dirs
}

fn find_in(dirs: &[PathBuf], program: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        dirs.iter()
            .find_map(|d| platform::resolve_program(&d.join(program).to_string_lossy()))
    }
    #[cfg(not(windows))]
    {
        dirs.iter().map(|d| d.join(program)).find(|p| p.is_file())
    }
}

pub fn detect_editors() -> Vec<FoundEditor> {
    let dirs = search_dirs();
    EDITORS
        .iter()
        .filter_map(|(id, label, programs, app)| {
            let path = programs.iter().find_map(|p| find_in(&dirs, p)).or_else(|| {
                Some(PathBuf::from(app)).filter(|p| cfg!(target_os = "macos") && p.is_file())
            })?;
            Some(FoundEditor {
                id,
                label,
                command: path.to_string_lossy().into_owned(),
            })
        })
        .collect()
}

fn words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                started = true;
            }
            (None, c) if c.is_whitespace() => {
                if started || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            (None, c) => word.push(c),
        }
    }
    if started || !word.is_empty() {
        words.push(word);
    }
    words
}

pub fn open_in_editor(
    cwd: &str,
    configured: Option<&str>,
    requested: Option<&str>,
) -> Result<()> {
    if !Path::new(cwd).is_dir() {
        bail!("the folder {cwd} no longer exists");
    }
    let found = detect_editors();
    let line = match requested {
        Some(r) if Some(r) == configured || found.iter().any(|f| f.command == r) => r.to_string(),
        Some(_) => bail!("that is not one of the editors found"),
        None => match (configured, found.first()) {
            (Some(c), _) => c.to_string(),
            (None, Some(f)) => f.command.clone(),
            (None, None) => bail!("no editor was found; set the command in Settings, Editor"),
        },
    };
    let args = words(&line);
    if args.is_empty() {
        bail!("the editor command is empty");
    }
    let mut run = platform::command(&args[0]);
    run.args(&args[1..])
        .arg(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    env::leave_appimage_for(&mut run);
    let mut child = run
        .spawn()
        .with_context(|| format!("running {}", args[0]))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Launches `code-server` on `cwd` (if installed or configured) and opens it in the browser.
pub fn open_code_server_in_browser(
    data_dir: &Path,
    cwd: &str,
    custom_server_path: Option<&str>,
) -> Result<()> {
    if !Path::new(cwd).is_dir() {
        bail!("the folder {cwd} no longer exists");
    }
    let binary = match custom_server_path.filter(|s| !s.trim().is_empty()) {
        Some(p) => PathBuf::from(p),
        None => {
            let editor_root = data_dir.join("editor");
            let found = std::fs::read_dir(&editor_root)
                .ok()
                .and_then(|entries| {
                    entries
                        .flatten()
                        .map(|e| e.path().join("bin/code-server"))
                        .find(|p| p.is_file())
                });
            match found {
                Some(b) => b,
                None => bail!("code-server is not installed; set a custom server path in Settings or use Open in editor"),
            }
        }
    };
    if !binary.is_file() {
        bail!("code-server binary not found at {}", binary.display());
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    drop(listener);
    let addr = format!("127.0.0.1:{port}");
    let user_data = data_dir.join("editor-user-data");
    std::fs::create_dir_all(&user_data)?;
    let mut cmd = platform::command(&*binary.to_string_lossy());
    cmd.args([
        "--bind-addr",
        &addr,
        "--auth",
        "none",
        "--disable-telemetry",
        "--user-data-dir",
    ])
    .arg(&user_data)
    .arg(cwd)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    env::leave_appimage_for(&mut cmd);
    let mut child = cmd.spawn().context("starting code-server")?;
    let url = format!("http://{addr}/?folder={cwd}");
    std::thread::spawn(move || {
        // Wait briefly for the port to accept connections, then open the system browser.
        for _ in 0..40 {
            if std::net::TcpStream::connect(&addr).is_ok() {
                let _ = open_url(&url);
                break;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        let _ = child.wait();
    });
    Ok(())
}
