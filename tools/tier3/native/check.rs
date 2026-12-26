//! Check the serial evidence for the native package trials in vtium/vtium#572.
//! Run the guests with --drive or check existing logs against build manifests.

#![forbid(unsafe_code)]

use std::{env, fs, path::Path, process::ExitCode};

mod drive;
#[cfg(test)]
mod tests;

/// One package file of a build, read from a line of its SHA256SUMS.
struct Package {
    name: String,
    version: String,
    any: bool,
    sum: String,
}

/// The packages of one build. The packaging repositories' own tests use this name.
struct Pair {
    native: String,
    upstream: String,
    sums: Vec<String>,
    packages: Vec<Package>,
}

/// Split NAME-VERSION-REVISION-ARCHITECTURE.pkg.tar.zst into its name, full
/// version and architecture.
fn arch_file(file: &str) -> Option<[&str; 3]> {
    let (stem, arch) = file.strip_suffix(".pkg.tar.zst")?.rsplit_once('-')?;
    let (source, _) = stem.rsplit_once('-')?;
    let (name, _) = source.rsplit_once('-')?;
    Some([name, &stem[name.len() + 1..], arch])
}

/// Split NAME_VERSION_ARCHITECTURE.deb into its three parts.
fn debian_file(file: &str) -> Option<[&str; 3]> {
    let mut parts = file.strip_suffix(".deb")?.split('_');
    let found = [parts.next()?, parts.next()?, parts.next()?];
    parts.next().is_none().then_some(found)
}

impl Package {
    fn read(line: &str, split: fn(&str) -> Option<[&str; 3]>) -> Option<Self> {
        let (hash, file) = line.split_once("  ")?;
        let [name, version, arch] = split(file)?;
        // The guest lists the digests of vtium*, so each name begins with vtium.
        let good = is_digest(hash)
            && (name == "vtium" || name.starts_with("vtium-"))
            && name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
            && version.starts_with(|c: char| c.is_ascii_digit())
            && version
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".~+-".contains(&c))
            && ["any", "x86_64", "all", "amd64"].contains(&arch);
        good.then(|| Self {
            name: name.into(),
            version: version.into(),
            any: matches!(arch, "any" | "all"),
            sum: line.into(),
        })
    }

    /// What the package manager prints when it is done with this package.
    fn result(&self, os: &str, phase: &str, old: &Pair) -> String {
        let before = old
            .packages
            .iter()
            .find(|p| phase == "live" && p.name == self.name);
        let same = before.is_some_and(|p| p.version == self.version);
        let Self { name, version, .. } = self;
        match (os, phase) {
            ("arch", "remove") => format!("removing {name}"),
            ("arch", _) if same => format!("reinstalling {name}"),
            ("arch", _) if before.is_some() => format!("upgrading {name}"),
            ("arch", _) => format!("installing {name}"),
            (_, "remove") => format!("Removing {name} ({version}) ..."),
            // apt leaves an installed package alone when its version stays.
            _ if same => format!("{name} is already the newest version ({version})."),
            _ => format!("Setting up {name} ({version}) ..."),
        }
    }
}

fn is_digest(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Read a finished step of pacman or apt, in the form that `Package::result` gives.
fn finished(os: &str, line: &str) -> Option<String> {
    if os != "arch" {
        let done = (line.starts_with("Setting up ") || line.starts_with("Removing "))
            && line.ends_with(") ...")
            || line.contains(" is already the newest version (");
        return done.then(|| line.into());
    }
    let fields: Vec<_> = line.split_whitespace().collect();
    let [count, verb, name, .., "100%"] = fields.as_slice() else {
        return None;
    };
    let (n, of) = count
        .strip_prefix('(')?
        .strip_suffix(')')?
        .split_once('/')?;
    let (n, of) = (n.parse::<u32>().ok()?, of.parse::<u32>().ok()?);
    let verbs = [
        "installing",
        "upgrading",
        "reinstalling",
        "downgrading",
        "removing",
    ];
    ((1..=of).contains(&n) && verbs.contains(verb)).then(|| format!("{verb} {name}"))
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
        let (upstream, packages) = match os {
            "arch" => (
                source.replace("alpha.", "-alpha."),
                Self::packages(manifest, arch_file)?,
            ),
            "debian" => (
                source.replace('~', "-"),
                Self::packages(manifest, debian_file)?,
            ),
            _ => return Err("expected arch or debian".into()),
        };
        let find = |name| packages.iter().find(|p| p.name == name);
        if find("vtium").is_none_or(|p| p.version != native) {
            return Err(format!("SHA256SUMS has no vtium at {native}"));
        }
        // vtium-terminfo comes from vtium's own source. On Arch its recipe
        // has a package revision of its own.
        if find("vtium-terminfo")
            .is_none_or(|p| !p.any || p.version.rsplit_once('-').is_none_or(|(v, _)| v != source))
        {
            return Err(format!("SHA256SUMS has no vtium-terminfo of {source}"));
        }
        let mut sums: Vec<_> = manifest.lines().map(str::to_owned).collect();
        sums.sort();
        Ok(Self {
            native: native.into(),
            upstream: format!("vtium {upstream}"),
            sums,
            packages,
        })
    }

    fn packages(
        manifest: &str,
        split: fn(&str) -> Option<[&str; 3]>,
    ) -> Result<Vec<Package>, String> {
        let mut packages: Vec<Package> = Vec::new();
        for line in manifest.lines() {
            let package = Package::read(line, split)
                .ok_or_else(|| format!("not a vtium package in SHA256SUMS: {line}"))?;
            if packages.iter().any(|p| p.name == package.name) {
                return Err(format!("SHA256SUMS names {} twice", package.name));
            }
            packages.push(package);
        }
        Ok(packages)
    }

    /// apt compares versions alone. It would keep the installed package and
    /// never try a new file of the same version.
    fn follows(&self, os: &str, old: &Self) -> Result<(), String> {
        if self.native == old.native {
            return Err("the upgrade needs two different package versions".into());
        }
        let changed = self.packages.iter().find(|new| {
            let same = |p: &&Package| p.name == new.name && p.version == new.version;
            old.packages
                .iter()
                .find(same)
                .is_some_and(|p| p.sum != new.sum)
        });
        match changed {
            Some(p) if os != "arch" => Err(format!(
                "{} {} differs from the earlier build of the same version",
                p.name, p.version
            )),
            _ => Ok(()),
        }
    }

    fn transaction(&self, os: &str, phase: &str, old: &Self, lines: &[&str]) -> Result<(), String> {
        let mut hashes = Vec::new();
        let mut done = Vec::new();
        for &line in lines {
            if line
                .split_once("  ")
                .is_some_and(|(hash, _)| is_digest(hash))
            {
                if !done.is_empty() {
                    return Err("package digest follows transaction".into());
                }
                hashes.push(line);
            }
            done.extend(finished(os, line));
        }
        hashes.sort();
        if phase != "remove" && hashes != self.sums {
            return Err("guest packages differ from SHA256SUMS".into());
        }
        let mut expected: Vec<_> = self
            .packages
            .iter()
            .map(|p| p.result(os, phase, old))
            .collect();
        expected.sort();
        done.sort();
        if done != expected {
            return Err(format!(
                "the {phase} transaction differs from SHA256SUMS: expected {expected:?}, found {done:?}"
            ));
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
            pair.transaction(os, phase, old, &lines[..at(&pair.upstream)?])
        }
        "remove" => {
            let end = at("A18-REMOVED")?;
            if end + 1 != at("A18-PASS")? || end <= id {
                return Err("missing final unit check".into());
            }
            let boot = &lines[id + 1..end];
            pair.transaction(os, phase, old, &boot[saved_look(boot)?..])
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
            new.transaction(os, phase, old, &transaction[..end])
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
    new.follows(os, &old)?;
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
