//! Apple's iPhone driver on Windows (Apple Mobile Device Support = usbmuxd).
//! The installer checks for it and installs Apple's own MSI if it is missing,
//! so nobody has to install iTunes first.

use crate::error::AppError;
use crate::operation::Operation;
use tauri::{AppHandle, Window};

/// Apple's own download (the same file winget's `Apple.AppleMobileDeviceSupport` uses).
#[cfg(windows)]
const AMDS_URL: &str = "https://swcdn.apple.com/content/downloads/20/49/047-76422/qcw2a7028lr8yp4rdkrfyzkvlhi9q1gg2g/AppleMobileDeviceSupport64.msi";
#[cfg(windows)]
const AMDS_SHA256: &str = "b60533fb54e7bd81ffc52d99678a9cce04e58cb54a76281bd7b1309f20d360e9";

/// True when usbmuxd answers (Windows: Apple Mobile Device Service on 127.0.0.1:27015).
#[tauri::command]
pub async fn drivers_ready() -> bool {
    #[cfg(windows)]
    {
        tokio::time::timeout(
            std::time::Duration::from_millis(1500),
            tokio::net::TcpStream::connect("127.0.0.1:27015"),
        )
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        true
    }
}

#[tauri::command]
pub async fn install_drivers_operation(handle: AppHandle, window: Window) -> Result<(), AppError> {
    let op = Operation::new("install_drivers".to_string(), &window);
    #[cfg(windows)]
    {
        use tauri::Manager;
        op.start("download")?;
        let dest = handle
            .path()
            .temp_dir()
            .map_err(|e| AppError::Filesystem("Failed to get temp dir".into(), e.to_string()))?
            .join("AppleMobileDeviceSupport64.msi");
        op.fail_if_err("download", crate::sideload::download(AMDS_URL, &dest).await)?;
        let bytes = op.fail_if_err(
            "download",
            tokio::fs::read(&dest)
                .await
                .map_err(|e| AppError::Filesystem("Failed to read download".into(), e.to_string())),
        )?;
        let digest = sha256_hex(&bytes);
        if digest != AMDS_SHA256 {
            let _ = tokio::fs::remove_file(&dest).await;
            return op.fail(
                "download",
                AppError::Download(format!("Apple driver checksum mismatch ({digest})")),
            );
        }
        op.move_on("download", "install")?;
        // msiexec asks for administrator rights (UAC) by itself; /passive shows only a progress bar
        let status = op.fail_if_err(
            "install",
            tokio::process::Command::new("msiexec")
                .arg("/i")
                .arg(&dest)
                .args(["/passive", "/norestart"])
                .status()
                .await
                .map_err(|e| AppError::Misc(format!("Failed to start the driver installer: {e}"))),
        )?;
        let _ = tokio::fs::remove_file(&dest).await;
        // 0 = done, 3010 = done but a restart is suggested
        if !matches!(status.code(), Some(0) | Some(3010)) {
            return op.fail(
                "install",
                AppError::Misc(format!("Driver installer exited with {:?}", status.code())),
            );
        }
        // the service needs a moment to start listening
        let mut ready = false;
        for _ in 0..60 {
            if drivers_ready().await {
                ready = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
        // Not running yet (or Windows asked for a restart, 3010): the driver loads after a restart.
        if !ready || status.code() == Some(3010) {
            return op.fail(
                "install",
                AppError::Misc(
                    "Ο driver της Apple εγκαταστάθηκε, αλλά χρειάζεται επανεκκίνηση του υπολογιστή για να φορτώσει. Κάνε επανεκκίνηση και άνοιξε ξανά το Muse Installer.

The Apple driver is installed but needs a PC restart to load. Restart and open the Muse Installer again.".into(),
                ),
            );
        }
        op.complete("install")?;
    }
    #[cfg(not(windows))]
    {
        let _ = handle;
        op.start("install")?;
        op.complete("install")?;
    }
    Ok(())
}

#[cfg(windows)]
fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
