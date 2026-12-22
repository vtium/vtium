//! Check the serial evidence for the native package trials in vtium/vtium#572.
//! Run the guests with --drive or check existing logs against build manifests.

#![forbid(unsafe_code)]

use std::{env, fs, path::Path, process::ExitCode};

mod drive;
#[cfg(test)]
mod tests;

struct Pair {
    native: String,
    upstream: String,
    sums: Vec<String>,
}

impl Pair {
    fn read(os: &str, native: &str, manifest: &str) -> Result<Self, String> {
        let (source, revision) = native.rsplit_once('-').ok_or("missing package revision")?;
        if source.is_empty()
            || !source
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".~".contains(&c))
            || revision.parse::<u32>().unwrap_or(0) == 0
        {
            return Err("invalid package version".into());
        }
        let (upstream, files) = match os {
            "arch" => (
                source.replace("alpha.", "-alpha."),
                [
                    format!("vtium-{native}-x86_64.pkg.tar.zst"),
                    format!("vtium-terminfo-{native}-any.pkg.tar.zst"),
                ],
            ),
            "debian" => (
                source.replace('~', "-"),
                [
                    format!("vtium_{native}_amd64.deb"),
                    format!("vtium-terminfo_{native}_all.deb"),
                ],
            ),
            _ => return Err("expected arch or debian".into()),
        };
        let mut sums: Vec<_> = manifest.lines().map(str::to_owned).collect();
        sums.sort();
        if sums.len() != 2
            || !files.iter().all(|file| {
                sums.iter().any(|s| {
                    s.split_once("  ").is_some_and(|(hash, name)| {
                        name == file
                            && hash.len() == 64
                            && hash.bytes().all(|b| b.is_ascii_hexdigit())
                    })
                })
            })
        {
            return Err(format!(
                "expected SHA256SUMS for both {os} packages at {native}"
            ));
        }
        Ok(Self {
            native: native.into(),
            upstream: format!("vtium {upstream}"),
            sums,
        })
    }

    fn transaction(&self, os: &str, phase: &str, lines: &[&str]) -> Result<(), String> {
        let mut hashes = Vec::new();
        let mut completed = Vec::new();
        let action = match phase {
            "live" => "upgrading",
            "remove" => "removing",
            _ => "installing",
        };
        for &line in lines {
            if let Some((hash, _)) = line.split_once("  ") {
                if hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                    if !completed.is_empty() {
                        return Err("package digest follows transaction".into());
                    }
                    hashes.push(line);
                }
            }
            for name in ["vtium", "vtium-terminfo"] {
                let done = if os == "arch" {
                    let fields: Vec<_> = line.split_whitespace().collect();
                    matches!(fields.as_slice(),
                        ["(1/2)" | "(2/2)", verb, pkg, .., "100%"]
                            if *verb == action && *pkg == name)
                } else {
                    let verb = if phase == "remove" {
                        "Removing"
                    } else {
                        "Setting up"
                    };
                    line == format!("{verb} {name} ({}) ...", self.native)
                };
                if done {
                    completed.push(name);
                }
            }
        }
        hashes.sort();
        if phase != "remove" && hashes != self.sums {
            return Err("guest packages differ from SHA256SUMS".into());
        }
        completed.sort();
        if completed != ["vtium", "vtium-terminfo"] {
            return Err(format!("missing or repeated {action} result"));
        }
        Ok(())
    }
}

// Each event appears once, including when two boots have been concatenated.
fn position(lines: &[&str], name: &str, matches: impl Fn(&str) -> bool) -> Result<usize, String> {
    let mut found = lines.iter().enumerate().filter(|(_, s)| matches(s));
    let (i, _) = found.next().ok_or_else(|| format!("missing {name}"))?;
    if found.next().is_some() {
        return Err(format!("repeated {name}"));
    }
    Ok(i)
}

fn pid(s: &str) -> bool {
    s.parse::<u32>().is_ok_and(|n| n > 1)
}

const SAVED: [&str; 2] = [
    "/etc/vtium/vtium.conf: OK",
    "/etc/vtium/fonts/trial-glass.vtfrit: OK",
];

// The guest checks both saved files before it exercises an upgraded system.
fn saved_look(lines: &[&str]) -> Result<usize, String> {
    let start = position(lines, "saved configuration", |s| s == SAVED[0])?;
    if !lines[start..].starts_with(&SAVED) {
        return Err("missing or changed font set".into());
    }
    Ok(start + SAVED.len())
}

fn shell_row(rows: &[&str], getty: bool) -> Result<usize, String> {
    let vt = if getty {
        "foreground tty1"
    } else {
        "foreground tty3"
    };
    if rows.first() != Some(&vt) {
        return Err(format!("expected {vt}"));
    }
    position(rows, "tester login shell", |s| {
        let fields = s.split_whitespace().collect::<Vec<_>>();
        let ["tester", p, _, tty, "-bash"] = fields.as_slice() else {
            return false;
        };
        let on_terminal = if getty {
            *tty == "tty1"
        } else {
            tty.strip_prefix("pts/")
                .is_some_and(|n| n.parse::<u32>().is_ok())
        };
        pid(p) && on_terminal
    })
}

#[derive(PartialEq)]
struct Login<'a> {
    console: &'a str,
    login: &'a str,
    shell: &'a str,
    tty: &'a str,
}

// Every console can have a login process. Follow the parent IDs from
// the shell to login and from login to the console that owns tty3.
fn login<'a>(rows: &[&'a str], user: usize) -> Result<Login<'a>, String> {
    let fields = rows[user].split_whitespace().collect::<Vec<_>>();
    let (shell, login, tty) = (fields[1], fields[2], fields[3]);
    let row = position(rows, "tester login process", |s| {
        matches!(s.split_whitespace().collect::<Vec<_>>().as_slice(),
            ["root", p, _, _, "login", "--", "tester"] if *p == login && pid(p))
    })?;
    let console = rows[row].split_whitespace().nth(2).unwrap_or_default();
    position(rows, "tty3 console for tester", |s| {
        matches!(s.split_whitespace().collect::<Vec<_>>().as_slice(),
            ["root", p, _, _, "/usr/bin/vtium", "--vt=tty3", ..] if *p == console && pid(p))
    })?;
    Ok(Login {
        console,
        login,
        shell,
        tty,
    })
}

fn verify(
    os: &str,
    phase: &str,
    run: &str,
    old: &Pair,
    new: &Pair,
    text: &str,
) -> Result<(), String> {
    // pacman updates its progress bar with CR and restores the cursor without a newline.
    let lines: Vec<_> = text
        .split(['\r', '\n'])
        .map(|l| l.strip_prefix("\x1b[?25h").unwrap_or(l))
        .filter(|l| !l.is_empty())
        .collect();
    if lines
        .iter()
        .any(|s| s.starts_with("/etc/vtium/") && s.contains(": FAILED"))
    {
        return Err("saved look checksum failed".into());
    }
    let run_marker = format!("A18-RUN {run} {phase}");
    let mut expected = vec!["A18-SETUP", &run_marker];
    if matches!(phase, "login" | "live" | "getty") {
        expected.extend(["A18-READY", "A18-SHELL"]);
    }
    if phase == "live" {
        expected.push("A18-UPGRADED");
    }
    if phase == "remove" {
        expected.push("A18-REMOVED");
    }
    expected.push("A18-PASS");
    if text.contains("A18-FAIL")
        || lines.first() != Some(&"A18-SETUP")
        || lines.last() != Some(&"A18-PASS")
        || !lines
            .iter()
            .copied()
            .filter(|s| s.starts_with("A18-"))
            .eq(expected)
    {
        return Err("wrong run, failure, or incomplete event sequence".into());
    }
    let id = position(&lines, "guest OS", |s| s.starts_with("ID="))?;
    if id < position(&lines, "run marker", |s| s == run_marker)? || lines[id] != format!("ID={os}")
    {
        return Err("wrong distribution".into());
    }
    let at = |name: &str| position(&lines, name, |s| s == name);
    let version = |s: &str| {
        s.strip_prefix("vtium ")
            .is_some_and(|n| n.starts_with(|c: char| c.is_ascii_digit()))
    };
    let versions: Vec<_> = lines.iter().copied().filter(|s| version(s)).collect();
    let pair = if phase == "old" { old } else { new };
    match phase {
        "install" | "old" => {
            if versions != [&pair.upstream] || at(&pair.upstream)? >= at("enabled")? {
                return Err("wrong installed version or disabled unit".into());
            }
            pair.transaction(os, phase, &lines[..at(&pair.upstream)?])
        }
        "remove" => {
            let end = at("A18-REMOVED")?;
            if end + 1 != at("A18-PASS")? || end <= id {
                return Err("missing final unit check".into());
            }
            let boot = &lines[id + 1..end];
            pair.transaction(os, phase, &boot[saved_look(boot)?..])
        }
        "live" | "login" | "getty" => {
            let ready = at("A18-READY")?;
            let shell = at("A18-SHELL")?;
            let rows = &lines[ready + 1..shell];
            let user = shell_row(rows, phase == "getty")?;
            if phase == "live" || (phase == "login" && run.ends_with("-upgrade")) {
                if id >= ready {
                    return Err("missing guest identity before login".into());
                }
                saved_look(&lines[id + 1..ready])?;
                // After ps the guest prints Shift+2, stty size and both checksum results.
                // The first driver printed both keyboard and size results twice.
                let mut probe = &rows[user + 1..];
                while let [row, rest @ ..] = probe {
                    if row.split_whitespace().nth(4).is_none() {
                        break;
                    }
                    probe = rest;
                }
                if !matches!(
                    probe.strip_suffix(&SAVED),
                    Some(["\"", "32 102"] | ["\"", "32 102", "\"", "32 102"])
                ) {
                    return Err("wrong keyboard, terminal size, or saved look".into());
                }
            }
            let unit = if phase == "getty" {
                "getty@tty1.service"
            } else {
                "vtium@tty3.service"
            };
            position(&lines[..ready], unit, |s| {
                s.split_whitespace()
                    .take(4)
                    .eq([unit, "loaded", "active", "running"])
            })?;
            if phase == "getty" {
                return Ok(());
            }
            let session = login(rows, user)?;
            if phase == "login" {
                return Ok(());
            }
            let before = position(&lines, "before upgrade", |s| {
                s.starts_with("before upgrade ")
            })?;
            let after = position(&lines, "after upgrade", |s| s.starts_with("after upgrade "))?;
            let keep = at("# keep this on upgrade")?;
            let upgraded = at("A18-UPGRADED")?;
            if versions != [&old.upstream, &new.upstream]
                || !lines[..ready].contains(&old.upstream.as_str())
                || !(shell < before && before < keep && keep < upgraded && upgraded < after)
            {
                return Err("wrong upgrade order, version, or configuration".into());
            }
            if lines[keep + 1..upgraded] != SAVED {
                return Err("saved look missing or changed after upgrade".into());
            }
            let next = &lines[upgraded + 1..after];
            let ids = format!(
                "upgrade console={} shell={}",
                session.console, session.shell
            );
            if session != login(next, shell_row(next, false)?)?
                || lines[before] != format!("before {ids}")
                || lines[after] != format!("after {ids}")
            {
                return Err("login, shell, or console changed during upgrade".into());
            }
            // A revision-only upgrade reports the same upstream version twice.
            let transaction = &lines[before + 1..keep];
            let end = position(transaction, "new version", |s| s == new.upstream)?;
            new.transaction(os, phase, &transaction[..end])
        }
        _ => Err("unknown phase".into()),
    }
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

const PHASES: [(&str, &[&str]); 2] = [
    ("clean", &["install", "login"]),
    ("upgrade", &["old", "live", "login", "remove", "getty"]),
];

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "--drive") {
        return drive::run(&args[1..]);
    }
    let [os, run, clean, upgrade, prev, prev_sums, next, next_sums] = args.as_slice() else {
        return Err(
            "usage: check arch|debian RUN CLEAN UPGRADE OLD_VERSION OLD_SUMS NEW_VERSION NEW_SUMS"
                .into(),
        );
    };
    if run.is_empty()
        || !run
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err("invalid run ID".into());
    }
    let old = Pair::read(os, prev, &read(Path::new(prev_sums))?)?;
    let new = Pair::read(os, next, &read(Path::new(next_sums))?)?;
    if prev == next {
        return Err("the upgrade needs two different package versions".into());
    }
    for ((name, phases), dir) in PHASES.into_iter().zip([clean, upgrade]) {
        for &phase in phases {
            let path = Path::new(dir).join(phase).join("events.log");
            verify(
                os,
                phase,
                &format!("{run}-{name}"),
                &old,
                &new,
                &read(&path)?,
            )
            .map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    println!("{os} run {run} passed clean installation, upgrade from {prev} to {next}, removal and getty login");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
