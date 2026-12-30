//! Portable tweak profiles: export a selection to JSON and apply it on another machine.
//!
//! The file contains only tweak ids and names - no machine data. Importing checks every id
//! against the catalog of the current OS; unknown ids are reported, never guessed.

use super::{catalog, journal};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const KIND: &str = "broom-tweak-profile";
pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ProfileEntry {
    pub id: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub kind: String,
    pub format: u32,
    pub broom: String,
    pub exported_at: String,
    pub tweaks: Vec<ProfileEntry>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resolved {
    pub known: Vec<String>,
    pub unknown: Vec<String>,
}

/// Build a profile from ids (names are filled from the catalog when known).
pub fn build(ids: &[String]) -> Profile {
    let all = catalog();
    let mut seen = Vec::new();
    let mut tweaks = Vec::new();
    for id in ids {
        let key = id.trim();
        if key.is_empty() || seen.iter().any(|s: &String| s.eq_ignore_ascii_case(key)) {
            continue;
        }
        seen.push(key.to_string());
        let name = all.iter().find(|t| t.id.eq_ignore_ascii_case(key)).map(|t| t.name.clone()).unwrap_or_else(|| key.to_string());
        tweaks.push(ProfileEntry { id: key.to_string(), name });
    }
    Profile {
        kind: KIND.to_string(),
        format: FORMAT,
        broom: crate::util::VERSION.to_string(),
        exported_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        tweaks,
    }
}

/// The tweaks currently listed in the journal, in journal order.
pub fn from_journal() -> Profile {
    let entries = journal();
    let ids: Vec<String> = entries.iter().map(|e| e.id.clone()).collect();
    let mut p = build(&ids);
    // keep the display names recorded in the journal when the catalog no longer has them
    for t in p.tweaks.iter_mut() {
        if let Some(j) = entries.iter().find(|j| j.id.eq_ignore_ascii_case(&t.id)) {
            t.name = j.name.clone();
        }
    }
    p
}

/// Parse and validate a profile file. Rejects foreign JSON and unknown formats.
pub fn parse(text: &str) -> Result<Profile, String> {
    let mut p: Profile = serde_json::from_str(text).map_err(|e| format!("not a Broom tweak profile: {e}"))?;
    if p.kind != KIND {
        return Err(format!("not a Broom tweak profile (kind is '{}')", p.kind));
    }
    if p.format != FORMAT {
        return Err(format!("unsupported profile format {} (this Broom reads format {FORMAT})", p.format));
    }
    let mut seen = Vec::new();
    p.tweaks.retain(|e| {
        let id = e.id.trim();
        if id.is_empty() || seen.iter().any(|s: &String| s.eq_ignore_ascii_case(id)) {
            false
        } else {
            seen.push(id.to_string());
            true
        }
    });
    if p.tweaks.is_empty() {
        return Err("the profile contains no tweaks".into());
    }
    Ok(p)
}

/// Split the profile into ids this machine knows and ids it does not.
pub fn resolve(profile: &Profile) -> Resolved {
    let all = catalog();
    let mut r = Resolved::default();
    for e in &profile.tweaks {
        match all.iter().find(|t| t.id.eq_ignore_ascii_case(&e.id)) {
            Some(t) => r.known.push(t.id.clone()),
            None => r.unknown.push(e.id.clone()),
        }
    }
    r
}

pub fn load(path: &Path) -> Result<Profile, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    parse(&text)
}

pub fn save(profile: &Profile, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(profile).map_err(|e| e.to_string())?;
    std::fs::write(path, json + "\n").map_err(|e| format!("could not write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_parse_roundtrip_dedupes() {
        let p = build(&["a".into(), "A".into(), " b ".into(), "".into()]);
        assert_eq!(p.kind, KIND);
        assert_eq!(p.tweaks.len(), 2);
        assert_eq!(p.tweaks[0].id, "a");
        assert_eq!(p.tweaks[1].id, "b");
        let text = serde_json::to_string_pretty(&p).unwrap();
        assert_eq!(parse(&text).unwrap(), p);
    }

    #[test]
    fn parse_rejects_foreign_or_damaged_files() {
        assert!(parse("{}").is_err());
        assert!(parse("not json").is_err());
        let mut p = build(&["x".into()]);
        p.kind = "something-else".into();
        assert!(parse(&serde_json::to_string(&p).unwrap()).is_err());
        let mut p = build(&["x".into()]);
        p.format = 99;
        assert!(parse(&serde_json::to_string(&p).unwrap()).is_err());
        let mut p = build(&["x".into()]);
        p.tweaks.clear();
        assert!(parse(&serde_json::to_string(&p).unwrap()).is_err());
    }

    #[test]
    fn resolve_separates_known_and_unknown_ids() {
        let all = catalog();
        let known = all.first().expect("this OS has a tweak catalog").id.clone();
        let p = build(&[known.clone(), "definitely-not-a-tweak".into()]);
        let r = resolve(&p);
        assert_eq!(r.known, vec![known]);
        assert_eq!(r.unknown, vec!["definitely-not-a-tweak".to_string()]);
    }

    #[test]
    fn save_and_load_file() {
        let base = std::env::temp_dir().join(format!("broom-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let path = base.join("nested").join("profile.json");
        let p = build(&["tweak-one".into(), "tweak-two".into()]);
        save(&p, &path).unwrap();
        assert_eq!(load(&path).unwrap(), p);
        let _ = std::fs::remove_dir_all(&base);
    }
}
