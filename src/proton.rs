//! Linux Proton / Wine auto-detection and custom runner resolution.
//!
//! Scans standard Steam, Flatpak Steam, `libraryfolders.vdf`, `compatibilitytools.d`
//! (GE-Proton), Lutris, Heroic, Bottles, and system Wine installations, and also
//! supports user-supplied custom Proton/Wine directories or executable paths.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunnerKind {
    Proton,
    Wine,
}

impl RunnerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proton => "Proton",
            Self::Wine => "Wine",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunnerSource {
    Steam,
    CompatTools,
    Lutris,
    Heroic,
    Bottles,
    System,
    Custom,
}

impl RunnerSource {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::CompatTools => "GE / CompatTool",
            Self::Lutris => "Lutris",
            Self::Heroic => "Heroic",
            Self::Bottles => "Bottles",
            Self::System => "System",
            Self::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunnerEntry {
    pub name: String,
    pub kind: RunnerKind,
    pub source: RunnerSource,
    /// Path to the `proton` script or `wine`/`wine64` executable.
    pub path: String,
}

impl RunnerEntry {
    pub fn display_label(&self) -> String {
        format!("[{}] {} ({})", self.source.badge(), self.name, self.kind.as_str())
    }
}

/// Auto-detects all installed Proton and Wine runners on Linux, then appends any
/// user-configured custom runners (deduplicated by resolved path).
pub fn detect_runners(custom_paths: &[String]) -> Vec<RunnerEntry> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let mut push_unique = |entry: RunnerEntry| {
        let key = fs::canonicalize(&entry.path)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| entry.path.clone());
        if seen.insert(key) {
            out.push(entry);
        }
    };

    if let Some(home) = home_dir() {
        // 1. Steam compatibilitytools.d (GE-Proton, Proton-TKG, CachyOS, etc.)
        for dir in [
            home.join(".local/share/Steam/compatibilitytools.d"),
            home.join(".steam/root/compatibilitytools.d"),
            home.join(".steam/steam/compatibilitytools.d"),
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/compatibilitytools.d"),
            PathBuf::from("/usr/share/steam/compatibilitytools.d"),
        ] {
            for e in scan_runner_parent_dir(&dir, RunnerSource::CompatTools) {
                push_unique(e);
            }
        }

        // 2. Steam official Proton installs (including extra libraries from libraryfolders.vdf)
        let steam_roots = [
            home.join(".local/share/Steam"),
            home.join(".steam/steam"),
            home.join(".steam/root"),
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        ];
        let mut library_roots: Vec<PathBuf> = Vec::new();
        for root in &steam_roots {
            if root.exists() {
                library_roots.push(root.clone());
                let vdf = root.join("steamapps/libraryfolders.vdf");
                if let Ok(content) = fs::read_to_string(&vdf) {
                    for lib in parse_steam_library_folders(&content) {
                        library_roots.push(PathBuf::from(lib));
                    }
                }
            }
        }
        for lib in library_roots {
            let common = lib.join("steamapps/common");
            for e in scan_steam_common_protons(&common) {
                push_unique(e);
            }
        }

        // 3. Lutris / Heroic / Bottles runners
        for (dir, src) in [
            (home.join(".local/share/lutris/runners/wine"), RunnerSource::Lutris),
            (home.join(".config/heroic/tools/proton"), RunnerSource::Heroic),
            (home.join(".config/heroic/tools/wine"), RunnerSource::Heroic),
            (
                home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/tools/proton"),
                RunnerSource::Heroic,
            ),
            (
                home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/tools/wine"),
                RunnerSource::Heroic,
            ),
            (home.join(".local/share/bottles/runners"), RunnerSource::Bottles),
        ] {
            for e in scan_runner_parent_dir(&dir, src) {
                push_unique(e);
            }
        }
    }

    // 4. System Wine binaries
    for bin in [
        "/usr/bin/wine",
        "/usr/bin/wine64",
        "/usr/local/bin/wine",
        "/opt/wine-staging/bin/wine",
        "/opt/wine-devel/bin/wine",
        "/opt/wine-stable/bin/wine",
    ] {
        let p = Path::new(bin);
        if p.is_file() {
            let ver = query_wine_version(p).unwrap_or_else(|| {
                p.file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("wine")
                    .to_owned()
            });
            push_unique(RunnerEntry {
                name: format!("System Wine ({ver})"),
                kind: RunnerKind::Wine,
                source: RunnerSource::System,
                path: bin.to_owned(),
            });
        }
    }

    // 5. User-added custom Proton/Wine runners
    for raw in custom_paths {
        if let Ok(entry) = resolve_custom_runner(raw) {
            push_unique(entry);
        }
    }

    // Sort newest/GE-Proton first while keeping Custom entries visible
    out.sort_by(|a, b| {
        let rank = |s: RunnerSource| match s {
            RunnerSource::Custom => 0,
            RunnerSource::CompatTools => 1,
            RunnerSource::Steam => 2,
            RunnerSource::Heroic => 3,
            RunnerSource::Lutris => 4,
            RunnerSource::Bottles => 5,
            RunnerSource::System => 6,
        };
        rank(a.source)
            .cmp(&rank(b.source))
            .then_with(|| b.name.cmp(&a.name))
    });

    out
}

/// Validates and resolves a user-supplied custom Proton or Wine path.
///
/// Accepts either:
/// - A runner directory (e.g. `/home/user/GE-Proton9-20`, `/opt/wine-staging`), auto-detecting
///   `proton`, `files/bin/wine`, `bin/wine`, or `bin/wine64` inside it.
/// - A direct executable path (e.g. `/path/to/proton` or `/usr/bin/wine`).
pub fn resolve_custom_runner(input: &str) -> Result<RunnerEntry, String> {
    let trimmed = input.trim().trim_matches('"').trim_matches('\'');
    if trimmed.is_empty() {
        return Err("Enter a Proton/Wine directory or executable path.".into());
    }
    let expanded = expand_tilde(trimmed);
    let path = Path::new(&expanded);
    if !path.exists() {
        return Err(format!("Path does not exist: {}", path.display()));
    }

    if path.is_dir() {
        let dir_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Custom Runner")
            .to_owned();
        if let Some((kind, exe)) = find_runner_binary_in_dir(path) {
            return Ok(RunnerEntry {
                name: dir_name,
                kind,
                source: RunnerSource::Custom,
                path: exe.to_string_lossy().into_owned(),
            });
        }
        return Err(format!(
            "No 'proton' script or 'bin/wine' binary found inside {}",
            path.display()
        ));
    }

    if path.is_file() {
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("wine");
        let is_proton = fname.eq_ignore_ascii_case("proton");
        let label = if is_proton {
            path.parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .unwrap_or("Custom Proton")
                .to_owned()
        } else {
            let parent = path
                .parent()
                .and_then(|p| p.parent())
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str());
            match parent {
                Some(p) if !p.is_empty() && p != "usr" && p != "local" => format!("{p} ({fname})"),
                _ => fname.to_owned(),
            }
        };
        return Ok(RunnerEntry {
            name: label,
            kind: if is_proton {
                RunnerKind::Proton
            } else {
                RunnerKind::Wine
            },
            source: RunnerSource::Custom,
            path: path.to_string_lossy().into_owned(),
        });
    }

    Err(format!("Invalid runner path: {}", path.display()))
}

/// Detects `STEAM_COMPAT_CLIENT_INSTALL_PATH` for Proton launches.
pub fn detect_steam_root() -> String {
    if let Some(home) = home_dir() {
        for cand in [
            home.join(".local/share/Steam"),
            home.join(".steam/steam"),
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        ] {
            if cand.exists() {
                return cand.to_string_lossy().into_owned();
            }
        }
    }
    "/usr/share/steam".to_owned()
}

fn find_runner_binary_in_dir(dir: &Path) -> Option<(RunnerKind, PathBuf)> {
    let proton = dir.join("proton");
    if proton.is_file() {
        return Some((RunnerKind::Proton, proton));
    }
    for rel in ["files/bin/wine", "bin/wine", "bin/wine64", "files/bin/wine64"] {
        let cand = dir.join(rel);
        if cand.is_file() {
            return Some((RunnerKind::Wine, cand));
        }
    }
    None
}

fn scan_runner_parent_dir(parent: &Path, source: RunnerSource) -> Vec<RunnerEntry> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(parent) else {
        return out;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some((kind, exe)) = find_runner_binary_in_dir(&p) {
            out.push(RunnerEntry {
                name,
                kind,
                source,
                path: exe.to_string_lossy().into_owned(),
            });
        }
    }
    out
}

fn scan_steam_common_protons(common_dir: &Path) -> Vec<RunnerEntry> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(common_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.to_ascii_lowercase().contains("proton") {
            continue;
        }
        let proton_bin = p.join("proton");
        if proton_bin.is_file() {
            out.push(RunnerEntry {
                name,
                kind: RunnerKind::Proton,
                source: RunnerSource::Steam,
                path: proton_bin.to_string_lossy().into_owned(),
            });
        }
    }
    out
}

/// Parses `"path" "/some/steam/library"` entries from Steam's `libraryfolders.vdf`.
pub fn parse_steam_library_folders(vdf: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in vdf.lines() {
        let trimmed = line.trim();
        let mut parts = trimmed.split('"').filter(|s| !s.trim().is_empty());
        if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
            if k.eq_ignore_ascii_case("path") && !v.is_empty() {
                out.push(v.replace("\\\\", "\\"));
            }
        }
    }
    out
}

fn query_wine_version(bin: &Path) -> Option<String> {
    let out = Command::new(bin).arg("--version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if text.is_empty() { None } else { Some(text) }
}

fn home_dir() -> Option<PathBuf> {
    std::env::var("HOME").ok().filter(|s| !s.is_empty()).map(PathBuf::from)
}

fn expand_tilde(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = home_dir() {
            return home.join(rest).to_string_lossy().into_owned();
        }
    }
    path.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steam_library_folders_vdf() {
        let vdf = r#"
"libraryfolders"
{
    "0"
    {
        "path"      "/home/deck/.local/share/Steam"
    }
    "1"
    {
        "path"      "/run/media/mmcblk0p1/SteamLibrary"
    }
}
"#;
        let libs = parse_steam_library_folders(vdf);
        assert_eq!(libs.len(), 2);
        assert_eq!(libs[0], "/home/deck/.local/share/Steam");
        assert_eq!(libs[1], "/run/media/mmcblk0p1/SteamLibrary");
    }

    #[test]
    fn resolves_custom_proton_and_wine_directories() {
        let base = std::env::temp_dir().join(format!(
            "idac_proton_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let proton_dir = base.join("GE-Proton9-20");
        let wine_dir = base.join("wine-tkg/bin");
        fs::create_dir_all(&proton_dir).unwrap();
        fs::create_dir_all(&wine_dir).unwrap();
        fs::write(proton_dir.join("proton"), "#!/bin/sh\n").unwrap();
        fs::write(wine_dir.join("wine"), "#!/bin/sh\n").unwrap();

        let p = resolve_custom_runner(proton_dir.to_str().unwrap()).unwrap();
        assert_eq!(p.kind, RunnerKind::Proton);
        assert_eq!(p.name, "GE-Proton9-20");
        assert!(p.path.ends_with("proton"));

        let w = resolve_custom_runner(base.join("wine-tkg").to_str().unwrap()).unwrap();
        assert_eq!(w.kind, RunnerKind::Wine);
        assert_eq!(w.name, "wine-tkg");
        assert!(w.path.ends_with("wine"));

        let _ = fs::remove_dir_all(&base);
    }
}
