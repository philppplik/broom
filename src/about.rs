//! Project and author facts. Shown in the About view (Backups tab) and by `broom about`.

pub const AUTHOR: &str = "Philipp Paulik";
pub const HANDLE: &str = "@philppplik";
pub const GITHUB: &str = "https://github.com/philppplik";
pub const REPO: &str = "https://github.com/philppplik/broom";

/// Ausbildung & Beruf.
pub const EDUCATION: &[&str] = &[
    "Abitur 2024, then one year of social work at a primary school in Neunkirchen-Seelscheid.",
    "Since August 2025: apprenticeship as Mediengestalter Digital & Print with a focus on crossmediale Gestaltung at YES Investmedia GmbH in Bonn, accompanied by the Heinrich-Hertz-Europakolleg.",
];

/// Arbeitsweise.
pub const APPROACH: &[&str] = &[
    "Connects classic UI/UX and media design with software development and applied AI.",
    "More than 60 public repositories on GitHub (@philppplik), almost all under the MIT licence, built on the idea of making missing everyday tools small and lean.",
];

/// Structured facts for `broom about --json`.
pub fn info() -> serde_json::Value {
    serde_json::json!({
        "name": "Broom",
        "version": crate::util::VERSION,
        "license": "MIT",
        "repository": REPO,
        "author": {
            "name": AUTHOR,
            "handle": HANDLE,
            "github": GITHUB,
            "education": EDUCATION,
            "approach": APPROACH,
            "public_repositories": "60+",
        }
    })
}

/// Plain text for `broom about`.
pub fn text() -> String {
    let mut s = format!("Broom {} · MIT · {REPO}\n\nDeveloper\n  {AUTHOR} ({HANDLE}) · {GITHUB}\n", crate::util::VERSION);
    s.push_str("\nEducation & work\n");
    for l in EDUCATION {
        s.push_str(&format!("  - {l}\n"));
    }
    s.push_str("\nHow I work\n");
    for l in APPROACH {
        s.push_str(&format!("  - {l}\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_contains_author_and_repositories() {
        let v = info();
        assert_eq!(v["author"]["name"], AUTHOR);
        assert_eq!(v["author"]["handle"], HANDLE);
        assert_eq!(v["author"]["github"], GITHUB);
        assert_eq!(v["author"]["public_repositories"], "60+");
        assert_eq!(v["author"]["education"].as_array().map(|a| a.len()), Some(EDUCATION.len()));
        assert_eq!(v["author"]["approach"].as_array().map(|a| a.len()), Some(APPROACH.len()));
        assert_eq!(v["version"], crate::util::VERSION);
    }

    #[test]
    fn text_lists_every_bio_line() {
        let t = text();
        assert!(t.contains(AUTHOR) && t.contains(HANDLE) && t.contains(REPO));
        for l in EDUCATION.iter().chain(APPROACH.iter()) {
            assert!(t.contains(l), "missing line: {l}");
        }
    }
}
