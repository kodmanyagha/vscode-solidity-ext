use crate::versions::{load_release_list, platform_folder, ReleaseList, Version};
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

pub struct SolcStore {
    cache_folder: PathBuf,
    list: Mutex<Option<ReleaseList>>,
}

fn home_folder() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

pub fn default_cache_folder() -> PathBuf {
    if let Some(folder) = std::env::var_os("SOLIDITY_LSP_CACHE") {
        return PathBuf::from(folder);
    }
    if let Some(folder) = std::env::var_os("XDG_CACHE_HOME") {
        return PathBuf::from(folder).join("solidity-lsp");
    }
    home_folder().unwrap_or_default().join(".cache").join("solidity-lsp")
}

impl SolcStore {
    pub fn new(cache_folder: PathBuf) -> SolcStore {
        SolcStore { cache_folder, list: Mutex::new(None) }
    }

    pub fn cache_folder(&self) -> &Path {
        &self.cache_folder
    }

    fn own_path(&self, version: &Version) -> PathBuf {
        let name = if cfg!(windows) { format!("solc-{}.exe", version.text()) } else { format!("solc-{}", version.text()) };
        self.cache_folder.join("solc").join(name)
    }

    fn other_known_paths(&self, version: &Version) -> Vec<PathBuf> {
        let text = version.text();
        let mut paths = Vec::new();
        if let Some(home) = home_folder() {
            paths.push(home.join(".svm").join(&text).join(format!("solc-{}", text)));
            paths.push(home.join(".solcx").join(format!("solc-v{}", text)));
            paths.push(home.join(".solc-select").join("artifacts").join(format!("solc-{}", text)).join(format!("solc-{}", text)));
            for folder in [".cache/hardhat-nodejs/compilers-v2", ".cache/hardhat-nodejs/compilers"] {
                if let Some(platform) = platform_folder() {
                    paths.extend(find_by_prefix(&home.join(folder).join(platform), &format!("solc-{}-v{}+commit", platform, text)));
                }
            }
        }
        paths
    }

    pub fn find_installed(&self, version: &Version) -> Option<PathBuf> {
        let own = self.own_path(version);
        if own.is_file() {
            return Some(own);
        }
        self.other_known_paths(version).into_iter().find(|path| path.is_file())
    }

    pub fn installed_versions(&self) -> Vec<Version> {
        let mut versions = Vec::new();
        let mut look = |folder: &Path, prefix: &str| {
            let Ok(entries) = std::fs::read_dir(folder) else { return };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if let Some(rest) = name.strip_prefix(prefix) {
                    if let Some(version) = Version::parse(rest) {
                        versions.push(version);
                    }
                }
            }
        };
        look(&self.cache_folder.join("solc"), "solc-");
        if let Some(home) = home_folder() {
            look(&home.join(".solcx"), "solc-v");
            if let Ok(entries) = std::fs::read_dir(home.join(".svm")) {
                for entry in entries.flatten() {
                    if let Some(version) = Version::parse(&entry.file_name().to_string_lossy()) {
                        versions.push(version);
                    }
                }
            }
        }
        versions.sort();
        versions.dedup();
        versions
    }

    pub fn release_list(&self) -> ReleaseList {
        let mut guard = self.list.lock();
        if let Some(list) = guard.as_ref() {
            if !list.releases.is_empty() {
                return list.clone();
            }
        }
        let list = load_release_list(&self.cache_folder);
        *guard = Some(list.clone());
        list
    }

    pub fn ensure(&self, version: &Version, progress: &dyn Fn(&str)) -> Result<PathBuf, String> {
        if let Some(found) = self.find_installed(version) {
            return Ok(found);
        }
        let platform = platform_folder().ok_or("no official solc build exists for this system; set solidity.solc.path")?;
        let list = self.release_list();
        let release = list.releases.get(version).ok_or_else(|| format!("solc {} was not found in the release list", version.text()))?;
        progress(&format!("Downloading solc {}", version.text()));
        let url = format!("https://binaries.soliditylang.org/{}/{}", platform, release.file_name);
        let response = ureq::get(&url).call().map_err(|error| format!("download failed: {}", error))?;
        let mut bytes = Vec::new();
        response.into_body().into_reader().read_to_end(&mut bytes).map_err(|error| format!("download failed: {}", error))?;
        if let Some(expected) = &release.sha256 {
            let actual: String = Sha256::digest(&bytes).iter().map(|byte| format!("{:02x}", byte)).collect();
            if &actual != expected {
                return Err(format!("checksum mismatch for solc {}", version.text()));
            }
        }
        let target = self.own_path(version);
        let folder = target.parent().ok_or_else(|| format!("invalid solc path {}", target.display()))?;
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        let partial = target.with_extension("partial");
        std::fs::write(&partial, &bytes).map_err(|error| error.to_string())?;
        make_executable(&partial)?;
        std::fs::rename(&partial, &target).map_err(|error| error.to_string())?;
        Ok(target)
    }
}

fn find_by_prefix(folder: &Path, prefix: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(prefix))
        .map(|entry| entry.path())
        .collect()
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(path).map_err(|error| error.to_string())?.permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions).map_err(|error| error.to_string())
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}
