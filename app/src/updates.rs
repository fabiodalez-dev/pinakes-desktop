//! Only the native shell can choose an installer. The webview supplies the version the reader approved.
use super::{copies, Lib};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{ipc::Channel, AppHandle, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

const RELEASES: &str = "https://github.com/fabiodalez-dev/pinakes-desktop/releases/download/";
static INSTALLING: AtomicBool = AtomicBool::new(false);

struct Installing;
impl Drop for Installing {
    fn drop(&mut self) {
        INSTALLING.store(false, Ordering::Release);
    }
}

fn trusted_asset(version: &str, url: &str) -> bool {
    url.strip_prefix(&format!("{RELEASES}v{version}/")).is_some_and(|file| {
        !file.is_empty() && file.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    })
}

async fn available<R: Runtime>(app: &AppHandle<R>) -> Result<Option<Update>, &'static str> {
    let updater = app.updater_builder().timeout(Duration::from_secs(20)).build().map_err(|_| "check")?;
    let update = updater.check().await.map_err(|_| "check")?;
    if let Some(u) = &update {
        if !trusted_asset(&u.version, u.download_url.as_str()) || u.signature.is_empty() {
            return Err("untrusted");
        }
    }
    Ok(update)
}

#[tauri::command]
pub async fn check_update<R: Runtime>(app: AppHandle<R>) -> Result<Option<String>, &'static str> {
    Ok(available(&app).await?.map(|u| u.version))
}

#[tauri::command]
pub async fn install_update<R: Runtime>(app: AppHandle<R>, lib: Lib<'_>, version: String, progress: Channel<u8>) -> Result<(), &'static str> {
    if INSTALLING.swap(true, Ordering::AcqRel) {
        return Err("busy");
    }
    let _guard = Installing;
    // A newer release may have appeared while the confirmation was open.
    let mut update = available(&app).await?.filter(|u| u.version == version).ok_or("changed")?;
    update.timeout = Some(Duration::from_secs(600));
    let (mut downloaded, mut reported) = (0_u64, 0_u8);
    // download verifies both the signature and its signed version before returning any bytes.
    let bytes = update.download(|size, total| {
        downloaded += size as u64;
        if let Some(total) = total.filter(|t| *t > 0) {
            let percent = (downloaded.saturating_mul(100) / total).min(99) as u8;
            if percent > reported {
                reported = percent;
                let _ = progress.send(percent);
            }
        }
    }, || {}).await.map_err(|_| "download")?;
    let _ = progress.send(100);
    let library = lib.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        copies::write(library.dir(), &library.db(), "aggiornamento").map_err(|_| "backup")?;
        update.install(bytes).map_err(|_| "install")
    }).await.map_err(|_| "install")??;
    // Windows hands off to the signed installer and exits inside install().
    app.request_restart();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_release_asset_for_the_confirmed_version_is_accepted() {
        let version = "0.6.1";
        let good = format!("{RELEASES}v{version}/Pinakes-Desktop_0.6.1_aarch64.app.tar.gz");
        assert!(trusted_asset(version, &good));
        assert!(!trusted_asset("0.6.2", &good));
        assert!(!trusted_asset(version, &good.replace("github.com", "example.org")));
        assert!(!trusted_asset(version, &format!("{good}/other")));
        assert!(!trusted_asset(version, &format!("{good}?other")));
    }

    #[test]
    fn production_requires_a_version_bound_signature() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let updater: tauri_plugin_updater::Config = serde_json::from_value(config["plugins"]["updater"].clone()).unwrap();
        assert!(updater.require_signed_version);
        assert!(!updater.pubkey.is_empty());
        assert_eq!(updater.endpoints.len(), 1);
        assert_eq!(updater.endpoints[0].as_str(), "https://github.com/fabiodalez-dev/pinakes-desktop/releases/latest/download/latest.json");
    }
}
