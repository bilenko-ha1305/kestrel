//! Starter files for a new repository: .gitignore per stack, README, LICENSE; and creating it.

use std::path::PathBuf;

/// Always ignored: OS and editor files.
const COMMON: &str = "# OS\n.DS_Store\nThumbs.db\nDesktop.ini\n\n# Editors\n.idea/\n.vscode/\n*.swp\n*~\n\n# Environment\n.env\n.env.local\n";

/// (name, .gitignore lines).
pub const STACKS: [(&str, &str); 12] = [
    ("Rust", "/target\n"),
    ("Node", "node_modules/\ndist/\nbuild/\ncoverage/\n.next/\n.nuxt/\n*.log\nnpm-debug.log*\nyarn-debug.log*\nyarn-error.log*\n.pnpm-store/\n"),
    ("Python", "__pycache__/\n*.py[cod]\n*.egg-info/\n.eggs/\nbuild/\ndist/\n.venv/\nvenv/\n.pytest_cache/\n.mypy_cache/\n.ruff_cache/\n.coverage\nhtmlcov/\n.ipynb_checkpoints/\n"),
    ("Go", "/bin/\n*.exe\n*.test\n*.out\nvendor/\n"),
    ("Java", "target/\nbuild/\n.gradle/\nout/\n*.class\n*.jar\n*.war\n*.log\n"),
    ("Kotlin / Android", ".gradle/\nbuild/\nlocal.properties\ncaptures/\n.externalNativeBuild/\n.cxx/\n*.apk\n*.aab\n*.keystore\n"),
    (".NET", "bin/\nobj/\n*.user\n*.suo\n.vs/\nTestResults/\n*.nupkg\n"),
    ("Swift / Xcode", "xcuserdata/\nDerivedData/\n*.xcuserstate\n.build/\n.swiftpm/\nPods/\nCarthage/Build/\n"),
    ("C / C++", "build/\ncmake-build-*/\nCMakeCache.txt\nCMakeFiles/\n*.o\n*.obj\n*.a\n*.lib\n*.so\n*.dylib\n*.dll\n*.exe\n"),
    ("Ruby", "/.bundle/\n/vendor/bundle\n/log/*\n/tmp/*\n/coverage/\n*.gem\n"),
    ("PHP", "/vendor/\n.phpunit.result.cache\n"),
    ("Flutter / Dart", ".dart_tool/\n.packages\nbuild/\n.flutter-plugins\n.flutter-plugins-dependencies\n"),
];

/// (SPDX id, label). GPL-3.0 is fetched when used; the others ship with the app.
pub const LICENSES: [(&str, &str); 7] = [
    ("", "No license"),
    ("MIT", "MIT"),
    ("Apache-2.0", "Apache 2.0"),
    ("GPL-3.0", "GNU GPL v3"),
    ("BSD-3-Clause", "BSD 3-Clause"),
    ("MPL-2.0", "Mozilla Public 2.0"),
    ("Unlicense", "The Unlicense"),
];

/// Bundled license text with `[year]` / `[fullname]` filled in; None for unknown ids and GPL-3.0.
pub fn license(id: &str, year: i32, holder: &str) -> Option<String> {
    let text = match id {
        "MIT" => include_str!("../assets/licenses/MIT.txt"),
        "Apache-2.0" => include_str!("../assets/licenses/Apache-2.0.txt"),
        "BSD-3-Clause" => include_str!("../assets/licenses/BSD-3-Clause.txt"),
        "MPL-2.0" => include_str!("../assets/licenses/MPL-2.0.txt"),
        "Unlicense" => include_str!("../assets/licenses/Unlicense.txt"),
        _ => return None,
    };
    // Apache's appendix placeholder stays: it's an instruction for per-file notices.
    let text = if id == "Apache-2.0" { text.to_string() } else { text.replace("[year]", &year.to_string()).replace("[fullname]", holder) };
    Some(text)
}

pub fn gitignore(stacks: &[&str]) -> String {
    let mut out = COMMON.to_string();
    for (name, lines) in STACKS.iter().filter(|(n, _)| stacks.contains(n)) {
        out += &format!("\n# {name}\n{lines}");
    }
    out
}

pub fn readme(name: &str, description: &str, license_label: Option<&str>) -> String {
    let mut out = format!("# {name}\n");
    if !description.trim().is_empty() {
        out += &format!("\n{}\n", description.trim());
    }
    if let Some(l) = license_label {
        out += &format!("\n## License\n\n{l}. See [LICENSE](LICENSE).\n");
    }
    out
}

pub struct NewRepo {
    pub parent: PathBuf,
    pub name: String,
    pub description: String,
    pub stacks: Vec<&'static str>,
    pub readme: bool,
    /// SPDX id from `LICENSES`, empty for none.
    pub license: String,
    /// Text for licenses that aren't bundled (GPL-3.0), fetched by the caller.
    pub license_text: Option<String>,
    pub holder: String,
    pub year: i32,
}

/// Creates `parent/name` with the starter files, `git init -b main` and an initial commit.
/// Refuses a folder that already exists, so nothing is overwritten.
pub fn create(r: &NewRepo) -> Result<PathBuf, String> {
    let dir = r.parent.join(r.name.trim());
    if dir.exists() {
        return Err(format!("{} already exists", dir.display()));
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let write = |file: &str, text: &str| std::fs::write(dir.join(file), text).map_err(|e| format!("Could not write {file}: {e}"));
    write(".gitignore", &gitignore(&r.stacks))?;
    let label = LICENSES.iter().find(|(id, _)| !id.is_empty() && *id == r.license).map(|(_, l)| *l);
    if label.is_some() {
        let text = r.license_text.clone().or_else(|| license(&r.license, r.year, &r.holder)).ok_or("License text unavailable")?;
        write("LICENSE", &text)?;
    }
    if r.readme {
        write("README.md", &readme(r.name.trim(), &r.description, label))?;
    }
    crate::git::run(&dir, &["init", "-q", "-b", "main"])?;
    crate::git::run(&dir, &["add", "-A"])?;
    crate::git::run(&dir, &["commit", "-q", "-m", "Initial commit"])?;
    Ok(dir)
}

/// A folder / repository name: letters, digits, '.', '-', '_' (what GitHub and GitLab accept).
pub fn valid_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty() && n != "." && n != ".." && n.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// Current year from the system clock (UTC).
pub fn this_year() -> i32 {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) as i64;
    // Civil-from-days (Howard Hinnant), year only.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    (yoe + era * 400 + i64::from(mp >= 10)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gitignore_has_common_lines_and_picked_stacks_only() {
        let g = gitignore(&["Rust", "Node"]);
        assert!(g.contains(".DS_Store") && g.contains("/target") && g.contains("node_modules/"));
        assert!(!g.contains("__pycache__"));
    }

    #[test]
    fn licenses_fill_year_and_holder() {
        let mit = license("MIT", 2026, "Ann Lee").unwrap();
        assert!(mit.contains("Copyright (c) 2026 Ann Lee") && !mit.contains("[year]"));
        let bsd = license("BSD-3-Clause", 2026, "Ann Lee").unwrap();
        assert!(bsd.contains("Copyright (c) 2026, Ann Lee"));
        assert!(license("Apache-2.0", 2026, "x").unwrap().contains("Apache License"));
        assert!(license("GPL-3.0", 2026, "x").is_none());
    }

    #[test]
    fn names_are_validated() {
        assert!(valid_name("my-app_2.0"));
        assert!(!valid_name("my app") && !valid_name("../x") && !valid_name("") && !valid_name(".."));
    }

    #[test]
    fn year_is_plausible() {
        assert!((2024..2200).contains(&this_year()));
    }

    #[test]
    fn create_writes_files_and_commits() {
        let parent = std::env::temp_dir().join(format!("kestrel-create-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&parent);
        std::fs::create_dir_all(&parent).unwrap();
        let r = NewRepo {
            parent: parent.clone(),
            name: "demo".into(),
            description: "A demo.".into(),
            stacks: vec!["Python"],
            readme: true,
            license: "MIT".into(),
            license_text: None,
            holder: "Ann".into(),
            year: 2026,
        };
        // The commit needs an identity even on machines without a global git config.
        crate::git::set_profile_env(vec![
            ("GIT_AUTHOR_NAME".into(), "t".into()),
            ("GIT_AUTHOR_EMAIL".into(), "t@t".into()),
            ("GIT_COMMITTER_NAME".into(), "t".into()),
            ("GIT_COMMITTER_EMAIL".into(), "t@t".into()),
            ("GIT_CONFIG_COUNT".into(), "1".into()),
            ("GIT_CONFIG_KEY_0".into(), "commit.gpgsign".into()),
            ("GIT_CONFIG_VALUE_0".into(), "false".into()),
        ]);
        let dir = create(&r).unwrap();
        let files = crate::git::run(&dir, &["ls-files"]).unwrap();
        let log = crate::git::run(&dir, &["log", "--format=%s"]).unwrap();
        let readme = std::fs::read_to_string(dir.join("README.md")).unwrap();
        assert!(create(&r).is_err(), "never overwrites");
        let _ = std::fs::remove_dir_all(&parent);
        assert_eq!(files.lines().collect::<Vec<_>>(), [".gitignore", "LICENSE", "README.md"]);
        assert_eq!(log.trim(), "Initial commit");
        assert!(readme.starts_with("# demo\n\nA demo.\n") && readme.contains("MIT. See [LICENSE]"));
    }
}
