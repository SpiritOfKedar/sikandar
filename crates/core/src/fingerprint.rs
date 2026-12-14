//! Classifies a process into a [`Kind`] from its executable name and command line.
//!
//! Classification is driven by the static [`RULES`] table: the first rule whose
//! executable list and command-line pattern both match wins. To support a new
//! server, add a [`Kind`] variant and a row to the table.

use std::path::Path;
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
    NodeGeneric,
    SpringBoot,
    JavaGeneric,
    Uvicorn,
    Django,
    Flask,
    PythonGeneric,
    Rails,
    Postgres,
    MySql,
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
            Self::NodeGeneric => "NODE",
            Self::SpringBoot => "SPR",
            Self::JavaGeneric => "JAVA",
            Self::Uvicorn => "UVI",
            Self::Django => "DJ",
            Self::Flask => "FLSK",
            Self::PythonGeneric => "PY",
            Self::Rails => "RB",
            Self::Postgres => "PG",
            Self::MySql => "MYSQ",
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
            Self::NodeGeneric => "Node.js",
            Self::SpringBoot => "Spring Boot",
            Self::JavaGeneric => "Java",
            Self::Uvicorn => "Uvicorn",
            Self::Django => "Django",
            Self::Flask => "Flask",
            Self::PythonGeneric => "Python",
            Self::Rails => "Rails",
            Self::Postgres => "PostgreSQL",
            Self::MySql => "MySQL",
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
    /// Full executable path, if known.
    pub exe: Option<&'a Path>,
    /// Space-joined command line.
    pub cmdline: &'a str,
}

/// Classifies a process. Never fails; unrecognised processes are [`Kind::Unknown`],
/// and anything running from the Windows directory is [`Kind::System`].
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
    if facts.exe.is_some_and(is_in_windows_dir) {
        return Kind::System;
    }
    Kind::Unknown
}

/// Lower-cased file name without a trailing `.exe`.
fn exe_stem(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    match lower.strip_suffix(".exe") {
        Some(stem) => stem.to_owned(),
        None => lower,
    }
}

fn is_in_windows_dir(exe: &Path) -> bool {
    static WINDIR: LazyLock<String> = LazyLock::new(|| {
        std::env::var("SystemRoot")
            .unwrap_or_else(|_| r"C:\Windows".to_owned())
            .to_ascii_lowercase()
    });
    let exe = exe.to_string_lossy().to_ascii_lowercase();
    exe.strip_prefix(WINDIR.as_str())
        .is_some_and(|rest| rest.starts_with('\\') || rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind_of(name: &str, cmdline: &str) -> Kind {
        classify(&ProcessFacts {
            pid: 1234,
            name,
            exe: None,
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
    fn exe_name_match_is_case_insensitive() {
        assert_eq!(kind_of("NODE.EXE", "node index.js"), Kind::NodeGeneric);
    }

    #[test]
    fn kernel_pids_are_system() {
        let facts = ProcessFacts {
            pid: 4,
            name: "System",
            exe: None,
            cmdline: "",
        };
        assert_eq!(classify(&facts), Kind::System);
    }

    #[test]
    fn unknown_exe_under_windows_dir_is_system() {
        let exe = Path::new(r"C:\Windows\System32\someservice.exe");
        let facts = ProcessFacts {
            pid: 999,
            name: "someservice.exe",
            exe: Some(exe),
            cmdline: "",
        };
        assert_eq!(classify(&facts), Kind::System);
    }

    #[test]
    fn every_known_kind_has_a_short_tag() {
        for rule in RULES {
            let tag = rule.kind.tag().unwrap_or_default();
            assert!((2..=4).contains(&tag.len()), "{:?}", rule.kind);
        }
    }
}
