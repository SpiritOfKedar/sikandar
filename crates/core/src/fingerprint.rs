//! Classifies a process into a [`Kind`] from its executable name and command line.
//!
//! Classification is driven by the static [`RULES`] table: the first rule whose
//! executable list and command-line pattern both match wins. To support a new
//! server, add a [`Kind`] variant and a row to the table.
//!
//! Go, Rust and .NET programs compile to executables with arbitrary names, so
//! the table cannot know them. They are recognised by where they were built
//! (`classify_build_output`) or by the project they sit in
//! (`classify_in_project`).

use std::path::{Component, Path};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

/// What a listening process appears to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum Kind {
    Vite,
    NextJs,
    Angular,
    CreateReactApp,
    Webpack,
    Deno,
    NodeGeneric,
    SpringBoot,
    JavaGeneric,
    Uvicorn,
    Django,
    Flask,
    PythonGeneric,
    Rails,
    Php,
    Go,
    Rust,
    #[serde(rename = "dotnet")]
    DotNet,
    Nginx,
    Postgres,
    MySql,
    SqlServer,
    Redis,
    Mongo,
    Docker,
    Wsl,
    System,
    Unknown,
}

impl Kind {
    /// Short uppercase code shown in lists, e.g. `VITE`. `None` for [`Kind::Unknown`].
    pub fn tag(self) -> Option<&'static str> {
        Some(match self {
            Self::Vite => "VITE",
            Self::NextJs => "NEXT",
            Self::Angular => "NG",
            Self::CreateReactApp => "CRA",
            Self::Webpack => "WPK",
            Self::Deno => "DENO",
            Self::NodeGeneric => "NODE",
            Self::SpringBoot => "SPR",
            Self::JavaGeneric => "JAVA",
            Self::Uvicorn => "UVI",
            Self::Django => "DJ",
            Self::Flask => "FLSK",
            Self::PythonGeneric => "PY",
            Self::Rails => "RB",
            Self::Php => "PHP",
            Self::Go => "GO",
            Self::Rust => "RUST",
            Self::DotNet => ".NET",
            Self::Nginx => "NGX",
            Self::Postgres => "PG",
            Self::MySql => "MYSQ",
            Self::SqlServer => "MSSQ",
            Self::Redis => "RDS",
            Self::Mongo => "MGO",
            Self::Docker => "DKR",
            Self::Wsl => "WSL",
            Self::System => "SYS",
            Self::Unknown => return None,
        })
    }

    /// Human-readable name, e.g. `Next.js`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Vite => "Vite",
            Self::NextJs => "Next.js",
            Self::Angular => "Angular",
            Self::CreateReactApp => "Create React App",
            Self::Webpack => "webpack",
            Self::Deno => "Deno",
            Self::NodeGeneric => "Node.js",
            Self::SpringBoot => "Spring Boot",
            Self::JavaGeneric => "Java",
            Self::Uvicorn => "Uvicorn",
            Self::Django => "Django",
            Self::Flask => "Flask",
            Self::PythonGeneric => "Python",
            Self::Rails => "Rails",
            Self::Php => "PHP",
            Self::Go => "Go",
            Self::Rust => "Rust",
            Self::DotNet => ".NET",
            Self::Nginx => "Nginx",
            Self::Postgres => "PostgreSQL",
            Self::MySql => "MySQL",
            Self::SqlServer => "SQL Server",
            Self::Redis => "Redis",
            Self::Mongo => "MongoDB",
            Self::Docker => "Docker",
            Self::Wsl => "WSL",
            Self::System => "System",
            Self::Unknown => "Unknown",
        }
    }
}

/// One classification rule.
struct Rule {
    kind: Kind,
    /// Lower-case executable stems (no `.exe`). Empty matches any executable.
    exe: &'static [&'static str],
    /// Case-insensitive regex over the space-joined command line.
    cmd: Option<&'static str>,
}

const NODE: &[&str] = &["node", "bun", "deno"];
const JAVA: &[&str] = &["java", "javaw"];
const PYTHON: &[&str] = &["python", "python3", "pythonw", "py"];

/// Ordered rule table. More specific rules come first.
const RULES: &[Rule] = &[
    // Infrastructure that lives outside the Windows directory.
    Rule {
        kind: Kind::Wsl,
        exe: &["wslrelay", "wslhost", "wsl", "wslservice"],
        cmd: None,
    },
    Rule {
        kind: Kind::Docker,
        exe: &[
            "com.docker.backend",
            "com.docker.proxy",
            "com.docker.build",
            "vpnkit",
            "dockerd",
            "docker-proxy",
            "docker desktop",
        ],
        cmd: None,
    },
    Rule {
        kind: Kind::Postgres,
        exe: &["postgres", "pg_ctl"],
        cmd: None,
    },
    Rule {
        kind: Kind::MySql,
        exe: &["mysqld", "mariadbd"],
        cmd: None,
    },
    Rule {
        kind: Kind::Redis,
        exe: &["redis-server", "memurai"],
        cmd: None,
    },
    Rule {
        kind: Kind::SqlServer,
        exe: &["sqlservr"],
        cmd: None,
    },
    Rule {
        kind: Kind::Nginx,
        exe: &["nginx"],
        cmd: None,
    },
    Rule {
        kind: Kind::Mongo,
        exe: &["mongod", "mongos"],
        cmd: None,
    },
    // JavaScript.
    Rule {
        kind: Kind::NextJs,
        exe: NODE,
        cmd: Some(r"node_modules[\\/]next[\\/]|next-server|\bnext(\.cmd)?\s+(dev|start)\b"),
    },
    Rule {
        kind: Kind::Angular,
        exe: NODE,
        cmd: Some(r"@angular[\\/]cli|\bng(\.js|\.cmd)?\s+(serve|s)\b"),
    },
    Rule {
        kind: Kind::CreateReactApp,
        exe: NODE,
        cmd: Some(r"react-scripts"),
    },
    Rule {
        kind: Kind::Vite,
        exe: NODE,
        cmd: Some(r"node_modules[\\/]vite[\\/]|\bvite(\.cmd|\.js|\.mjs)?(\s|$)"),
    },
    Rule {
        kind: Kind::Webpack,
        exe: NODE,
        cmd: Some(r"\bwebpack"),
    },
    Rule {
        kind: Kind::Deno,
        exe: &["deno"],
        cmd: None,
    },
    Rule {
        kind: Kind::NodeGeneric,
        exe: NODE,
        cmd: None,
    },
    // JVM.
    Rule {
        kind: Kind::SpringBoot,
        exe: JAVA,
        cmd: Some(r"org\.springframework|spring-boot|\bbootRun\b"),
    },
    Rule {
        kind: Kind::JavaGeneric,
        exe: JAVA,
        cmd: None,
    },
    // Python.
    Rule {
        kind: Kind::Uvicorn,
        exe: &["uvicorn", "fastapi"],
        cmd: None,
    },
    Rule {
        kind: Kind::Uvicorn,
        exe: PYTHON,
        cmd: Some(r"\buvicorn\b|\bfastapi\s+(dev|run)\b"),
    },
    Rule {
        kind: Kind::Django,
        exe: &["django-admin", "daphne"],
        cmd: None,
    },
    Rule {
        kind: Kind::Django,
        exe: PYTHON,
        cmd: Some(r"manage\.py\s+runserver|\bdjango\b|\bdaphne\b"),
    },
    Rule {
        kind: Kind::Flask,
        exe: &["flask"],
        cmd: None,
    },
    Rule {
        kind: Kind::Flask,
        exe: PYTHON,
        cmd: Some(r"\bflask\b"),
    },
    Rule {
        kind: Kind::PythonGeneric,
        exe: PYTHON,
        cmd: None,
    },
    // Ruby.
    Rule {
        kind: Kind::Rails,
        exe: &["rails", "puma"],
        cmd: None,
    },
    Rule {
        kind: Kind::Rails,
        exe: &["ruby"],
        cmd: Some(r"\brails\b|\bpuma\b"),
    },
    // PHP, including `php artisan serve`.
    Rule {
        kind: Kind::Php,
        exe: &["php", "php-cgi", "php-fpm", "php-win", "frankenphp"],
        cmd: None,
    },
    // .NET run through its host: `dotnet app.dll`, `dotnet watch`, IIS Express.
    Rule {
        kind: Kind::DotNet,
        exe: &["dotnet", "iisexpress"],
        cmd: None,
    },
    // Go's debugger, which listens on behalf of the program.
    Rule {
        kind: Kind::Go,
        exe: &["dlv"],
        cmd: None,
    },
    // Windows itself.
    Rule {
        kind: Kind::System,
        exe: &[
            "system",
            "idle",
            "registry",
            "secure system",
            "svchost",
            "lsass",
            "services",
            "wininit",
            "winlogon",
            "spoolsv",
            "smss",
            "csrss",
            "msmpeng",
            "searchindexer",
        ],
        cmd: None,
    },
];

struct CompiledRule {
    kind: Kind,
    exe: &'static [&'static str],
    cmd: Option<Regex>,
}

static COMPILED: LazyLock<Vec<CompiledRule>> = LazyLock::new(|| {
    RULES
        .iter()
        .filter_map(|rule| {
            let cmd = match rule.cmd {
                Some(pattern) => Some(Regex::new(&format!("(?i){pattern}")).ok()?),
                None => None,
            };
            Some(CompiledRule {
                kind: rule.kind,
                exe: rule.exe,
                cmd,
            })
        })
        .collect()
});

/// Facts about a process used for classification.
#[derive(Debug, Clone, Copy)]
pub struct ProcessFacts<'a> {
    /// Process id.
    pub pid: u32,
    /// Executable file name as reported by the OS, e.g. `node.exe`.
    pub name: &'a str,
    /// Space-joined command line.
    pub cmdline: &'a str,
}

/// Classifies a process. Never fails; unrecognised processes are [`Kind::Unknown`].
pub fn classify(facts: &ProcessFacts<'_>) -> Kind {
    if facts.pid == 0 || facts.pid == 4 {
        return Kind::System;
    }
    let stem = exe_stem(facts.name);
    let matched = COMPILED.iter().find(|rule| {
        (rule.exe.is_empty() || rule.exe.contains(&stem.as_str()))
            && rule
                .cmd
                .as_ref()
                .is_none_or(|re| re.is_match(facts.cmdline))
    });
    if let Some(rule) = matched {
        return rule.kind;
    }
    Kind::Unknown
}

/// Where each toolchain puts the programs it builds, as case-insensitive
/// regexes over the executable's path.
const BUILD_OUTPUTS: &[(Kind, &str)] = &[
    // `go run` (a temporary directory or the build cache) and Delve's builds.
    (Kind::Go, r"[\\/]go-build\d*[\\/]|[\\/]__debug_bin[^\\/]*$"),
    // `target\debug\`, or `target\<triple>\release\` when cross-compiling.
    (
        Kind::Rust,
        r"[\\/]target[\\/]([^\\/]+[\\/])?(debug|release)[\\/]",
    ),
    // `bin\Debug\net8.0\`, or `bin\x64\Release\net48\` with a platform.
    (
        Kind::DotNet,
        r"[\\/]bin[\\/]([^\\/]+[\\/])?(debug|release)[\\/]net(coreapp)?\d[^\\/]*[\\/]",
    ),
];

static COMPILED_OUTPUTS: LazyLock<Vec<(Kind, Regex)>> = LazyLock::new(|| {
    BUILD_OUTPUTS
        .iter()
        .filter_map(|&(kind, pattern)| Some((kind, Regex::new(&format!("(?i){pattern}")).ok()?)))
        .collect()
});

/// Classifies a program [`classify`] does not know by the build directory its
/// executable is in.
pub(crate) fn classify_build_output(exe: &Path) -> Kind {
    let path = exe.to_string_lossy();
    COMPILED_OUTPUTS
        .iter()
        .find(|(_, re)| re.is_match(&path))
        .map_or(Kind::Unknown, |&(kind, _)| kind)
}

/// Classifies a program by the project it was built in, e.g. `api.exe` next to
/// `go.mod` after `go build`. Programs that merely run in the project's
/// directory, or that came with its npm packages, stay [`Kind::Unknown`].
pub(crate) fn classify_in_project(exe: &Path, root: &Path) -> Kind {
    let same =
        |a: Component<'_>, b: Component<'_>| a.as_os_str().eq_ignore_ascii_case(b.as_os_str());
    let mut inside = exe.components();
    // Windows paths ignore case, which `Path::strip_prefix` does not.
    if !root
        .components()
        .all(|part| inside.next().is_some_and(|c| same(c, part)))
        || inside.any(|c| c.as_os_str().eq_ignore_ascii_case("node_modules"))
    {
        Kind::Unknown
    } else if root.join("go.mod").is_file() {
        Kind::Go
    } else if root.join("Cargo.toml").is_file() {
        Kind::Rust
    } else {
        Kind::Unknown
    }
}

/// Lower-cased file name without a trailing `.exe`.
fn exe_stem(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    match lower.strip_suffix(".exe") {
        Some(stem) => stem.to_owned(),
        None => lower,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind_of(name: &str, cmdline: &str) -> Kind {
        classify(&ProcessFacts {
            pid: 1234,
            name,
            cmdline,
        })
    }

    #[test]
    fn every_rule_compiles() {
        assert_eq!(COMPILED.len(), RULES.len());
    }

    #[test]
    fn classifies_sample_command_lines() {
        let cases: &[(&str, &str, Kind)] = &[
            (
                "node.exe",
                r#""C:\Program Files\nodejs\node.exe" C:\src\web\node_modules\vite\bin\vite.js"#,
                Kind::Vite,
            ),
            (
                "node.exe",
                r"node C:\src\web\node_modules\.bin\..\vite\bin\vite.js --port 5173",
                Kind::Vite,
            ),
            ("node.exe", "node vite.js", Kind::Vite),
            ("node.exe", "node vitest --watch", Kind::NodeGeneric),
            (
                "node.exe",
                r"node C:\src\site\node_modules\next\dist\server\lib\start-server.js",
                Kind::NextJs,
            ),
            ("node.exe", "node next dev -p 3000", Kind::NextJs),
            (
                "node.exe",
                r"node C:\src\app\node_modules\@angular\cli\bin\ng.js serve",
                Kind::Angular,
            ),
            ("node.exe", "node ng serve --port 4200", Kind::Angular),
            (
                "node.exe",
                r"node C:\src\cra\node_modules\react-scripts\scripts\start.js",
                Kind::CreateReactApp,
            ),
            (
                "node.exe",
                r"node C:\src\x\node_modules\webpack-dev-server\bin\webpack-dev-server.js",
                Kind::Webpack,
            ),
            ("node.exe", r"node C:\src\api\server.js", Kind::NodeGeneric),
            ("bun.exe", "bun run index.ts", Kind::NodeGeneric),
            ("deno.exe", "deno run --allow-net main.ts", Kind::Deno),
            (
                "deno.exe",
                r"deno run -A C:\src\web\node_modules\vite\bin\vite.js",
                Kind::Vite,
            ),
            ("php.exe", "php -S localhost:8000 -t public", Kind::Php),
            ("php.exe", "php artisan serve", Kind::Php),
            ("php-cgi.exe", "php-cgi -b 127.0.0.1:9000", Kind::Php),
            ("dotnet.exe", r"dotnet C:\src\shop\Shop.dll", Kind::DotNet),
            ("dotnet.exe", "dotnet watch run", Kind::DotNet),
            ("iisexpress.exe", "iisexpress /site:Shop", Kind::DotNet),
            ("dlv.exe", "dlv debug --headless -l :2345", Kind::Go),
            ("nginx.exe", "nginx -c conf/nginx.conf", Kind::Nginx),
            ("sqlservr.exe", "", Kind::SqlServer),
            (
                "java.exe",
                r"java -cp C:\m2\org\springframework\boot\spring-boot\3.3.0\spring-boot-3.3.0.jar com.acme.App",
                Kind::SpringBoot,
            ),
            (
                "java.exe",
                "java org.springframework.boot.loader.launch.JarLauncher",
                Kind::SpringBoot,
            ),
            (
                "java.exe",
                "java -jar build/libs/tool.jar",
                Kind::JavaGeneric,
            ),
            ("uvicorn.exe", "uvicorn main:app --reload", Kind::Uvicorn),
            ("python.exe", "python -m uvicorn main:app", Kind::Uvicorn),
            ("python.exe", "python -m fastapi dev main.py", Kind::Uvicorn),
            (
                "python.exe",
                "python manage.py runserver 8000",
                Kind::Django,
            ),
            ("python.exe", "python -m flask run", Kind::Flask),
            ("flask.exe", "flask run", Kind::Flask),
            (
                "python.exe",
                "python -m http.server 8765",
                Kind::PythonGeneric,
            ),
            ("ruby.exe", "ruby bin/rails server", Kind::Rails),
            (
                "postgres.exe",
                r#""C:\Program Files\PostgreSQL\16\bin\postgres.exe" -D data"#,
                Kind::Postgres,
            ),
            ("mysqld.exe", "mysqld --defaults-file=my.ini", Kind::MySql),
            ("redis-server.exe", "redis-server", Kind::Redis),
            ("mongod.exe", "mongod --dbpath db", Kind::Mongo),
            (
                "com.docker.backend.exe",
                "com.docker.backend.exe",
                Kind::Docker,
            ),
            ("wslrelay.exe", "wslrelay.exe --mode 1", Kind::Wsl),
            (
                "svchost.exe",
                r"C:\Windows\system32\svchost.exe -k RPCSS",
                Kind::System,
            ),
            ("lsass.exe", "", Kind::System),
            ("Spotify.exe", "Spotify.exe", Kind::Unknown),
        ];
        for (name, cmdline, expected) in cases {
            assert_eq!(kind_of(name, cmdline), *expected, "{name}: {cmdline}");
        }
    }

    #[test]
    fn every_build_output_compiles() {
        assert_eq!(COMPILED_OUTPUTS.len(), BUILD_OUTPUTS.len());
    }

    #[test]
    fn compiled_programs_are_known_by_their_build_directory() {
        let cases: &[(&str, Kind)] = &[
            (
                r"C:\Users\me\AppData\Local\Temp\go-build3141592\b001\exe\main.exe",
                Kind::Go,
            ),
            (
                r"C:\Users\me\AppData\Local\go-build\4f\4f9ab0-d\api.exe",
                Kind::Go,
            ),
            (r"C:\src\api\__debug_bin1234.exe", Kind::Go),
            (r"C:\src\api\target\debug\api.exe", Kind::Rust),
            (
                r"C:\src\api\target\x86_64-pc-windows-msvc\release\api.exe",
                Kind::Rust,
            ),
            (r"C:\src\Shop\bin\Debug\net8.0\Shop.exe", Kind::DotNet),
            (r"C:\src\Shop\bin\x64\Release\net48\Shop.exe", Kind::DotNet),
            (
                r"C:\src\Shop\bin\Debug\netcoreapp3.1\Shop.exe",
                Kind::DotNet,
            ),
            // Not a build directory of any of them.
            (r"C:\src\engine\bin\Debug\engine.exe", Kind::Unknown),
            (r"C:\src\engine\bin\Debug\network\engine.exe", Kind::Unknown),
            (r"C:\tools\target\app.exe", Kind::Unknown),
            (r"C:\tools\go-builder\app.exe", Kind::Unknown),
            (r"C:\Program Files\Spotify\Spotify.exe", Kind::Unknown),
        ];
        for (exe, expected) in cases {
            assert_eq!(classify_build_output(Path::new(exe)), *expected, "{exe}");
        }
    }

    #[test]
    fn compiled_programs_are_known_by_the_project_around_them() -> std::io::Result<()> {
        let tmp = tempfile::TempDir::new()?;
        let root = |name: &str, manifest: &str| {
            let dir = tmp.path().join(name);
            std::fs::create_dir_all(&dir)?;
            std::fs::write(dir.join(manifest), "")?;
            std::io::Result::Ok(dir)
        };
        let go = root("go", "go.mod")?;
        let rust = root("rust", "Cargo.toml")?;
        let node = root("node", "package.json")?;

        assert_eq!(classify_in_project(&go.join("api.exe"), &go), Kind::Go);
        assert_eq!(
            classify_in_project(&go.join(r"tmp\main.exe"), &go),
            Kind::Go
        );
        assert_eq!(
            classify_in_project(&rust.join(r"dist\api.exe"), &rust),
            Kind::Rust
        );
        assert_eq!(
            classify_in_project(&node.join("tool.exe"), &node),
            Kind::Unknown
        );
        // Only running there, not built there.
        assert_eq!(
            classify_in_project(&node.join("tool.exe"), &go),
            Kind::Unknown
        );
        assert_eq!(
            classify_in_project(&go.join(r"web\node_modules\x\x.exe"), &go),
            Kind::Unknown
        );
        Ok(())
    }

    #[test]
    fn project_membership_ignores_case() -> std::io::Result<()> {
        let tmp = tempfile::TempDir::new()?;
        std::fs::write(tmp.path().join("go.mod"), "module api\n")?;
        let exe = tmp.path().join("api.exe");
        let exe = exe.to_string_lossy().to_uppercase();
        assert_eq!(classify_in_project(Path::new(&exe), tmp.path()), Kind::Go);
        Ok(())
    }

    #[test]
    fn exe_name_match_is_case_insensitive() {
        assert_eq!(kind_of("NODE.EXE", "node index.js"), Kind::NodeGeneric);
    }

    #[test]
    fn kernel_pids_are_system() {
        let facts = ProcessFacts {
            pid: 4,
            name: "System",
            cmdline: "",
        };
        assert_eq!(classify(&facts), Kind::System);
    }

    #[test]
    fn every_known_kind_has_a_short_tag() {
        let outputs = BUILD_OUTPUTS.iter().map(|&(kind, _)| kind);
        for kind in RULES.iter().map(|rule| rule.kind).chain(outputs) {
            let tag = kind.tag().unwrap_or_default();
            assert!((2..=4).contains(&tag.len()), "{kind:?}");
        }
    }
}
