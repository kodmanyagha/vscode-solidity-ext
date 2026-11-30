use crate::store::SolcStore;
use crate::versions::{Requirement, Version};

pub fn choose_version(settings_versions: &[String], pragmas: &[String], store: &SolcStore) -> Result<Version, String> {
    let pragma_requirements: Vec<Requirement> = pragmas.iter().filter_map(|text| Requirement::parse(text)).collect();
    let satisfies_pragmas = |version: &Version| pragma_requirements.iter().all(|item| item.matches(version));
    let mut pinned: Vec<Version> = Vec::new();
    let mut ranges: Vec<Requirement> = Vec::new();
    for text in settings_versions {
        let is_exact = text.trim().trim_start_matches('v').split('.').count() == 3 && !text.contains(['x', '^', '~', '>', '<', '|', '*', ' ']);
        if is_exact {
            if let Some(version) = Version::parse(text) {
                pinned.push(version);
                continue;
            }
        }
        if let Some(requirement) = Requirement::parse(text) {
            ranges.push(requirement);
        }
    }
    pinned.sort();
    if let Some(latest) = pinned.last() {
        let matching = pinned.iter().rev().find(|version| satisfies_pragmas(version));
        return Ok(*matching.unwrap_or(latest));
    }
    let mut available: Vec<Version> = store.release_list().releases.keys().copied().collect();
    available.extend(store.installed_versions());
    available.sort();
    available.dedup();
    let wanted = available
        .iter()
        .rev()
        .find(|version| satisfies_pragmas(version) && ranges.iter().all(|item| item.matches(version)));
    match wanted {
        Some(version) => Ok(*version),
        None => Err(format!("no solc version satisfies {}", pragmas.join(" and "))),
    }
}
