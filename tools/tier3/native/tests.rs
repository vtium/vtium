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
