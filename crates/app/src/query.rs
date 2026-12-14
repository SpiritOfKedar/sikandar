//! The search language. A query is a list of space-separated terms; an entry is
//! shown when every term matches.
//!
//! | Term                              | Matches                                         |
//! | --------------------------------- | ----------------------------------------------- |
//! | `web`                             | port, project or container, kind, process, command line, path |
//! | `517`, `:5173`                    | ports containing the digits, or that exact PID  |
//! | `3000-3999`, `>8000`, `<=1024`    | port ranges                                     |
//! | `port:` `kind:` `project:` `proc:` `pid:` `cmd:` `path:` | one field only            |
//! | `is:dev`, `is:admin`, `is:system` | recognised dev servers, elevation, system       |
//! | `-term`                           | excludes what `term` matches                    |
//!
//! Short keys work too: `k:` `p:` `pr:`. Matching is case-insensitive.

use sikandar_core::{Kind, PortEntry};

/// A parsed search query.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    terms: Vec<Term>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Term {
    negated: bool,
    test: Test,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Test {
    /// Free text over every field.
    Text(String),
    /// Bare digits: a port containing them, or an exact PID.
    Digits(String),
    /// An inclusive port range.
    Ports(u16, u16),
    Pid(u32),
    Field(Field, String),
    Is(Flag),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Kind,
    Project,
    Process,
    Command,
    Path,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flag {
    Dev,
    Admin,
    System,
}

impl Query {
    /// Parses `text`. Never fails: anything unrecognised is free text.
    pub fn parse(text: &str) -> Self {
        let terms = text
            .split_whitespace()
            .filter_map(|raw| {
                let lower = raw.to_lowercase();
                // `-x` excludes; `--flag` is a command-line flag to search for.
                let (negated, body) = match lower.strip_prefix('-') {
                    Some("") => return None,
                    Some(rest) if !rest.starts_with('-') => (true, rest.to_owned()),
                    _ => (false, lower),
                };
                parse_test(&body).map(|test| Term { negated, test })
            })
            .collect();
        Self { terms }
    }

    /// The port to select when the query is exactly one port number.
    pub fn exact_port(&self) -> Option<u16> {
        match self.terms.as_slice() {
            [Term {
                negated: false,
                test: Test::Digits(digits),
            }] => digits.parse().ok(),
            [Term {
                negated: false,
                test: Test::Ports(low, high),
            }] if low == high => Some(*low),
            _ => None,
        }
    }

    /// Whether `entry` satisfies every term.
    pub fn matches(&self, entry: &PortEntry) -> bool {
        self.terms
            .iter()
            .all(|term| term.test.matches(entry) != term.negated)
    }
}

fn parse_test(body: &str) -> Option<Test> {
    if let Some((key, value)) = body.split_once(':') {
        if key.is_empty() {
            return digits_or_text(value);
        }
        if value.is_empty() {
            // Still typing the value: ignore the term rather than match nothing.
            return None;
        }
        let field = match key {
            "port" => {
                let single = || value.parse().ok().map(|port| Test::Ports(port, port));
                return port_spec(value)
                    .or_else(single)
                    .or_else(|| Some(Test::Text(body.to_owned())));
            }
            "pid" => return Some(value.parse().map_or(Test::Text(body.to_owned()), Test::Pid)),
            "is" => {
                return Some(match value {
                    "dev" => Test::Is(Flag::Dev),
                    "admin" | "elevated" => Test::Is(Flag::Admin),
                    "system" | "sys" => Test::Is(Flag::System),
                    _ => Test::Text(body.to_owned()),
                })
            }
            "kind" | "k" | "tag" => Field::Kind,
            "project" | "p" => Field::Project,
            "proc" | "process" | "pr" => Field::Process,
            "cmd" | "command" => Field::Command,
            "path" | "dir" => Field::Path,
            _ => return Some(Test::Text(body.to_owned())),
        };
        return Some(Test::Field(field, value.to_owned()));
    }
    port_spec(body).or_else(|| digits_or_text(body))
}

/// `3000-3999`, `>8000`, `>=8000`, `<1024`, `<=1024`.
fn port_spec(text: &str) -> Option<Test> {
    let num = |s: &str| s.parse::<u16>().ok();
    if let Some((low, high)) = text.split_once('-') {
        let (low, high) = (num(low)?, num(high)?);
        return Some(Test::Ports(low.min(high), low.max(high)));
    }
    if let Some(rest) = text.strip_prefix(">=") {
        return Some(Test::Ports(num(rest)?, u16::MAX));
    }
    if let Some(rest) = text.strip_prefix("<=") {
        return Some(Test::Ports(0, num(rest)?));
    }
    if let Some(rest) = text.strip_prefix('>') {
        return Some(Test::Ports(num(rest)?.saturating_add(1), u16::MAX));
    }
    if let Some(rest) = text.strip_prefix('<') {
        return Some(Test::Ports(0, num(rest)?.saturating_sub(1)));
    }
    None
}

fn digits_or_text(text: &str) -> Option<Test> {
    if text.is_empty() {
        None
    } else if text.chars().all(|c| c.is_ascii_digit()) {
        Some(Test::Digits(text.to_owned()))
    } else {
        Some(Test::Text(text.to_owned()))
    }
}

impl Test {
    fn matches(&self, entry: &PortEntry) -> bool {
        match self {
            Test::Text(text) => {
                entry.port.to_string().contains(text.as_str())
                    || [
                        Field::Kind,
                        Field::Project,
                        Field::Process,
                        Field::Command,
                        Field::Path,
                    ]
                    .into_iter()
                    .any(|field| field_matches(entry, field, text))
            }
            Test::Digits(digits) => {
                entry.port.to_string().contains(digits.as_str())
                    || digits.parse::<u32>() == Ok(entry.pid)
            }
            Test::Ports(low, high) => (*low..=*high).contains(&entry.port),
            Test::Pid(pid) => entry.pid == *pid,
            Test::Field(field, value) => field_matches(entry, *field, value),
            Test::Is(Flag::Dev) => !entry.is_system && !matches!(entry.kind, Kind::Unknown),
            Test::Is(Flag::Admin) => entry.needs_elevation,
            Test::Is(Flag::System) => entry.is_system,
        }
    }
}

fn field_matches(entry: &PortEntry, field: Field, needle: &str) -> bool {
    let has = |hay: &str| hay.to_lowercase().contains(needle);
    match field {
        Field::Kind => {
            entry.kind.tag().is_some_and(has)
                || (entry.kind != Kind::Unknown && has(entry.kind.label()))
        }
        // A container stands in for a project: its name and image match too.
        Field::Project => {
            entry.project.as_ref().is_some_and(|p| has(&p.name))
                || entry
                    .container
                    .as_ref()
                    .is_some_and(|c| has(&c.name) || has(&c.image))
        }
        Field::Process => has(&entry.process_name),
        Field::Command => entry.cmdline.iter().any(|arg| has(arg)),
        Field::Path => [
            entry.project.as_ref().map(|p| p.root.as_path()),
            entry.cwd.as_deref(),
            entry.exe.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(|path| has(&path.to_string_lossy())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use sikandar_core::{Manifest, Project, Protocol};

    fn entry(port: u16, pid: u32, kind: Kind, project: Option<&str>) -> PortEntry {
        PortEntry {
            port,
            protocol: Protocol::Tcp,
            addresses: Vec::new(),
            pid,
            start_time: 1,
            process_name: "node.exe".to_owned(),
            exe: Some(PathBuf::from(r"C:\Program Files\nodejs\node.exe")),
            cmdline: vec!["node".to_owned(), "vite.js".to_owned(), "--port".to_owned()],
            cwd: None,
            kind,
            project: project.map(|name| Project {
                name: name.to_owned(),
                root: PathBuf::from(format!(r"C:\src\{name}")),
                manifest: Manifest::PackageJson,
            }),
            container: None,
            is_system: false,
            needs_elevation: false,
            memory_bytes: 0,
            cpu_percent: 0.0,
        }
    }

    fn hits(query: &str, e: &PortEntry) -> bool {
        Query::parse(query).matches(e)
    }

    #[test]
    fn free_text_searches_every_field() {
        let e = entry(5173, 42, Kind::Vite, Some("roomies-web"));
        for q in [
            "", "517", ":5173", "ROOMIES", "vite", "node", "--port", "src", "nodejs", "42",
        ] {
            assert!(hits(q, &e), "{q}");
        }
        assert!(!hits("postgres", &e));
        assert!(!hits("43", &e));
    }

    #[test]
    fn all_terms_must_match_and_minus_excludes() {
        let e = entry(5173, 1, Kind::Vite, Some("roomies-web"));
        assert!(hits("vite roomies", &e));
        assert!(!hits("vite billing", &e));
        assert!(!hits("-vite", &e));
        assert!(hits("-java", &e));
        assert!(hits("-", &e), "a lone dash is ignored while typing");
    }

    #[test]
    fn port_ranges_and_comparisons() {
        let e = entry(5173, 1, Kind::Vite, None);
        for q in [
            "5000-5999",
            "5999-5000",
            ">5000",
            ">=5173",
            "<=5173",
            "<6000",
            "port:5173",
        ] {
            assert!(hits(q, &e), "{q}");
        }
        for q in [">5173", "<5173", "3000-3999", "port:517"] {
            assert!(!hits(q, &e), "{q}");
        }
    }

    #[test]
    fn fields_only_look_at_their_field() {
        let e = entry(5173, 77, Kind::Vite, Some("roomies-web"));
        assert!(hits("kind:vite", &e));
        assert!(hits("k:vite", &e));
        assert!(!hits("kind:node", &e), "process name is not the kind");
        assert!(hits("proc:node", &e));
        assert!(hits("p:roomies", &e));
        assert!(!hits("project:vite", &e));
        assert!(hits("pid:77", &e));
        assert!(!hits("pid:7", &e));
        assert!(hits("cmd:vite.js", &e));
        assert!(hits(r"path:c:\src", &e));
        assert!(hits("kind:", &e), "an empty value is ignored while typing");
    }

    #[test]
    fn flags() {
        let mut e = entry(5173, 1, Kind::Vite, None);
        assert!(hits("is:dev", &e));
        assert!(!hits("is:admin", &e));
        e.needs_elevation = true;
        e.is_system = true;
        e.kind = Kind::Unknown;
        assert!(hits("is:admin is:system -is:dev", &e));
    }

    #[test]
    fn exact_port_only_for_a_single_number() {
        assert_eq!(Query::parse("5173").exact_port(), Some(5173));
        assert_eq!(Query::parse(":5173").exact_port(), Some(5173));
        assert_eq!(Query::parse("port:5173").exact_port(), Some(5173));
        assert_eq!(Query::parse("5173 vite").exact_port(), None);
        assert_eq!(Query::parse("-5173").exact_port(), None);
        assert_eq!(Query::parse("99999").exact_port(), None);
        assert_eq!(Query::parse("   "), Query::default());
    }
}
