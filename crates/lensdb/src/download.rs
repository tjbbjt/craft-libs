//! The lensfun lens database, downloaded at run time when the person asks for it.
//!
//! lensfun's `data/db` (CC BY-SA 3.0, <https://github.com/lensfun/lensfun>) is data, never bundled with a Craft app
//! and never committed to its repository: an app fetches it when the person chooses to, into a folder of its own, and
//! [`crate::LensDb::load_dir`] reads it from there. The files are pinned to one lensfun commit ([`COMMIT`]) by name,
//! size and SHA-256 ([`FILES`]), so whatever mirror serves them, what arrives is exactly that commit's data or it is
//! thrown away. A new pin in a later build replaces the folder's files once ([`installed`] compares the pin).
//!
//! The transfer is the app's (it brings its own HTTPS client, [`Fetch`]); this module stages the files beside the
//! database folder, writes the marker there last, and only then puts the staged folder in place of the database folder
//! as a whole ([`fetch`]): the previous complete database stays in use until the new one is in place, and comes back
//! if the swap fails. An app reads its folder only when it has the marker ([`complete`]). One download at a time
//! holds a folder, across windows and processes (an operating-system lock beside it). Failure is a message, never a
//! panic.
//!
//! Moved from LightCraft's `lensfun_download`, which keeps its own copy of the pin until it moves to this crate.

use std::path::{Path, PathBuf};

/// The lensfun commit the files are pinned to (2026-10-08).
pub const COMMIT: &str = "43f9e001ab66c4fcdd4f400463f13b72f94b2288";
/// Where the files are fetched from by default: lensfun's repository at [`COMMIT`].
pub const DEFAULT_MIRROR: &str = "https://raw.githubusercontent.com/lensfun/lensfun/43f9e001ab66c4fcdd4f400463f13b72f94b2288/data/db";
/// The file written once every database file is in place: the pin it holds says which data the folder has.
pub const MARKER: &str = "SOURCE.txt";
/// The suffix of the folder beside the database folder where files wait until all have arrived.
const STAGING: &str = "download";
/// The suffix of the folder the previous database is moved to while the new one takes its place.
const PREVIOUS: &str = "previous";
/// The suffix of the file that says a download into the folder is under way.
const LOCK: &str = "lock";

/// A pinned file: name, size in bytes, SHA-256.
pub type Pin = (&'static str, u64, &'static str);

/// The database files at [`COMMIT`]: name, size in bytes, SHA-256.
pub const FILES: &[Pin] = &[
    ("6x6.xml", 29550, "ca13c2756b32d728675372695c072517a0e38af5eff2ecd3e17599dee7fc58b3"),
    ("actioncams.xml", 17188, "79a5da0322574b95690464444c9d9ba1da0e1f827da44fd6bff120a0ec10e4b4"),
    ("compact-canon.xml", 247046, "bae47e4b3a0f8852641038ae2dcca5b28ed7965e65ca795fd676f9de857c4670"),
    ("compact-casio.xml", 6889, "ab35433879c4574ef8f97cd4e3d114d7ff8db4e7279da9d502fc9e911b51ee27"),
    ("compact-fujifilm.xml", 67954, "58af9ebef2410c428ae2c5d01003d2247330d47d918823e63522b4d897a997d1"),
    ("compact-kodak.xml", 2091, "377018ccd74f58e966b37a11e5a8689be4268153bebece9f1f2a0dbfa8234845"),
    ("compact-konica-minolta.xml", 13349, "832a7473951ab625e10c48af6cf60f89b57280016d45729e2584cf9e41ad3cc7"),
    ("compact-leica.xml", 9113, "8e4676679377576dc19e7900ce86fc69b0248ea1d4538aa22ee1ee09431a3be3"),
    ("compact-nikon.xml", 40003, "5393bdb8223e13d21b85818e96571e97c035470b49b0452dfcedc2e1ff512d3b"),
    ("compact-olympus.xml", 34454, "7637d469ad54a02ebce9492a9aa9424a2ff1ec07b0398158076f762fdc08389b"),
    ("compact-panasonic.xml", 70621, "f191fc2a5d49fb50c06f4c399ee8c1a83a05f93a0efaecd352ec5c1479b8e60b"),
    ("compact-pentax.xml", 6689, "596fae3edaadcf2d90ae930fc1bec42597ca0b2bd11842e686e1b915f3736390"),
    ("compact-ricoh.xml", 18424, "46df96ebc367d5170cb6b7dfc3742093f0ad946264518fc5488573ba052f29d7"),
    ("compact-samsung.xml", 13875, "36e3a778046d56385c387d48474cd32a89a5da94d99e640b5ce716ce747f898d"),
    ("compact-sigma.xml", 2395, "0ddc265e3e580da05dcd4664d1b9c2464838d74dd02519c826520950c8f1759e"),
    ("compact-sony.xml", 126229, "be146388b4f6f7bf0d73394e20386ce6ccef3559ab39f1268ba3c14aaef03207"),
    ("contax.xml", 1696, "5eba12e6fd4913470afb6fe25fee47a263084b6cec830297273909872f47669a"),
    ("generic.xml", 5416, "cd572d4110981546b2c4cd296c2ff16755b30063fa136d8b06ad2ca13ab4c59f"),
    ("mil-canon.xml", 247994, "2de8e9467a6af6f83cc9da834d3d3b94d1aaf54519f60c68ac6bc02780a77516"),
    ("mil-fujifilm.xml", 210586, "64586336153b948fe2325f6c46679149a4e3c114a70bee4bd1de88721cb4de72"),
    ("mil-hasselblad.xml", 1048, "13e1fa55d36c2ed7d22964c21ce6c21d887bfe4506e840e425da1ce4157c3756"),
    ("mil-leica.xml", 11663, "c691037e2e0743388473c2a0545e340462c412b7e3b57e451f4f9c89dde2388a"),
    ("mil-nikon.xml", 178941, "dcae5ec2e505411a7f00b6b8dd03825e55620403b558b156be15e9ddfbeaf159"),
    ("mil-olympus.xml", 147123, "989a3d88ef07a286efc2755df214792fdf71d60366932a1b369a77ad39cf2abb"),
    ("mil-panasonic.xml", 299264, "eb5f01f33e65721f3900786d5970c7e220dd042aaa56968be33c009a358ff3c5"),
    ("mil-pentax.xml", 1385, "675a94f52794868ad9f1d79e17b7128783c34b3db23e9eac346c5963812a16e5"),
    ("mil-samsung.xml", 13007, "10130e9e125e0882a16fd3033cfed0175e9c14cb7d35e630cdb94736f27e5dc3"),
    ("mil-samyang.xml", 25990, "ae3bf262f12facdc6f81b837cf6d36fdde2a930d2bfb0918d5abaa47fcfea3ab"),
    ("mil-sigma.xml", 126080, "5f39b232efba5c208e5a98d8afe92cb2eee879213322d47827fcc6f0dc3a06f9"),
    ("mil-sony.xml", 274541, "f9f7e5d7461ac58f76eb55dcc5b211f2e9a451402ddb4a9ecb12d1e4dc04f2b8"),
    ("mil-tamron.xml", 106950, "2f0c9c4dfb9b0419ba0fac2e618bc251c2e71e068b6e09a23d7994b0ff62db0a"),
    ("mil-tokina.xml", 1014, "addb27bd82b0d729644b9da1342f92401f63cc5945309ed17f38f4b7af1649e3"),
    ("mil-zeiss.xml", 19171, "ef8a238904fc9ea6fdb6171863dfd70cd94814af19ecd8c31ee000ca1864589d"),
    ("misc.xml", 176039, "2000a347d9dc37d908ea5b56c760de5b2b4ab475857959ae2e901c31339b01bb"),
    ("om-system.xml", 35344, "a53a627e6ba79fbabb0fa7552ce2b6e56e206425d2eaf0e8ccdb6b8c40c20755"),
    ("rf-leica.xml", 6712, "f93636e1980ad308d1873cc3ac078cdc77c0d529d777cd45c5c8d0e4781981e3"),
    ("slr-canon.xml", 780353, "5244e6df8f2522f829c57e2073313ce31a624e9ed9605310fe43613b9d588c99"),
    ("slr-hasselblad.xml", 642, "97602c467699904bf101179ea2fa24f05f3e1879250498a6ba306cd95a3b7a6b"),
    ("slr-konica-minolta.xml", 47170, "5639ca94f121f609247c2c120b65830b3ef7784db6ecfa7e8eb3d29ff5046c1b"),
    ("slr-leica.xml", 432, "c5e74cb511712e99ed60a066e85c842fea58f693c5039c3819485619f5293d0e"),
    ("slr-nikon.xml", 550157, "5e591e8b1032203cce4c822f1da3d49524a78e7d71c594ea5a4533f2e57aacdf"),
    ("slr-olympus.xml", 116602, "f7693b6779edd8ed10d7dc23113669255bfa4987cea7db0e843f7f5f2bbbe615"),
    ("slr-panasonic.xml", 419, "cd79acb49d9ce5f2a4cecc572b3e117f03da380bed2dcbfd52327192d8ce2381"),
    ("slr-pentax.xml", 209552, "2fba773e41a1cfb70f0c85efdab6d78944bf80ddf89bc2035ef6db39da352f29"),
    ("slr-ricoh.xml", 2869, "c835798136a53535fdf4f81312ac9aad0ea3de3ef732c183d8cc4d2f432011d9"),
    ("slr-samsung.xml", 1110, "dc0a29e424ff96e4316ddeb76126fa6f6c73a8836905a3e1f56f0c493826148f"),
    ("slr-samyang.xml", 16811, "fb1585bea91f5f59e1fae8811dd76c92252ee5d52e3647df2aff4695048443b5"),
    ("slr-schneider.xml", 5890, "de607cfe4ba6e7debc61e282ce39b72825c07601572e14af2bc9108ba67faf81"),
    ("slr-sigma.xml", 444640, "f55f41c144fbb72e3c51d2dfef40e918930d37db1b4150bd02bd746406c036d2"),
    ("slr-soligor.xml", 573, "1aba0aab19bce87ea86175b6551cb5306a512eb54be1698b89991b86008f6a04"),
    ("slr-sony.xml", 88865, "e5ca7f532afe23ff380bf2f9e5458f687bed603355d73a254d85c4e692942fdc"),
    ("slr-tamron.xml", 201992, "c62090789cebe6bbb663111c6e97beeb1111852bb735088e29cf8782df4bab45"),
    ("slr-tokina.xml", 91977, "b1213eda81a613bc3976340398c6b8ce8b7dc29423476fc565d5f8e5cf612ecf"),
    ("slr-ussr.xml", 19024, "1fd6acc8a8f40373379bea2899ffd96fc34b22d9b044d0474dabd4c89af44efb"),
    ("slr-vivitar.xml", 2157, "c5c67e3fe38e8fa19044acadc7730047690435f66aac563f55ffe04997a88111"),
    ("slr-zeiss.xml", 14957, "49aa211a41fd5fe391d26af5fa65bdf9428d60863ffff15d3916fa1c520dc101"),
];

/// The app's transfer: fetch `url` into `dest`, checking its size and SHA-256, reporting the bytes of this file done
/// so far through `progress`. An error says why, for the person.
pub trait Fetch {
    /// Fetches one file.
    fn fetch(&self, url: &str, dest: &Path, size: u64, sha256: &str, progress: &mut dyn FnMut(u64)) -> Result<(), String>;
}

/// The bytes of the whole database.
pub fn download_size() -> u64 {
    FILES.iter().map(|f| f.1).fold(0u64, u64::saturating_add)
}

/// The folder holds the pinned data: [`MARKER`] names [`COMMIT`] and every pinned file is there at its pinned size.
pub fn installed(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join(MARKER)).is_ok_and(|s| s.contains(COMMIT))
        && FILES.iter().all(|(name, size, _)| std::fs::metadata(dir.join(name)).is_ok_and(|m| m.is_file() && m.len() == *size))
}

/// The folder holds a whole database, of this pin or an older one: its [`MARKER`], written last, is there.
pub fn complete(dir: &Path) -> bool {
    dir.join(MARKER).is_file()
}

/// `dir` with `suffix` added to its name: a folder beside it (`lensfun` → `lensfun.download`).
fn beside(dir: &Path, suffix: &str) -> PathBuf {
    let mut name = dir.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(format!(".{suffix}"));
    dir.with_file_name(name)
}

/// Held while one download uses a folder's staging and previous folders: an exclusive operating-system lock on a file
/// beside the folder, let go when the file closes (on drop, or however the process ends).
struct DirLock {
    file: std::fs::File,
}

impl Drop for DirLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

impl DirLock {
    fn take(dir: &Path) -> Result<DirLock, String> {
        let path = beside(dir, LOCK);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
        }
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|e| format!("could not create {}: {e}", path.display()))?;
        match file.try_lock() {
            Ok(()) => Ok(DirLock { file }),
            Err(std::fs::TryLockError::WouldBlock) => Err("the lens database is already downloading (in another window)".into()),
            Err(std::fs::TryLockError::Error(e)) => Err(format!("could not lock {}: {e}", path.display())),
        }
    }
}

/// Puts back the previous database when a swap was interrupted between its two moves (the app quit): `dir` is
/// missing and the previous folder is whole. Skipped while a download holds the folder.
pub fn recover(dir: &Path) {
    if dir.exists() || !complete(&beside(dir, PREVIOUS)) {
        return;
    }
    if let Ok(_lock) = DirLock::take(dir) {
        recover_locked(dir);
    }
}

fn recover_locked(dir: &Path) {
    if !dir.exists() && complete(&beside(dir, PREVIOUS)) {
        let _ = std::fs::rename(beside(dir, PREVIOUS), dir);
    }
}

/// Downloads the pinned database into `dir` from the first of `mirrors` that serves every file whole, through the
/// app's `fetch`, reporting bytes done of [`download_size`] through `progress`; then puts it in place of whatever
/// `dir` held. Returns how many files it holds.
pub fn fetch(dir: &Path, mirrors: &[&str], fetch: &dyn Fetch, progress: &mut dyn FnMut(u64, u64)) -> Result<usize, String> {
    let _lock = DirLock::take(dir)?;
    recover_locked(dir);
    let staging = beside(dir, STAGING);
    std::fs::create_dir_all(&staging).map_err(|e| format!("could not create {}: {e}", staging.display()))?;
    let total = download_size();
    let mut done = 0u64;
    for (name, size, sha) in FILES {
        let dest = staging.join(name);
        let mut errors = Vec::new();
        let mut fetched = false;
        for mirror in mirrors {
            let url = format!("{}/{name}", mirror.trim_end_matches('/'));
            let base = done;
            match fetch.fetch(&url, &dest, *size, sha, &mut |bytes| progress((base + bytes.min(*size)).min(total), total)) {
                Ok(()) => {
                    fetched = true;
                    break;
                }
                Err(e) => errors.push(e),
            }
        }
        if !fetched {
            let detail: String = errors.join("; ").chars().take(300).collect();
            return Err(format!("could not download the lens database ({detail}): check the internet connection and try again"));
        }
        done += size;
        progress(done.min(total), total);
    }
    remove_stale(&staging)?;
    let readme = format!(
        "lensfun lens database (data/db), commit {COMMIT}\nfrom https://github.com/lensfun/lensfun.\nLicence: Creative Commons Attribution-ShareAlike 3.0 (https://creativecommons.org/licenses/by-sa/3.0/), by the lensfun contributors.\nData only, read at run time; not part of the app.\n"
    );
    std::fs::write(staging.join(MARKER), readme).map_err(|e| format!("could not write {}: {e}", staging.join(MARKER).display()))?;
    publish(&staging, dir)?;
    Ok(FILES.len())
}

/// Replaces the database folder `dir` with the complete `staged` one: the old folder moved aside, the staged one in
/// its place, the old one removed. When the second move fails the old folder is put back.
fn publish(staged: &Path, dir: &Path) -> Result<(), String> {
    let previous = beside(dir, PREVIOUS);
    let had = dir.exists();
    if had && previous.exists() {
        std::fs::remove_dir_all(&previous).map_err(|e| format!("could not remove {}: {e}", previous.display()))?;
    }
    if had {
        std::fs::rename(dir, &previous).map_err(|e| format!("could not move the old lens database aside ({}): {e}", dir.display()))?;
    }
    if let Err(e) = std::fs::rename(staged, dir) {
        if had {
            let _ = std::fs::rename(&previous, dir);
        }
        return Err(format!("could not move the new lens database into {}: {e}", dir.display()));
    }
    if previous.exists() {
        let _ = std::fs::remove_dir_all(&previous);
    }
    Ok(())
}

/// Removes the XML files in `dir` that are not pinned (a resumed older attempt's).
fn remove_stale(dir: &Path) -> Result<(), String> {
    let listing = |e: std::io::Error| format!("could not list the lens database folder {}: {e}", dir.display());
    for entry in std::fs::read_dir(dir).map_err(listing)? {
        let entry = entry.map_err(listing)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let xml = Path::new(&*name).extension().is_some_and(|e| e.eq_ignore_ascii_case("xml"));
        if xml && entry.path().is_file() && !FILES.iter().any(|(pinned, _, _)| *pinned == name) {
            std::fs::remove_file(entry.path()).map_err(|e| format!("could not remove the old lens database file {name}: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A transfer that writes each file's name, or fails for one mirror.
    struct Fake {
        broken: &'static str,
    }

    impl Fetch for Fake {
        fn fetch(&self, url: &str, dest: &Path, size: u64, _: &str, progress: &mut dyn FnMut(u64)) -> Result<(), String> {
            if url.starts_with(self.broken) {
                return Err("not served".into());
            }
            std::fs::write(dest, vec![b' '; size as usize]).map_err(|e| e.to_string())?;
            progress(size);
            Ok(())
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("craft-lensdb-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// A download from a broken mirror falls to the next, ends with the pinned files and the marker in place of
    /// what the folder held, and reports all the bytes; a second download while one holds the folder is refused.
    #[test]
    fn a_download_replaces_the_folder_whole() {
        let dir = scratch("whole");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.xml"), "old").unwrap();
        let mut last = (0, 0);
        let n = fetch(&dir, &["https://broken.example", "https://mirror.example"], &Fake { broken: "https://broken" }, &mut |d, t| last = (d, t))
            .unwrap();
        assert_eq!(n, FILES.len());
        assert!(installed(&dir) && complete(&dir));
        assert!(!dir.join("old.xml").exists(), "the old folder went whole");
        assert_eq!(last, (download_size(), download_size()));
        let held = DirLock::take(&dir).unwrap();
        assert!(fetch(&dir, &["https://mirror.example"], &Fake { broken: "-" }, &mut |_, _| {}).is_err());
        drop(held);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_file(beside(&dir, LOCK));
    }

    /// No mirror serving a file leaves the folder as it was.
    #[test]
    fn a_failed_download_leaves_the_folder() {
        let dir = scratch("failed");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(MARKER), "older").unwrap();
        assert!(fetch(&dir, &["https://broken.example"], &Fake { broken: "https://broken" }, &mut |_, _| {}).is_err());
        assert!(complete(&dir), "the database in use stays");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(beside(&dir, STAGING));
        let _ = std::fs::remove_file(beside(&dir, LOCK));
    }
}
