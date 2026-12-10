use std::{path::PathBuf, sync::Mutex};

use crate::{
    device::{DeviceInfoMutex, get_provider, get_provider_from_connection, get_usbmuxd},
    error::AppError,
    operation::Operation,
    pairing::{get_app_info, get_sidestore_info, place_file},
};
use isideload::{
    sideload::{application::SpecialApp, sideloader::Sideloader},
    util::callbacks::{ExtensionsBehaviorCallbackBox, MaxCertsCallbackBox},
};
use tauri::{AppHandle, Manager, State, Window};

pub type SideloaderMutex =
    Mutex<Option<Sideloader<MaxCertsCallbackBox, ExtensionsBehaviorCallbackBox>>>;

pub struct SideloaderGuard<'a> {
    state: &'a SideloaderMutex,
    sideloader: Option<Sideloader<MaxCertsCallbackBox, ExtensionsBehaviorCallbackBox>>,
}

impl<'a> SideloaderGuard<'a> {
    pub fn take(state: &'a SideloaderMutex) -> Result<Self, AppError> {
        let mut guard = state.lock().unwrap();
        let sideloader = guard.take().ok_or(AppError::NotLoggedIn)?;
        Ok(Self {
            state,
            sideloader: Some(sideloader),
        })
    }

    pub fn get_mut(
        &mut self,
    ) -> &mut Sideloader<MaxCertsCallbackBox, ExtensionsBehaviorCallbackBox> {
        self.sideloader
            .as_mut()
            .expect("Sideloader should be present")
    }
}

impl Drop for SideloaderGuard<'_> {
    fn drop(&mut self) {
        let mut guard = self.state.lock().unwrap();
        *guard = self.sideloader.take();
    }
}

pub async fn sideload(
    device_state: State<'_, DeviceInfoMutex>,
    sideloader_state: State<'_, SideloaderMutex>,
    app_path: String,
) -> Result<Option<SpecialApp>, AppError> {
    let device = {
        let device_lock = device_state.lock().unwrap();
        match &*device_lock {
            Some(d) => d.clone(),
            None => return Err(AppError::NoDeviceSelected),
        }
    };

    let provider = get_provider(&device.info).await?;

    let mut sideloader = SideloaderGuard::take(&sideloader_state)?;

    let special = sideloader
        .get_mut()
        .install_app(
            &provider,
            app_path.into(),
            true,
            None::<fn(f32) -> std::future::Ready<()>>,
            Some(&device.pairing),
        )
        .await?;

    Ok(special)
}

#[tauri::command]
pub async fn sideload_operation(
    window: Window,
    device_state: State<'_, DeviceInfoMutex>,
    sideloader_state: State<'_, SideloaderMutex>,
    app_path: String,
) -> Result<(), AppError> {
    let op = Operation::new("sideload".to_string(), &window);
    op.start("install")?;
    op.fail_if_err(
        "install",
        sideload(device_state, sideloader_state, app_path).await,
    )?;
    op.complete("install")?;
    Ok(())
}

#[tauri::command]
pub async fn install_sidestore_operation(
    handle: AppHandle,
    window: Window,
    device_state: State<'_, DeviceInfoMutex>,
    sideloader_state: State<'_, SideloaderMutex>,
    nightly: bool,
    live_container: bool,
) -> Result<(), AppError> {
    let op = Operation::new("install_sidestore".to_string(), &window);
    op.start("download")?;
    // TODO: Cache & check version to avoid re-downloading
    let (filename, url) = if live_container {
        if nightly {
            (
                "LiveContainerSideStore-Nightly.ipa",
                "https://github.com/LiveContainer/LiveContainer/releases/download/nightly/LiveContainer+SideStore.ipa",
            )
        } else {
            (
                "LiveContainerSideStore.ipa",
                "https://github.com/LiveContainer/LiveContainer/releases/latest/download/LiveContainer+SideStore.ipa",
            )
        }
    } else if nightly {
        (
            "SideStore-Nightly.ipa",
            "https://github.com/SideStore/SideStore/releases/download/nightly/SideStore.ipa",
        )
    } else {
        (
            "SideStore.ipa",
            "https://github.com/SideStore/SideStore/releases/latest/download/SideStore.ipa",
        )
    };

    let dest = handle
        .path()
        .temp_dir()
        .map_err(|e| AppError::Filesystem("Failed to get temp dir".into(), e.to_string()))?
        .join(filename);
    op.fail_if_err("download", download(url, &dest).await)?;
    op.move_on("download", "install")?;
    let device = {
        let device_guard = device_state.lock().unwrap();
        match &*device_guard {
            Some(d) => d.clone(),
            None => return op.fail("install", AppError::NoDeviceSelected),
        }
    };
    op.fail_if_err(
        "install",
        sideload(
            device_state,
            sideloader_state,
            dest.to_string_lossy().to_string(),
        )
        .await,
    )?;
    op.move_on("install", "pairing")?;
    let sidestore_info = op.fail_if_err(
        "pairing",
        get_sidestore_info(&device.info, live_container).await,
    )?;
    if let Some(info) = sidestore_info {
        let mut usbmuxd = op.fail_if_err("pairing", get_usbmuxd().await)?;

        let provider = op.fail_if_err(
            "pairing",
            get_provider_from_connection(&device.info, &mut usbmuxd).await,
        )?;

        op.fail_if_err(
            "pairing",
            place_file(device.pairing, &provider, info.bundle_id, info.path).await,
        )?;
    } else {
        return op.fail(
            "pairing",
            AppError::HouseArrest(
                "SideStore's not found".into(),
                "The device did not report SideStore's bundle ID as installed".into(),
            ),
        );
    }

    op.complete("pairing")?;
    Ok(())
}

pub async fn download(url: impl AsRef<str>, dest: &PathBuf) -> Result<(), AppError> {
    let response = reqwest::get(url.as_ref())
        .await
        .map_err(|e| AppError::Download(e.to_string()))?;
    if !response.status().is_success() {
        return Err(AppError::Download(format!(
            "Failed to download file: HTTP {}",
            response.status()
        )));
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|e| AppError::Download(e.to_string()))?;
    tokio::fs::write(dest, &bytes).await.map_err(|e| {
        AppError::Filesystem("Failed to write downloaded file".into(), e.to_string())
    })?;

    Ok(())
}

/// The newest Muse for iPhone (unsigned; signed here with the user's Apple ID).
const MUSE_IPA_URL: &str = "https://api.usemuse.space/app/download/Muse.ipa";

/// Download Muse, sign & install it, then give Muse the pairing file so it can renew
/// its own 7-day signature on the phone (Settings, Auto-refresh) without a PC.
#[tauri::command]
pub async fn install_muse_operation(
    handle: AppHandle,
    window: Window,
    device_state: State<'_, DeviceInfoMutex>,
    sideloader_state: State<'_, SideloaderMutex>,
    anisette_server: Option<String>,
) -> Result<(), AppError> {
    let op = Operation::new("install_muse".to_string(), &window);
    op.start("download")?;
    let dest = handle
        .path()
        .temp_dir()
        .map_err(|e| AppError::Filesystem("Failed to get temp dir".into(), e.to_string()))?
        .join("Muse.ipa");
    op.fail_if_err("download", download(MUSE_IPA_URL, &dest).await)?;
    op.move_on("download", "install")?;
    let device = {
        let device_guard = device_state.lock().unwrap();
        match &*device_guard {
            Some(d) => d.clone(),
            None => return op.fail("install", AppError::NoDeviceSelected),
        }
    };
    let email = op.fail_if_err(
        "install",
        SideloaderGuard::take(&sideloader_state).map(|mut g| g.get_mut().get_email().to_string()),
    )?;
    // Put the pairing file and the signing key inside Muse.app before it is signed:
    // house_arrest (writing into an app's folder) is broken on some iOS versions/betas,
    // this way Muse finds them in its own bundle on first launch.
    let signing = op.fail_if_err("install", signing_payload(&handle, &email, true, anisette_server.as_deref()))?;
    let mut extra: Vec<(&str, Vec<u8>)> = vec![("MusePairing.plist", device.pairing.clone())];
    if let Some(s) = &signing {
        extra.push((MUSE_SIGNING_FILE, s.clone()));
    }
    op.fail_if_err("install", inject_into_ipa(&dest, &extra))?;
    op.fail_if_err(
        "install",
        sideload(device_state, sideloader_state, dest.to_string_lossy().to_string()).await,
    )?;
    let _ = tokio::fs::remove_file(&dest).await;
    op.move_on("install", "pairing")?;
    // Also drop copies in Documents when the device allows it (best effort; the bundle
    // copies above are what Muse relies on).
    if let Ok(Some(info)) = get_app_info(&device.info, "Muse").await
        && let Ok(mut usbmuxd) = get_usbmuxd().await
        && let Ok(provider) = get_provider_from_connection(&device.info, &mut usbmuxd).await
    {
        if let Err(e) = place_file(device.pairing, &provider, info.bundle_id.clone(), info.path).await {
            tracing::warn!("house_arrest unavailable, Muse will use the copy in its bundle: {e:?}");
        } else if let Some(s) = signing {
            let _ = place_file(s, &provider, info.bundle_id, MUSE_SIGNING_FILE.to_string()).await;
        }
    }
    op.complete("pairing")?;
    Ok(())
}

/// Adds files to `Payload/<App>.app/` inside an (unsigned) .ipa.
fn inject_into_ipa(ipa: &std::path::Path, files: &[(&str, Vec<u8>)]) -> Result<(), AppError> {
    use std::io::Write;
    let err = |m: &str, e: String| AppError::Filesystem(m.into(), e);
    let app_dir = {
        let f = std::fs::File::open(ipa).map_err(|e| err("Failed to open Muse.ipa", e.to_string()))?;
        let z = zip::ZipArchive::new(f).map_err(|e| err("Muse.ipa is not a valid archive", e.to_string()))?;
        z.file_names()
            .find_map(|n| {
                let n = n.ok()?;
                let rest = n.strip_prefix("Payload/")?;
                let end = rest.find(".app/")?;
                Some(format!("Payload/{}.app/", &rest[..end]))
            })
            .ok_or_else(|| err("No app inside Muse.ipa", String::new()))?
    };
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(ipa)
        .map_err(|e| err("Failed to open Muse.ipa", e.to_string()))?;
    let mut z = zip::ZipWriter::new_append(f).map_err(|e| err("Failed to edit Muse.ipa", e.to_string()))?;
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in files {
        z.start_file(format!("{app_dir}{name}"), opts)
            .map_err(|e| err("Failed to edit Muse.ipa", e.to_string()))?;
        z.write_all(data).map_err(|e| err("Failed to edit Muse.ipa", e.to_string()))?;
    }
    z.finish().map_err(|e| err("Failed to edit Muse.ipa", e.to_string()))?;
    Ok(())
}

/// File in Muse's Documents with the signing identity; Muse moves it to private storage.
const MUSE_SIGNING_FILE: &str = "MuseSigning.plist";
/// Machine name the certificate is registered under (see account.rs).
const MACHINE_NAME: &str = "iloader";

/// The certificate's private key (as stored by isideload for this Apple ID) + the names
/// Muse needs to find the same certificate again. None if no key is stored.
fn signing_payload(
    handle: &AppHandle,
    email: &str,
    create: bool,
    anisette_server: Option<&str>,
) -> Result<Option<Vec<u8>>, AppError> {
    use sha2::{Digest, Sha256};
    let email = email.to_lowercase();
    let hash: String = Sha256::digest(email.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let storage = crate::secure_storage::create_sideloading_storage(handle)?;
    let key = storage
        .retrieve_data(&format!("{hash}/key"))
        .map_err(|e| AppError::Storage("Failed to read the signing key".into(), e.to_string()))?;
    let key = match key {
        Some(k) => k,
        // first install with this Apple ID: make the key now (isideload would make the same
        // kind of key during signing) so it can go into the app before it is signed
        None if create => {
            use rsa::pkcs8::EncodePrivateKey;
            let k = rsa::RsaPrivateKey::new(&mut rand::thread_rng(), 2048)
                .map_err(|e| AppError::Misc(format!("Failed to create a signing key: {e}")))?;
            let der = k
                .to_pkcs8_der()
                .map_err(|e| AppError::Misc(format!("Failed to encode the signing key: {e}")))?
                .as_bytes()
                .to_vec();
            storage
                .store_data(&format!("{hash}/key"), &der)
                .map_err(|e| AppError::Storage("Failed to store the signing key".into(), e.to_string()))?;
            der
        }
        None => return Ok(None),
    };
    let mut dict = plist::Dictionary::new();
    dict.insert("email".into(), plist::Value::String(email));
    dict.insert("machine_name".into(), plist::Value::String(MACHINE_NAME.into()));
    dict.insert("private_key".into(), plist::Value::Data(key));
    // Same login as iloader on this PC: its anisette server and its anisette identity
    // (the provisioned "machine" Apple already knows from the logins here).
    if let Some(url) = anisette_server.filter(|u| !u.is_empty()) {
        let url = if url.starts_with("http") { url.to_string() } else { format!("https://{url}") };
        dict.insert("anisette_url".into(), plist::Value::String(url));
    }
    if let Ok(Some(state)) = storage.retrieve_data(isideload::anisette::remote_v3::ANISETTE_STATE_KEY) {
        dict.insert("anisette_state".into(), plist::Value::Data(state));
    }
    let mut out = Vec::new();
    plist::Value::Dictionary(dict)
        .to_writer_xml(&mut out)
        .map_err(|e| AppError::Misc(format!("Failed to write signing file: {e}")))?;
    Ok(Some(out))
}
