//! Project, author and license facts. Shown in the About view (Backups tab) and by `broom about`.
//!
//! One source of truth for the developer biography, the third-party credits, the license texts
//! and the version output. Nothing here uses the network.

pub const NAME: &str = "Broom";
pub const AUTHOR: &str = "Philipp Paulik";
pub const HANDLE: &str = "@philppplik";
pub const GITHUB: &str = "https://github.com/philppplik";
pub const REPO: &str = "https://github.com/philppplik/broom";
pub const LICENSE: &str = "MIT";
pub const DESCRIPTION: &str =
    "Clean junk, free up memory, uninstall, tweak and diagnose your PC from one terminal UI. Windows, macOS and Linux.";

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

/// One credit entry. `role` is one of [`ROLES`].
pub struct Credit {
    pub name: &'static str,
    pub author: &'static str,
    pub license: &'static str,
    pub url: &'static str,
    pub role: &'static str,
    pub what: &'static str,
}

pub const ROLES: [&str; 3] = ["embedded", "approach", "inspired"];

/// Heading used for a role group in the TUI and CLI output.
pub fn role_title(role: &str) -> &'static str {
    match role {
        "embedded" => "Data embedded (MIT, unmodified):",
        "approach" => "Approach followed (permissive licenses, own implementation - no code copied):",
        _ => "Ideas that inspired independently written features (no code copied - GPL / CC-BY-SA):",
    }
}

pub const CREDITS: &[Credit] = &[
    Credit {
        name: "winutil",
        author: "Chris Titus Tech / CT Tech Group LLC",
        license: "MIT",
        url: "https://github.com/ChrisTitusTech/winutil",
        role: "embedded",
        what: "tweaks.json, feature.json, appx.json, dns.json and preset.json are embedded verbatim and interpreted natively.",
    },
    Credit {
        name: "Bulk Crap Uninstaller",
        author: "Marcin Szeniak",
        license: "Apache-2.0",
        url: "https://github.com/BCUninstaller/Bulk-Crap-Uninstaller",
        role: "approach",
        what: "Quiet-uninstall detection per installer type and the leftover scan with confidence levels follow BCU's approach.",
    },
    Credit {
        name: "Prune",
        author: "jimman0I",
        license: "MIT",
        url: "https://github.com/jimman0I/prune",
        role: "approach",
        what: "Quarantine-before-delete for leftovers, honest measured sizes.",
    },
    Credit {
        name: "Optimizer",
        author: "hellzerg",
        license: "GPL-3.0",
        url: "https://github.com/hellzerg/optimizer",
        role: "inspired",
        what: "Service, privacy and performance tweak categories.",
    },
    Credit {
        name: "Sparkle",
        author: "thedogecraft",
        license: "GPL-3.0",
        url: "https://github.com/thedogecraft/sparkle",
        role: "inspired",
        what: "Find-fastest-DNS, GPU-aware tweaks, repair utilities.",
    },
    Credit {
        name: "ReviOS Playbook",
        author: "Revision",
        license: "CC-BY-SA-4.0",
        url: "https://github.com/meetrevision/playbook",
        role: "inspired",
        what: "Privacy & debloat philosophy.",
    },
    Credit {
        name: "Slate Desktop",
        author: "QuiteAFancyEmerald",
        license: "GPL-3.0",
        url: "https://github.com/QuiteAFancyEmerald/Slate-Desktop-for-Windows-11",
        role: "inspired",
        what: "Performance & shell tweak ideas.",
    },
    Credit {
        name: "MangoDisk",
        author: "harry0703",
        license: "GPL-3.0",
        url: "https://github.com/harry0703/MangoDisk",
        role: "inspired",
        what: "Project build artifacts, AI caches, startup management, system maintenance, memory cleanup.",
    },
];

/// Direct Rust dependencies and their licenses.
pub const CRATES: [(&str, &str); 11] = [
    ("ratatui", "MIT"),
    ("crossterm", "MIT"),
    ("clap", "MIT OR Apache-2.0"),
    ("anyhow", "MIT OR Apache-2.0"),
    ("serde", "MIT OR Apache-2.0"),
    ("serde_json", "MIT OR Apache-2.0"),
    ("chrono", "MIT OR Apache-2.0"),
    ("rayon", "MIT OR Apache-2.0"),
    ("sysinfo", "MIT"),
    ("winreg", "MIT"),
    ("windows-sys", "MIT OR Apache-2.0"),
];

/// The full MIT license text of Broom.
pub const MIT_TEXT: &str = "MIT License

Copyright (c) 2026 Philipp Paulik

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the \"Software\"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
";

/// Structured facts for `broom about --json`.
pub fn info() -> serde_json::Value {
    let third_party: Vec<serde_json::Value> = CREDITS
        .iter()
        .map(|c| {
            serde_json::json!({
                "name": c.name,
                "author": c.author,
                "license": c.license,
                "url": c.url,
                "role": c.role,
                "what": c.what,
            })
        })
        .collect();
    let crates: Vec<serde_json::Value> =
        CRATES.iter().map(|(name, license)| serde_json::json!({ "name": name, "license": license })).collect();
    serde_json::json!({
        "name": NAME,
        "version": crate::util::VERSION,
        "description": DESCRIPTION,
        "license": LICENSE,
        "repository": REPO,
        "platform": {
            "os": crate::util::os_name(),
            "arch": crate::util::native_arch(),
        },
        "author": {
            "name": AUTHOR,
            "handle": HANDLE,
            "github": GITHUB,
            "education": EDUCATION,
            "approach": APPROACH,
            "public_repositories": "60+",
        },
        "third_party": third_party,
        "crates": crates,
    })
}

/// Plain text for `broom about`.
pub fn text() -> String {
    let mut s = format!(
        "{NAME} {} · {LICENSE} · {REPO}\n\nAbout\n  {DESCRIPTION}\n  Platform: {} · {}\n",
        crate::util::VERSION,
        crate::util::sys::os_pretty(),
        crate::util::native_arch()
    );
    s.push_str(&format!("\nDeveloper\n  {AUTHOR} ({HANDLE}) · {GITHUB}\n"));
    s.push_str("\nEducation & work\n");
    for l in EDUCATION {
        s.push_str(&format!("  - {l}\n"));
    }
    s.push_str("\nHow I work\n");
    for l in APPROACH {
        s.push_str(&format!("  - {l}\n"));
    }
    s.push_str("\nThird-party\n");
    for role in ROLES {
        s.push_str(&format!("  {}\n", role_title(role)));
        for c in CREDITS.iter().filter(|c| c.role == role) {
            s.push_str(&format!("    {} by {} · {} · {}\n      {}\n", c.name, c.author, c.license, c.url, c.what));
        }
        s.push('\n');
    }
    let crates: Vec<String> = CRATES.iter().map(|(n, l)| format!("{n} ({l})")).collect();
    s.push_str(&format!("\nDirect Rust crates\n  {}\n", crates.join(", ")));
    s.push_str(&format!("\nLicense ({LICENSE})\n"));
    for line in MIT_TEXT.lines() {
        s.push_str(&format!("  {line}\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_contains_author_project_and_licenses() {
        let v = info();
        assert_eq!(v["name"], NAME);
        assert_eq!(v["description"], DESCRIPTION);
        assert_eq!(v["license"], LICENSE);
        assert_eq!(v["repository"], REPO);
        assert_eq!(v["version"], crate::util::VERSION);
        assert_eq!(v["platform"]["os"], crate::util::os_name());
        assert_eq!(v["author"]["name"], AUTHOR);
        assert_eq!(v["author"]["handle"], HANDLE);
        assert_eq!(v["author"]["github"], GITHUB);
        assert_eq!(v["author"]["public_repositories"], "60+");
        assert_eq!(v["author"]["education"].as_array().map(|a| a.len()), Some(EDUCATION.len()));
        assert_eq!(v["author"]["approach"].as_array().map(|a| a.len()), Some(APPROACH.len()));
        let tp = v["third_party"].as_array().expect("third_party list");
        assert_eq!(tp.len(), CREDITS.len());
        assert!(tp.iter().any(|c| c["name"] == "winutil" && c["role"] == "embedded"));
        assert_eq!(v["crates"].as_array().map(|a| a.len()), Some(CRATES.len()));
    }

    #[test]
    fn text_lists_every_bio_line_and_credit() {
        let t = text();
        assert!(t.contains(AUTHOR) && t.contains(HANDLE) && t.contains(REPO));
        assert!(t.contains(crate::util::VERSION));
        assert!(t.contains("License (MIT)"));
        for l in EDUCATION.iter().chain(APPROACH.iter()) {
            assert!(t.contains(l), "missing line: {l}");
        }
        for c in CREDITS {
            assert!(t.contains(c.name), "missing credit: {}", c.name);
            assert!(t.contains(c.license), "missing license: {}", c.license);
            assert!(t.contains(c.url), "missing url: {}", c.url);
        }
        for (name, license) in CRATES {
            assert!(t.contains(&format!("{name} ({license})")), "missing crate line: {name}");
        }
        assert!(t.contains("Permission is hereby granted"), "MIT text missing");
    }

    #[test]
    fn mit_text_matches_license_file() {
        let file = include_str!("../LICENSE").replace("\r\n", "\n");
        assert_eq!(MIT_TEXT.trim_end(), file.trim_end());
    }
}
