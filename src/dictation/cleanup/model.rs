//! Pinned schema-3 model downloads and atomic folder installation.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use color_eyre::eyre::{Result, bail, eyre};
use fs2::FileExt;

use super::archive::{self, Limits};

/// One pinned model archive.
#[derive(Clone, Debug)]
pub(super) struct Artifact {
    /// The `anomalyco/hex` release that carries the archive.
    pub(super) tag: &'static str,
    pub(super) asset: &'static str,
    pub(super) bytes: u64,
    pub(super) sha256: &'static str,
    /// The one folder the archive holds.
    pub(super) root: &'static str,
    /// What the package and the compiled model are called here.
    pub(super) name: &'static str,
    /// Direct archive URL when the model is not on the upstream Hex release.
    pub(super) direct_url: Option<&'static str>,
}

/// The v3.1 tagger on macOS: INT8 Core ML package + BPE tokenizer + runtime.json.
#[cfg(any(target_os = "macos", test))]
pub(super) const TAGGER_V3_MACOS: Artifact = Artifact {
    tag: "model-cleanup-tagger-3",
    asset: "HexCleanupTagger-3-macos.zip",
    bytes: 30_444_561,
    sha256: "7fe0c6d2d0330ad0ed7ceaf82c518cef4c04b12b28dfd12490a7dca9cdc1f603",
    root: "cleanup-v3",
    name: "HexCleanupTagger-3-macos",
    direct_url: None,
};

/// The v3.1 tagger on Windows and Linux: INT8 ONNX + BPE tokenizer + runtime.json.
#[cfg(any(not(target_os = "macos"), test))]
pub(super) const TAGGER_V3_ONNX: Artifact = Artifact {
    tag: "model-cleanup-tagger-3",
    asset: "HexCleanupTagger-3-onnx.zip",
    bytes: 26_975_342,
    sha256: "e8e468e3e36b45a0c62f6aab136a49ecb0de451e43690f02bffe5303140c42ce",
    root: "cleanup-v3",
    name: "HexCleanupTagger-3-onnx",
    direct_url: None,
};

/// The Spanish/Rioplatense tagger on macOS: a schema-4 INT8 Core ML package,
/// BPE tokenizer, and runtime.json, published on Hugging Face.
#[cfg(any(target_os = "macos", test))]
pub(super) const TAGGER_ES_MACOS: Artifact = Artifact {
    tag: "argenhex-cleanup-es",
    asset: "argenhex-cleanup-es-macos.zip",
    bytes: 65_125_676,
    sha256: "b39dcddfe238eca743c0629fa0eba75cc95962022b30fdd47f1f9523c9ebf755",
    root: "cleanup-es",
    name: "ArgenHex-Cleanup-ES-macos",
    direct_url: Some(
        "https://huggingface.co/ram4dev/argenhex-cleanup-es/resolve/main/coreml/argenhex-cleanup-es-macos.zip",
    ),
};

/// The Spanish/Rioplatense tagger on Windows and Linux: an INT8 ONNX export,
/// BPE tokenizer, and runtime.json, published on Hugging Face.
#[cfg(any(not(target_os = "macos"), test))]
pub(super) const TAGGER_ES_ONNX: Artifact = Artifact {
    tag: "argenhex-cleanup-es",
    asset: "argenhex-cleanup-es-onnx.zip",
    bytes: 60_656_494,
    sha256: "0ba0ded6fe3fb08fa7a43c544f8da8d93adccc622c530dd83d91956318af1c92",
    root: "cleanup-es",
    name: "ArgenHex-Cleanup-ES-onnx",
    direct_url: Some(
        "https://huggingface.co/ram4dev/argenhex-cleanup-es/resolve/main/onnx/argenhex-cleanup-es-onnx.zip",
    ),
};

/// The package unpacks to 28.5 MB in seven entries; anything far from that
/// is not this model.
const LIMITS: Limits = Limits {
    entries: 64,
    bytes: 64 << 20,
};

/// The Spanish package unpacks to about 90 MiB in a few dozen entries.
const LIMITS_ES: Limits = Limits {
    entries: 32,
    bytes: 200 << 20,
};

impl Artifact {
    pub(super) fn url(&self) -> String {
        self.direct_url.map(str::to_owned).unwrap_or_else(|| {
            format!(
                "https://github.com/anomalyco/hex/releases/download/{}/{}",
                self.tag, self.asset
            )
        })
    }

    fn partial(&self, folder: &Path) -> PathBuf {
        folder.join(format!("{}.partial", self.asset))
    }
}

/// Whether the file at `archive` is the pinned one, byte for byte.
fn verify(artifact: &Artifact, archive: &Path) -> Result<()> {
    let length = fs::metadata(archive)?.len();
    if length != artifact.bytes {
        bail!(
            "downloaded {length} bytes for the cleanup model, expected {}",
            artifact.bytes
        );
    }
    if crate::transcription::models::sha256_hex(archive, None)? != artifact.sha256 {
        bail!("checksum mismatch for the cleanup model");
    }
    Ok(())
}

fn remove_dir(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(eyre!(
            "could not clear {}: {error}",
            path.file_name().unwrap_or_default().to_string_lossy()
        )),
        _ => Ok(()),
    }
}

/// Downloads the archive into `partial` over Hex's own HTTPS, resuming what
/// an earlier try left there and cancelling cleanly if Hex is quitting.
#[cfg(not(test))]
pub(super) fn fetch(artifact: &Artifact, partial: &Path) -> Result<()> {
    use crate::desktop::process_exit::quitting;
    use std::sync::atomic::{AtomicBool, Ordering};
    let canceled = AtomicBool::new(quitting());
    crate::net::download(
        &crate::net::Download {
            url: &artifact.url(),
            user_agent: &format!("hex/{}", crate::VERSION),
            size: Some(artifact.bytes),
            canceled: Some(&canceled),
        },
        partial,
        |_| {
            if quitting() {
                canceled.store(true, Ordering::Relaxed);
            }
        },
    )
}

pub(super) fn pin_matches(folder: &Path, artifact: &Artifact) -> bool {
    fs::read_to_string(folder.join(".pin")).is_ok_and(|pin| pin == artifact.sha256)
}

/// Installs a v3 model archive (`cleanup-v3/`) into `models_dir/cleanup-v3`
/// unless `is_ready` already sees an installed folder there.
pub(super) fn install_folder(
    artifact: &Artifact,
    models_dir: &Path,
    is_ready: impl Fn(&Path) -> bool,
    fetch_archive: impl FnOnce(&Path) -> Result<()>,
) -> Result<PathBuf> {
    fs::create_dir_all(models_dir)?;
    let lock = File::create(models_dir.join(format!(".{}.install.lock", artifact.root)))?;
    lock.lock_exclusive()?;
    let target = models_dir.join(artifact.root);
    if pin_matches(&target, artifact) && is_ready(&target) {
        return Ok(target);
    }
    let partial = artifact.partial(models_dir);
    if fs::metadata(&partial).is_ok_and(|metadata| metadata.len() > artifact.bytes) {
        fs::remove_file(&partial)?;
    }
    fetch_archive(&partial)?;
    if let Err(error) = verify(artifact, &partial) {
        let _ = fs::remove_file(&partial);
        return Err(error);
    }
    let staging = models_dir.join(format!(".{}.unpacking", artifact.name));
    remove_dir(&staging)?;
    fs::create_dir_all(&staging)?;
    let limits = if artifact.root == "cleanup-es" {
        LIMITS_ES
    } else {
        LIMITS
    };
    let unpacked = archive::unpack(&partial, &staging, artifact.root, limits).and_then(|()| {
        let extracted = staging.join(artifact.root);
        fs::write(extracted.join(".pin"), artifact.sha256)?;
        if !is_ready(&extracted) {
            bail!("the cleanup model bundle is invalid");
        }
        remove_dir(&target)?;
        Ok(fs::rename(staging.join(artifact.root), &target)?)
    });
    let _ = remove_dir(&staging);
    let _ = fs::remove_file(&partial);
    unpacked?;
    crate::durable::sync_directory(models_dir)?;
    Ok(target)
}

/// Runs one model install in the background, with a one-minute offline cooldown.
#[cfg(not(test))]
fn start_install_with(
    artifact: &'static Artifact,
    installing: &'static std::sync::atomic::AtomicBool,
    last_failure: &'static std::sync::Mutex<Option<std::time::Instant>>,
    is_ready: fn(&Path) -> bool,
    warm: fn(),
) {
    use crate::desktop::process_exit::quitting;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    const RETRY_COOLDOWN: Duration = Duration::from_secs(60);

    if quitting()
        || last_failure
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|at| at.elapsed() < RETRY_COOLDOWN)
        || installing.swap(true, Ordering::AcqRel)
    {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("hex-cleanup-model".into())
        .spawn(move || {
            let started = Instant::now();
            let installed = crate::transcription::models::models_dir().and_then(|models_dir| {
                let folder = install_folder(artifact, &models_dir, is_ready, |partial| {
                    fetch(artifact, partial)
                })?;
                #[cfg(target_os = "macos")]
                super::v2::precompile_macos(&folder).map_err(|skip| eyre!(skip.reason()))?;
                Ok(folder)
            });
            installing.store(false, Ordering::Release);
            match installed {
                Ok(_) => {
                    *last_failure.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    tracing::info!(
                        elapsed_ms = started.elapsed().as_millis() as u64,
                        model = artifact.name,
                        "the cleanup model is installed"
                    );
                    warm();
                }
                Err(error) if !quitting() => {
                    *last_failure.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
                    tracing::debug!(%error, model = artifact.name, "could not install the cleanup model");
                }
                Err(_) => {}
            }
        });
    if spawned.is_err() {
        installing.store(false, Ordering::Release);
    }
}

/// Starts installing Cleanup Tagger v3.1 in the background unless an install is
/// already running or failed within the last minute (offline cooldown).
#[cfg(not(test))]
pub(super) fn start_install() {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;

    static INSTALLING: AtomicBool = AtomicBool::new(false);
    static LAST_FAILURE: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    #[cfg(target_os = "macos")]
    let artifact = &TAGGER_V3_MACOS;
    #[cfg(not(target_os = "macos"))]
    let artifact = &TAGGER_V3_ONNX;
    start_install_with(
        artifact,
        &INSTALLING,
        &LAST_FAILURE,
        super::v2::is_installed,
        super::v2::warm,
    );
}

/// Starts installing the Spanish/Rioplatense tagger in the background: the
/// Core ML package on macOS and the ONNX export on Windows and Linux.
#[cfg(not(test))]
pub(super) fn start_install_es() {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;

    static INSTALLING: AtomicBool = AtomicBool::new(false);
    static LAST_FAILURE: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    #[cfg(target_os = "macos")]
    let artifact = &TAGGER_ES_MACOS;
    #[cfg(not(target_os = "macos"))]
    let artifact = &TAGGER_ES_ONNX;
    start_install_with(
        artifact,
        &INSTALLING,
        &LAST_FAILURE,
        super::v2::is_es_installed,
        super::v2::warm_es,
    );
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::super::archive::tests::{Scratch, archive, file};
    use super::*;

    #[test]
    fn v3_folder_installs_once_and_resumes_cleanly_when_offline() {
        let zip = archive(&[
            file("cleanup-v3/tokenizer.json", b"{}"),
            file("cleanup-v3/runtime.json", b"{}"),
            file("cleanup-v3/cleanup_tagger_v3.int8.onnx", &[9; 2048]),
        ]);
        let digest: String = Sha256::digest(&zip)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let artifact = Artifact {
            tag: "model-cleanup-tagger-3",
            asset: "HexCleanupTagger-3-onnx.zip",
            bytes: zip.len() as u64,
            sha256: Box::leak(digest.into_boxed_str()),
            root: "cleanup-v3",
            name: "HexCleanupTagger-3-onnx",
            direct_url: None,
        };
        let ready = |dir: &Path| {
            dir.join("tokenizer.json").is_file()
                && dir.join("cleanup_tagger_v3.int8.onnx").is_file()
        };
        let scratch = Scratch::new("v3-install");
        let legacy = scratch.0.join("cleanup-v2");
        fs::create_dir(&legacy).unwrap();
        fs::write(legacy.join("runtime.json"), b"legacy").unwrap();

        // Offline failure keeps partial and leaves cleanup-v3 absent.
        let err = install_folder(&artifact, &scratch.0, ready, |partial| {
            fs::write(partial, &zip[..64])?;
            bail!("offline")
        })
        .unwrap_err();
        assert_eq!(err.to_string(), "offline");
        assert!(!ready(&scratch.0.join("cleanup-v3")));

        // Next attempt finishes and unpacks atomically.
        let folder = install_folder(&artifact, &scratch.0, ready, |partial| {
            assert_eq!(fs::read(partial)?.len(), 64);
            Ok(fs::write(partial, &zip)?)
        })
        .unwrap();
        assert!(ready(&folder));
        assert!(pin_matches(&folder, &artifact));
        assert_eq!(folder, scratch.0.join("cleanup-v3"));
        assert_eq!(fs::read(legacy.join("runtime.json")).unwrap(), b"legacy");
        assert_eq!(
            install_folder(&artifact, &scratch.0, ready, |_| panic!(
                "refetched installed model"
            ))
            .unwrap(),
            folder
        );
        // A stale receipt forces a fresh verified install even if all filenames exist.
        fs::write(folder.join(".pin"), "old-pin").unwrap();
        let fetched = std::cell::Cell::new(false);
        install_folder(&artifact, &scratch.0, ready, |partial| {
            fetched.set(true);
            Ok(fs::write(partial, &zip)?)
        })
        .unwrap();
        assert!(fetched.get());
        assert!(pin_matches(&folder, &artifact));
        assert_eq!(
            TAGGER_V3_MACOS.url(),
            "https://github.com/anomalyco/hex/releases/download/model-cleanup-tagger-3/HexCleanupTagger-3-macos.zip"
        );
        assert_eq!(
            TAGGER_V3_ONNX.url(),
            "https://github.com/anomalyco/hex/releases/download/model-cleanup-tagger-3/HexCleanupTagger-3-onnx.zip"
        );
        assert_eq!(
            TAGGER_ES_MACOS.url(),
            "https://huggingface.co/ram4dev/argenhex-cleanup-es/resolve/main/coreml/argenhex-cleanup-es-macos.zip"
        );
        assert_eq!(
            TAGGER_ES_ONNX.url(),
            "https://huggingface.co/ram4dev/argenhex-cleanup-es/resolve/main/onnx/argenhex-cleanup-es-onnx.zip"
        );
    }

    #[test]
    fn spanish_folder_installs_from_a_direct_url_artifact() {
        let zip = archive(&[
            file(
                "cleanup-es/runtime.json",
                br#"{"schema_version":4,"max_seq_len":512,"labels":["KEEP","FILLER","RESTART","CUE"]}"#,
            ),
            file("cleanup-es/tokenizer.json", b"{}"),
            file(
                "cleanup-es/CleanupTaggerES.mlpackage/Manifest.json",
                b"{}",
            ),
        ]);
        let digest: String = Sha256::digest(&zip)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let artifact = Artifact {
            tag: "argenhex-cleanup-es",
            asset: "argenhex-cleanup-es-macos.zip",
            bytes: zip.len() as u64,
            sha256: Box::leak(digest.into_boxed_str()),
            root: "cleanup-es",
            name: "ArgenHex-Cleanup-ES-macos",
            direct_url: Some(
                "https://huggingface.co/ram4dev/argenhex-cleanup-es/resolve/main/coreml/argenhex-cleanup-es-macos.zip",
            ),
        };
        let scratch = Scratch::new("es-install");
        let folder = install_folder(
            &artifact,
            &scratch.0,
            super::super::v2::is_es_installed,
            |partial| Ok(fs::write(partial, &zip)?),
        )
        .unwrap();
        assert_eq!(folder, scratch.0.join("cleanup-es"));
        assert!(super::super::v2::is_es_installed(&folder));
        assert!(pin_matches(&folder, &artifact));
    }
}
