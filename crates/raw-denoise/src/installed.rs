//! The denoise models installed in a folder: each in a subfolder named by its id, holding `model.onnx` and the
//! `denoise-model.json` that describes it (with the same id). Anything else in the folder is passed over, and a
//! manifest that is too large or malformed is skipped, never trusted.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use crate::manifest::{DenoiserManifest, MAX_MANIFEST_BYTES, parse};

/// A model found in the folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    /// What the model is and takes.
    pub manifest: DenoiserManifest,
    /// Its network.
    pub onnx: PathBuf,
}

/// The models installed in `dir`, by id; none for a folder that isn't there.
pub fn installed(dir: &Path) -> Vec<Installed> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Installed> = entries
        .flatten()
        .filter_map(|entry| {
            let folder = entry.path();
            let name = folder.file_name()?.to_str()?.to_owned();
            let onnx = folder.join("model.onnx");
            if name == crate::builtin::ID || !crate::licence::valid_id(&name) || !folder.is_dir() || !onnx.is_file() {
                return None;
            }
            let manifest = read_capped(&folder.join("denoise-model.json")).and_then(|bytes| parse(&bytes).ok())?;
            (manifest.id == name).then_some(Installed { manifest, onnx })
        })
        .collect();
    out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    out
}

/// The file at `path`, when it is no larger than a manifest may be.
fn read_capped(path: &Path) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_MANIFEST_BYTES as u64 + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= MAX_MANIFEST_BYTES).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model folder named by its manifest's id is found; one whose name differs, or with no network, is not.
    #[test]
    fn only_a_complete_model_named_by_its_id_is_found() {
        let dir = std::env::temp_dir().join(format!("craft-denoise-installed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let manifest = crate::known::all().into_iter().next().map(|k| k.manifest);
        let Some(manifest) = manifest else { return };
        let json = serde_json::to_vec(&manifest).unwrap();
        for (folder, network) in [(manifest.id.as_str(), true), ("other-name", true), ("no-network", false)] {
            let at = dir.join(folder);
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(at.join("denoise-model.json"), &json).unwrap();
            if network {
                std::fs::write(at.join("model.onnx"), b"").unwrap();
            }
        }
        let found = installed(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(found.iter().map(|i| i.manifest.id.clone()).collect::<Vec<_>>(), vec![manifest.id.clone()]);
    }
}
