//! Downloads new releases in the background. Installing waits for the user, so
//! nothing restarts under their hands. The daemon and its agents keep running.

use std::sync::Mutex;
use std::time::Duration;

use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// The release downloaded and waiting to be installed.
#[derive(Default)]
pub struct Pending(Mutex<Option<(Update, Vec<u8>)>>);

pub fn watch(app: AppHandle) {
    // A build from source has no package to replace.
    if bundle_type().is_none() {
        return;
    }
    std::thread::spawn(move || {
        loop {
            if let Err(e) = tauri::async_runtime::block_on(fetch(&app)) {
                eprintln!("orpheus: looking for updates: {e}");
            }
            std::thread::sleep(EVERY);
        }
    });
}

async fn fetch(app: &AppHandle) -> tauri_plugin_updater::Result<()> {
    let Some(update) = app.updater()?.check().await? else {
        return Ok(());
    };
    let version = update.version.clone();
    if ready(app).as_ref() == Some(&version) {
        return Ok(());
    }
    let bytes = update.download(|_, _| {}, || {}).await?;
    *app.state::<Pending>().0.lock().unwrap() = Some((update, bytes));
    let _ = app.emit("update://ready", version);
    Ok(())
}

fn ready(app: &AppHandle) -> Option<String> {
    let pending = app.state::<Pending>();
    let pending = pending.0.lock().unwrap();
    pending.as_ref().map(|(update, _)| update.version.clone())
}

#[tauri::command]
pub fn update_ready(app: AppHandle) -> Option<String> {
    ready(&app)
}

/// On `.deb` and `.rpm` the system asks for the password here.
#[tauri::command(async)]
pub fn install_update(app: AppHandle, pending: State<Pending>) -> Result<(), String> {
    {
        let pending = pending.0.lock().unwrap();
        let (update, bytes) = pending.as_ref().ok_or("no update is ready")?;
        update.install(bytes).map_err(|e| e.to_string())?;
    }
    app.restart();
}
