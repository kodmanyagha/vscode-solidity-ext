use super::version::Version;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Deserialize)]
struct BuildEntry {
    path: String,
    version: String,
    sha256: Option<String>,
    prerelease: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct ListFile {
    builds: Vec<BuildEntry>,
}

#[derive(Debug, Clone)]
pub struct Release {
    pub version: Version,
    pub file_name: String,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ReleaseList {
    pub releases: BTreeMap<Version, Release>,
}

pub fn platform_folder() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("linux-amd64"),
        ("macos", _) => Some("macosx-amd64"),
        ("windows", "x86_64") => Some("windows-amd64"),
        _ => None,
    }
}

fn parse_list(text: &str) -> Option<ReleaseList> {
    let file: ListFile = serde_json::from_str(text).ok()?;
    let mut list = ReleaseList::default();
    for entry in file.builds {
        if entry.prerelease.is_some() {
            continue;
        }
        let Some(version) = Version::parse(&entry.version) else { continue };
        list.releases.insert(
            version,
            Release {
                version,
                file_name: entry.path,
                sha256: entry.sha256.map(|value| value.trim_start_matches("0x").to_string()),
            },
        );
    }
    Some(list)
}

fn is_fresh(path: &Path) -> bool {
    let Ok(modified) = std::fs::metadata(path).and_then(|data| data.modified()) else { return false };
    SystemTime::now().duration_since(modified).map(|age| age < Duration::from_secs(24 * 3600)).unwrap_or(false)
}

pub fn load_release_list(cache_folder: &Path) -> ReleaseList {
    let Some(platform) = platform_folder() else { return ReleaseList::default() };
    let cache_file = cache_folder.join(format!("list-{}.json", platform));
    if is_fresh(&cache_file) {
        if let Some(list) = std::fs::read_to_string(&cache_file).ok().and_then(|text| parse_list(&text)) {
            return list;
        }
    }
    let url = format!("https://binaries.soliditylang.org/{}/list.json", platform);
    let downloaded = ureq::get(&url).call().ok().and_then(|response| response.into_body().read_to_string().ok());
    if let Some(text) = downloaded {
        if let Some(list) = parse_list(&text) {
            let _ = std::fs::create_dir_all(cache_folder);
            let _ = std::fs::write(&cache_file, text);
            return list;
        }
    }
    std::fs::read_to_string(&cache_file).ok().and_then(|text| parse_list(&text)).unwrap_or_default()
}
