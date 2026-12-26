use super::*;

fn packages(os: &str, v: &str) -> String {
    let a = "a".repeat(64);
    let b = "b".repeat(64);
    if os == "arch" {
        format!("{a}  vtium-{v}-x86_64.pkg.tar.zst\n{b}  vtium-terminfo-{v}-any.pkg.tar.zst\n")
    } else {
        format!("{a}  vtium_{v}_amd64.deb\n{b}  vtium-terminfo_{v}_all.deb\n")
    }
}

fn pair(os: &str, v: &str) -> Pair {
    Pair::read(os, v, &packages(os, v)).unwrap()
}

fn check(phase: &str, text: &str) -> Result<(), String> {
    verify(
        "arch",
        phase,
        "job-42",
        &pair("arch", "0.2.0-1"),
        &pair("arch", "0.3.0-2"),
        text,
    )
}

const LOOK: &str = "/etc/vtium/vtium.conf: OK\n/etc/vtium/fonts/trial-glass.vtfrit: OK\n";
const GRID: &str = "\"\n32 102\n";

const LOGIN: &str = "foreground tty3
root 100 1 ? /usr/bin/vtium --vt=tty1 --no-switchvt
root 101 1 ? /usr/bin/vtium --vt=tty3 --no-switchvt
root 109 101 ? login -- tester
tester 111 109 pts/0 -bash
";

fn live() -> String {
    format!(
        "A18-SETUP
A18-RUN job-42 live
ID=arch
{LOOK}vtium@tty3.service loaded active running
vtium 0.2.0
A18-READY
{LOGIN}{GRID}{LOOK}A18-SHELL
before upgrade console=101 shell=111
{}(1/2) upgrading vtium-terminfo      [#] 100%\r
(2/2) upgrading vtium [#] 100%\r
\x1b[?25hvtium 0.3.0
features bidi
# keep this on upgrade
{LOOK}A18-UPGRADED
{LOGIN}after upgrade console=101 shell=111
A18-PASS
",
        packages("arch", "0.3.0-2")
    )
}

#[test]
fn follows_the_live_shell_across_the_transaction() {
    check("live", &live()).unwrap();
    let retry = live().replace("0.2.0", "0.3.0");
    let old = pair("arch", "0.3.0-1");
    let new = pair("arch", "0.3.0-2");
    verify("arch", "live", "job-42", &old, &new, &retry).unwrap();
    assert!(verify(
        "arch",
        "live",
        "job-42",
        &old,
        &new,
        &retry.replace("0.3.0-2", "0.3.0-1")
    )
    .is_err());
}

#[test]
fn rejects_a_login_on_another_console_before_or_after_upgrade() {
    let good = live();
    for (offset, _) in good.match_indices(LOGIN) {
        for (from, to) in [
            ("109 101", "109 100"),
            ("111 109", "111 100"),
            ("foreground tty3", "foreground tty1"),
            ("foreground tty3", ""),
            ("login -- tester", "login -- guest"),
            ("pts/0", "pts/2"),
        ] {
            let mut bad = good.clone();
            bad.replace_range(offset..offset + LOGIN.len(), &LOGIN.replace(from, to));
            assert!(check("live", &bad).is_err(), "accepted {to:?} at {offset}");
        }
    }
}

#[test]
fn rejects_crossed_runs_and_incomplete_or_changed_upgrades() {
    for (from, to) in [
        ("job-42", "job-41"),
        (
            "A18-RUN job-42 live\nID=arch",
            "ID=arch\nA18-RUN job-42 live",
        ),
        ("A18-PASS", "installation: A18-FAIL\nA18-PASS"),
        ("job-42 live", "job-42 install"),
        ("ID=arch", "ID=debian"),
        ("A18-PASS", "A18-FAIL\nA18-PASS"),
        ("A18-PASS", "A18-PASS\nA18-PASS"),
        ("A18-PASS", ""),
        ("after upgrade console=101", "after upgrade console=112"),
        (
            "after upgrade console=101 shell=111",
            "after upgrade console=101 shell=113",
        ),
        ("tester 111", "tester 121"),
        ("tty3", "tty2"),
        ("pts/0", "pts/not-a-pty"),
        ("vtium 0.3.0", "vtium 0.2.0"),
        ("aaaaaaaa", "caaaaaaa"),
        ("0.3.0-2-any", "0.3.0-1-any"),
        ("100%", "0%"),
        ("# keep this on upgrade", ""),
        ("A18-UPGRADED", ""),
        ("A18-READY", "A18-SHELL"),
        ("A18-SHELL", "A18-SHELL\nA18-READY"),
    ] {
        let bad = live().replace(from, to);
        assert_ne!(bad, live());
        assert!(check("live", &bad).is_err(), "{from} -> {to}");
    }
}

#[test]
fn verifies_debian_versions_and_the_package_pair() {
    let version = "0.3.0~alpha.1-2";
    let new = pair("debian", version);
    let old = pair("debian", "0.3.0~alpha.1-1");
    let install = format!(
        "A18-SETUP
A18-RUN job install
ID=debian
{}Setting up vtium-terminfo ({version}) ...
Setting up vtium ({version}) ...
vtium 0.3.0-alpha.1
enabled
A18-PASS
",
        packages("debian", version)
    );
    let run = |text: &str| verify("debian", "install", "job", &old, &new, text);
    run(&install).unwrap();
    assert!(run(&install.replace("ID=debian", "ID=debian\nA18-FAIL")).is_err());
    assert!(run(&install.replace(
        "Setting up vtium (0.3.0~alpha.1-2)",
        "Setting up vtium (0.3.0~alpha.1-1)"
    ))
    .is_err());
    assert!(run(&install.replace("enabled", "disabled")).is_err());
    let sums = packages("debian", version);
    for bad in [
        String::new(),
        sums.replace("aaaa", "zzzz"),
        sums.replace("_all", "_amd64"),
        sums.repeat(2),
    ] {
        assert!(Pair::read("debian", version, &bad).is_err());
    }
}

#[test]
fn checks_the_return_to_getty_and_the_login_terminal() {
    let getty = "A18-SETUP
A18-RUN job-42 getty
ID=arch
  getty@tty1.service loaded active running Getty on tty1
A18-READY
foreground tty1
tester 101 99 tty1 -bash
A18-SHELL
A18-PASS
";
    check("getty", getty).unwrap();
    assert!(check("getty", &getty.replace("tty1 -bash", "pts/0 -bash")).is_err());
    assert!(check("getty", &getty.replace("active running", "inactive dead")).is_err());
    let login = getty
        .replace("getty", "login")
        .replace("login@tty1", "vtium@tty3")
        .replace("foreground tty1\ntester 101 99 tty1 -bash\n", LOGIN);
    check("login", &login).unwrap();
    assert!(check("login", &login.replace("vtium@tty3", "vtium@tty2")).is_err());
    assert!(check("login", &login.replace("109 101", "109 100")).is_err());
}

#[test]
fn requires_a_successful_unit_check_after_removal() {
    let remove = format!(
        "A18-SETUP
A18-RUN job-42 remove
ID=arch
{LOOK}(1/2) removing vtium [#] 100%
(2/2) removing vtium-terminfo [#] 100%
A18-REMOVED
A18-PASS
"
    );
    check("remove", &remove).unwrap();
    for line in ["", "Failed to list unit files", "vtium@.service enabled"] {
        assert!(check("remove", &remove.replace("A18-REMOVED", line)).is_err());
    }
    assert!(check("remove", &remove.replace(LOOK, "")).is_err());
    assert!(check("remove", &remove.replace("vtium-terminfo", "vtium")).is_err());
}

#[test]
fn checks_the_saved_look_at_each_upgrade_step() {
    let login = format!(
        "A18-SETUP
A18-RUN job-42-upgrade login
ID=arch
{LOOK}vtium@tty3.service loaded active running
A18-READY
{LOGIN}{GRID}{LOOK}A18-SHELL
A18-PASS
"
    );
    for (phase, text) in [
        ("live", live().replace("job-42", "job-42-upgrade")),
        ("login", login),
    ] {
        let run = |log: &str| {
            verify(
                "arch",
                phase,
                "job-42-upgrade",
                &pair("arch", "0.2.0-1"),
                &pair("arch", "0.3.0-2"),
                log,
            )
        };
        run(&text).unwrap();
        for (offset, _) in text.match_indices(LOOK) {
            for replacement in [
                "",
                &LOOK.replacen("OK", "FAILED", 1),
                &format!("/etc/vtium/vtium.conf: FAILED\n{LOOK}"),
                &LOOK.replace("vtfrit: OK", "vtfrit: FAILED"),
            ] {
                let mut bad = text.clone();
                bad.replace_range(offset..offset + LOOK.len(), replacement);
                assert!(
                    run(&bad).is_err(),
                    "{phase} accepted {replacement:?} at {offset}"
                );
            }
        }
        // The first guest printed the grid twice.
        let twice = text.replace(GRID, &GRID.repeat(2));
        run(&twice).unwrap();
        for result in [&text, &twice] {
            for (from, to) in [("32 102", "25 80"), ("\"\n32", "@\n32")] {
                assert!(
                    run(&result.replacen(from, to, 1)).is_err(),
                    "{phase} accepted {to}"
                );
            }
        }
    }
}

// The packages of a download for Arch from alpha 19 on. The configuration
// tool and the tools have versions of their own.
fn suite(v: &str, config: &str) -> String {
    let tools = "0.1.0alpha.19-1";
    [
        ("vtium", v, "any"),
        ("vtium-config", config, "x86_64"),
        ("vtium-console", v, "x86_64"),
        ("vtium-terminfo", v, "any"),
        ("vtium-tools", tools, "x86_64"),
        ("vtium-tools-vt", tools, "any"),
    ]
    .iter()
    .zip('a'..)
    .map(|((name, version, arch), digit)| {
        let hash = digit.to_string().repeat(64);
        format!("{hash}  {name}-{version}-{arch}.pkg.tar.zst\n")
    })
    .collect()
}

#[test]
fn takes_the_packages_from_the_checksum_list() {
    let sums = [
        suite("0.2.0-1", "0.1.0alpha.19-1"),
        suite("0.3.0-2", "0.1.0alpha.19-2"),
    ];
    let old = Pair::read("arch", "0.2.0-1", &sums[0]).unwrap();
    let new = Pair::read("arch", "0.3.0-2", &sums[1]).unwrap();
    new.follows("arch", &old).unwrap();
    let install = format!(
        "A18-SETUP
A18-RUN job-42 install
ID=arch
{}(6/6) checking keys in keyring [#] 100%
(1/6) installing vtium-terminfo [#] 100%
(2/6) installing vtium-console [#] 100%
(3/6) installing vtium-config [#] 100%
(4/6) installing vtium-tools [#] 100%
(5/6) installing vtium-tools-vt [#] 100%
(6/6) installing vtium [#] 100%
(1/3) Reloading system manager configuration...
vtium 0.3.0
enabled
A18-PASS
",
        sums[1]
    );
    let pair = format!(
        "{}(1/2) upgrading vtium-terminfo      [#] 100%\r
(2/2) upgrading vtium [#] 100%\r
",
        packages("arch", "0.3.0-2")
    );
    assert!(live().contains(&pair));
    let live = live().replace(
        &pair,
        &format!(
            "{}(1/6) upgrading vtium-terminfo [#] 100%
(2/6) upgrading vtium-console [#] 100%
(3/6) upgrading vtium-config [#] 100%
(4/6) reinstalling vtium-tools [#] 100%
(5/6) reinstalling vtium-tools-vt [#] 100%
(6/6) upgrading vtium [#] 100%
",
            sums[1]
        ),
    );
    let remove = format!(
        "A18-SETUP
A18-RUN job-42 remove
ID=arch
{LOOK}(1/6) removing vtium [#] 100%
(2/6) removing vtium-config [#] 100%
(3/6) removing vtium-console [#] 100%
(4/6) removing vtium-terminfo [#] 100%
(5/6) removing vtium-tools-vt [#] 100%
(6/6) removing vtium-tools [#] 100%
A18-REMOVED
A18-PASS
"
    );
    for (phase, text, verb) in [
        ("install", install, "installing"),
        ("live", live, "upgrading"),
        ("remove", remove, "removing"),
    ] {
        let run = |text: &str| verify("arch", phase, "job-42", &old, &new, text);
        run(&text).unwrap();
        let line = format!("(3/6) {verb} vtium-config [#] 100%\n");
        let line = if phase == "remove" {
            line.replace("(3/6)", "(2/6)")
        } else {
            line
        };
        assert!(text.contains(&line));
        for bad in [
            String::new(),
            line.repeat(2),
            format!("{line}(7/7) {verb} vtium-fonts [#] 100%\n"),
            format!("{line}(7/7) removing kmscon [#] 100%\n"),
            format!("{line}(7/7) downgrading kmscon [#] 100%\n"),
            line.replace("/6)", "/1)"),
            line.replace("/6)", ")"),
            line.replace(verb, "downgrading"),
            line.replace("100%", "99%"),
        ] {
            assert!(run(&text.replace(&line, &bad)).is_err(), "{phase}: {bad}");
        }
        if phase != "remove" {
            // The list of the download decides, so the guest's list has to match it.
            let digest = sums[1].lines().nth(1).unwrap();
            assert!(run(&text.replace(&format!("{digest}\n"), "")).is_err());
            let extra = digest.replace("vtium-config", "vtium-fonts");
            assert!(run(&text.replace(digest, &format!("{digest}\n{extra}"))).is_err());
        }
    }
}

#[test]
fn refuses_a_checksum_list_that_is_not_one_build_of_vtium() {
    let good = suite("0.3.0-2", "0.1.0alpha.19-2");
    let read = |sums: &str| Pair::read("arch", "0.3.0-2", sums);
    read(&good).unwrap();
    // A package can have a revision of its own.
    read(&good.replace("vtium-terminfo-0.3.0-2", "vtium-terminfo-0.3.0-1")).unwrap();
    let without = |name: &str| -> String {
        let mark = format!("  {name}-0");
        let rest = good.lines().filter(|l| !l.contains(&mark));
        rest.map(|l| format!("{l}\n")).collect()
    };
    for bad in [
        without("vtium"),
        without("vtium-terminfo"),
        good.replace("  vtium-0.3.0-2", "  vtium-0.3.0-1"),
        good.replace("vtium-terminfo-0.3.0", "vtium-terminfo-0.2.0"),
        good.replace("  vtium-config", "  vtium-../config"),
        good.replace("  vtium-config", "  kmscon"),
        good.replace("  vtium-config", " *vtium-config"),
        good.replace("vtium-tools-vt-", "vtium-tools-"),
        good.replace("bbbb", "zzzz"),
        good.replace("alpha.19-2-x86_64", "alpha.19-2-aarch64"),
        good.replace(".pkg.tar.zst", ".pkg.tar.zst.sig"),
        format!("{good}\n"),
    ] {
        assert_ne!(bad, good);
        assert!(read(&bad).is_err(), "{bad}");
    }
}

#[test]
fn apt_leaves_a_package_of_the_same_version_alone() {
    let tools = format!("{}  vtium-tools_0.1.0-1_amd64.deb\n", "c".repeat(64));
    let read =
        |v: &str, tools: &str| Pair::read("debian", v, &(packages("debian", v) + tools)).unwrap();
    let old = read("0.3.0-1", &tools);
    let new = read("0.3.0-2", &tools);
    new.follows("debian", &old).unwrap();
    assert!(old.follows("debian", &old).is_err());
    let rebuilt = read("0.3.0-2", &tools.replace('c', "d"));
    assert!(rebuilt.follows("debian", &old).is_err());

    let sums = packages("debian", "0.3.0-2") + &tools;
    let kept = "vtium-tools is already the newest version (0.1.0-1).\n";
    let done = "Setting up vtium-terminfo (0.3.0-2) ...\nSetting up vtium (0.3.0-2) ...\n";
    let run = |phase: &str, text: &str| {
        let lines: Vec<_> = text.lines().collect();
        new.transaction("debian", phase, &old, &lines)
    };
    run("live", &format!("{sums}{kept}{done}")).unwrap();
    assert!(run("live", &format!("{sums}{done}")).is_err());
    let again = "Setting up vtium-tools (0.1.0-1) ...\n";
    assert!(run("live", &format!("{sums}{done}{again}")).is_err());
    run("install", &format!("{sums}{done}{again}")).unwrap();
    assert!(run("install", &format!("{sums}{kept}{done}")).is_err());
}
