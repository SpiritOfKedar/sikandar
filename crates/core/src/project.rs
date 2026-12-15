//! Finds the project a process was started from by walking up from its working
//! directory (or from paths on its command line) to the nearest manifest.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

/// Upper bound on how many directories are inspected while walking up.
const MAX_DEPTH: usize = 16;

/// Manifest file that identified a project root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Manifest {
    /// `package.json`
    PackageJson,
    /// `pom.xml`
    Pom,
    /// `build.gradle` or `build.gradle.kts`
    Gradle,
    /// `Cargo.toml`
    Cargo,
    /// `go.mod`
    GoMod,
    /// `pyproject.toml`
    PyProject,
    /// `manage.py`
    Django,
}

/// Manifests probed in each directory, in priority order.
const MANIFESTS: &[(&str, Manifest)] = &[
    ("package.json", Manifest::PackageJson),
    ("pom.xml", Manifest::Pom),
    ("build.gradle.kts", Manifest::Gradle),
    ("build.gradle", Manifest::Gradle),
    ("Cargo.toml", Manifest::Cargo),
    ("go.mod", Manifest::GoMod),
    ("pyproject.toml", Manifest::PyProject),
    ("manage.py", Manifest::Django),
];

/// A project root and its display name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    /// Name from the manifest, falling back to the folder name.
    pub name: String,
    /// Directory that contains the manifest.
    pub root: PathBuf,
    /// The manifest that was found.
    pub manifest: Manifest,
}

/// Detects the project for a process.
///
/// Tries `cwd` first, then every absolute path argument on the command line
/// (skipping `argv[0]`). Paths inside `node_modules` are resolved to the
/// directory that contains `node_modules`, so a dependency's own manifest is
/// never mistaken for the project.
pub fn detect(cwd: Option<&Path>, cmdline: &[String]) -> Option<Project> {
    let from_args = cmdline
        .iter()
        .skip(1)
        .filter_map(|arg| path_in_arg(arg))
        .filter(|p| p.is_absolute());
    cwd.map(Path::to_path_buf)
        .into_iter()
        .chain(from_args)
        .filter(|p| !is_in_system_location(p))
        .find_map(|start| find_from(&start))
}

/// Walks up from `start` (a file or directory) to the nearest manifest.
pub fn find_from(start: &Path) -> Option<Project> {
    let start = strip_node_modules(start);
    let dir = if start.is_file() {
        start.parent()?
    } else {
        start.as_path()
    };
    dir.ancestors().take(MAX_DEPTH).find_map(probe_dir)
}

fn probe_dir(dir: &Path) -> Option<Project> {
    MANIFESTS.iter().find_map(|&(file, manifest)| {
        let path = dir.join(file);
        if !path.is_file() {
            return None;
        }
        let name = read_name(&path, manifest)
            .or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| dir.display().to_string());
        Some(Project {
            name,
            root: dir.to_path_buf(),
            manifest,
        })
    })
}

fn read_name(path: &Path, manifest: Manifest) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let name = match manifest {
        Manifest::PackageJson => package_json_name(&text),
        Manifest::Pom => pom_artifact_id(&text),
        Manifest::Cargo => toml_name(&text, &["package"]),
        Manifest::GoMod => go_module_name(&text),
        Manifest::PyProject => toml_name(&text, &["project", "tool.poetry"]),
        Manifest::Gradle | Manifest::Django => None,
    }?;
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

fn package_json_name(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    value.get("name")?.as_str().map(str::to_owned)
}

/// The project's own `artifactId`: the first one outside `<parent>`,
/// dependency, plugin and profile sections.
fn pom_artifact_id(text: &str) -> Option<String> {
    static NESTED: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(
            r"(?s)<!--.*?-->|<(parent|dependencies|dependencyManagement|build|profiles|reporting)\b.*?</(parent|dependencies|dependencyManagement|build|profiles|reporting)>",
        )
        .ok()
    });
    static ARTIFACT: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"<artifactId>\s*([^<]+?)\s*</artifactId>").ok());
    let stripped = NESTED.as_ref()?.replace_all(text, "");
    let caps = ARTIFACT.as_ref()?.captures(&stripped)?;
    Some(caps.get(1)?.as_str().to_owned())
}

/// The last element of the module path, without a `/v2`-style major version:
/// `api` for `module github.com/acme/api/v2`.
fn go_module_name(text: &str) -> Option<String> {
    let path = text.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        (words.next() == Some("module")).then(|| words.next())?
    })?;
    let is_major_version = |s: &str| {
        s.strip_prefix('v')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let mut elements = path.trim_matches(['"', '`']).rsplit('/');
    let last = elements.next()?;
    let name = match elements.next() {
        Some(previous) if is_major_version(last) => previous,
        _ => last,
    };
    Some(name.to_owned())
}

/// `name = "..."` inside the first of `tables` that has one.
fn toml_name(text: &str, tables: &[&str]) -> Option<String> {
    static NAME: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r#"^\s*name\s*=\s*["']([^"']+)["']"#).ok());
    let name_re = NAME.as_ref()?;
    tables.iter().find_map(|table| {
        let header = format!("[{table}]");
        let mut in_table = false;
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                in_table = trimmed == header;
            } else if in_table {
                if let Some(caps) = name_re.captures(line) {
                    return caps.get(1).map(|m| m.as_str().to_owned());
                }
            }
        }
        None
    })
}

/// Extracts a path from an argument such as `C:\x\y.js` or `--config=C:\x\y.ts`.
fn path_in_arg(arg: &str) -> Option<PathBuf> {
    let value = arg.rsplit_once('=').map_or(arg, |(_, v)| v);
    let value = value.trim_matches('"');
    (!value.is_empty()).then(|| PathBuf::from(value))
}

/// Cuts a path at its first `node_modules` component.
fn strip_node_modules(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        if component.as_os_str().eq_ignore_ascii_case("node_modules") {
            break;
        }
        out.push(component);
    }
    out
}

/// Install locations that never hold a user project.
fn is_in_system_location(path: &Path) -> bool {
    static ROOTS: LazyLock<Vec<String>> = LazyLock::new(|| {
        [
            "SystemRoot",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramData",
        ]
        .iter()
        .filter_map(|var| std::env::var(var).ok())
        .map(|v| v.to_ascii_lowercase())
        .collect()
    });
    let lower = path.to_string_lossy().to_ascii_lowercase();
    ROOTS.iter().any(|root| {
        lower
            .strip_prefix(root.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['\\', '/']))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use tempfile::TempDir;

    fn write(dir: &Path, rel: &str, contents: &str) -> io::Result<PathBuf> {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, contents)?;
        Ok(path)
    }

    #[test]
    fn package_json_name_from_nested_cwd() -> io::Result<()> {
        let tmp = TempDir::new()?;
        write(
            tmp.path(),
            "web/package.json",
            r#"{"name": "roomies-web", "version": "1.0.0"}"#,
        )?;
        fs::create_dir_all(tmp.path().join("web/src/pages"))?;
        let project = detect(Some(&tmp.path().join("web/src/pages")), &[]);
        let project = project.ok_or_else(|| io::Error::other("no project"))?;
        assert_eq!(project.name, "roomies-web");
        assert_eq!(project.root, tmp.path().join("web"));
        assert_eq!(project.manifest, Manifest::PackageJson);
        Ok(())
    }

    #[test]
    fn dependency_manifest_inside_node_modules_is_skipped() -> io::Result<()> {
        let tmp = TempDir::new()?;
        write(tmp.path(), "app/package.json", r#"{"name": "app"}"#)?;
        let script = write(tmp.path(), "app/node_modules/vite/bin/vite.js", "")?;
        write(
            tmp.path(),
            "app/node_modules/vite/package.json",
            r#"{"name": "vite"}"#,
        )?;
        let cmdline = vec!["node.exe".to_owned(), script.display().to_string()];
        let project = detect(None, &cmdline).ok_or_else(|| io::Error::other("no project"))?;
        assert_eq!(project.name, "app");
        Ok(())
    }

    #[test]
    fn pom_artifact_id_ignores_parent() -> io::Result<()> {
        let tmp = TempDir::new()?;
        let pom = r#"<project>
  <parent><groupId>org.springframework.boot</groupId><artifactId>spring-boot-starter-parent</artifactId></parent>
  <!-- <artifactId>commented</artifactId> -->
  <artifactId>billing-service</artifactId>
  <dependencies><dependency><artifactId>spring-web</artifactId></dependency></dependencies>
</project>"#;
        write(tmp.path(), "svc/pom.xml", pom)?;
        let project = find_from(&tmp.path().join("svc")).ok_or_else(|| io::Error::other("none"))?;
        assert_eq!(project.name, "billing-service");
        assert_eq!(project.manifest, Manifest::Pom);
        Ok(())
    }

    #[test]
    fn gradle_and_django_fall_back_to_folder_name() -> io::Result<()> {
        let tmp = TempDir::new()?;
        write(tmp.path(), "orders/build.gradle.kts", "plugins {}")?;
        write(tmp.path(), "blog/manage.py", "")?;
        let gradle =
            find_from(&tmp.path().join("orders")).ok_or_else(|| io::Error::other("none"))?;
        let django = find_from(&tmp.path().join("blog")).ok_or_else(|| io::Error::other("none"))?;
        assert_eq!(
            (gradle.name.as_str(), gradle.manifest),
            ("orders", Manifest::Gradle)
        );
        assert_eq!(
            (django.name.as_str(), django.manifest),
            ("blog", Manifest::Django)
        );
        Ok(())
    }

    #[test]
    fn toml_names_are_read_from_the_right_table() -> io::Result<()> {
        let tmp = TempDir::new()?;
        write(
            tmp.path(),
            "rs/Cargo.toml",
            "[workspace]\nname = \"no\"\n[package]\nname = \"my-crate\"\n",
        )?;
        write(
            tmp.path(),
            "py/pyproject.toml",
            "[tool.poetry]\nname = 'poetry-app'\n",
        )?;
        let rs = find_from(&tmp.path().join("rs")).ok_or_else(|| io::Error::other("none"))?;
        let py = find_from(&tmp.path().join("py")).ok_or_else(|| io::Error::other("none"))?;
        assert_eq!(rs.name, "my-crate");
        assert_eq!(py.name, "poetry-app");
        Ok(())
    }

    #[test]
    fn go_module_is_named_after_its_last_path_element() -> io::Result<()> {
        let tmp = TempDir::new()?;
        write(
            tmp.path(),
            "svc/go.mod",
            "// The API.\nmodule github.com/acme/orders/v2 // comment\n\ngo 1.24\n",
        )?;
        let project = find_from(&tmp.path().join("svc")).ok_or_else(|| io::Error::other("none"))?;
        assert_eq!(
            (project.name.as_str(), project.manifest),
            ("orders", Manifest::GoMod)
        );
        assert_eq!(go_module_name("module api"), Some("api".to_owned()));
        assert_eq!(go_module_name("module v2"), Some("v2".to_owned()));
        assert_eq!(go_module_name("go 1.24"), None);
        Ok(())
    }

    #[test]
    fn nearest_manifest_wins() -> io::Result<()> {
        let tmp = TempDir::new()?;
        write(tmp.path(), "mono/package.json", r#"{"name": "mono"}"#)?;
        write(
            tmp.path(),
            "mono/packages/api/package.json",
            r#"{"name": "@mono/api"}"#,
        )?;
        let project = find_from(&tmp.path().join("mono/packages/api"))
            .ok_or_else(|| io::Error::other("none"))?;
        assert_eq!(project.name, "@mono/api");
        Ok(())
    }

    #[test]
    fn argument_with_equals_sign_is_parsed() {
        assert_eq!(
            path_in_arg(r"--config=C:\a\b.ts"),
            Some(PathBuf::from(r"C:\a\b.ts"))
        );
        assert_eq!(path_in_arg(""), None);
    }
}
