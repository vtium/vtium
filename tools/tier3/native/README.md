# Check serial logs from native package tests

A distribution can check its Arch Linux or Debian 13 guest logs with the same command. The command reads seven boots of two disposable x86_64 guests. It runs on the host without starting QEMU or installing any package.

## Inputs

Keep each build's trusted `SHA256SUMS` outside the guest. Each file contains the two lines from `sha256sum` on the console and terminfo packages, with bare filenames. The release and package revision come from the build. The distribution checks the upgrade order with its package manager.

Choose a unique run ID before booting either guest. Use only ASCII letters, digits, hyphens, dots, and underscores. Send the ID and phase to the guest on its test disc. A fresh ID on each attempt protects against old logs passing a retry.

For example, the following commands check a trial upgrade between two Arch package revisions. Set `run` to the ID sent to the guests.

```sh
out=$(mktemp -d)
rustc --edition=2021 tools/tier3/native/check.rs -o "$out/check-native"
"$out/check-native" arch "$run" clean upgrade \
    0.1.0alpha.17-1 old/SHA256SUMS 0.1.0alpha.17-2 new/SHA256SUMS
```

For Debian, use `debian` and versions such as `0.1.0~alpha.17-1`. A change to the package revision alone leaves the output of `vtium --version` unchanged. The guest must see the expected package filenames and digests at each step.

## Guest protocol

Save a separate UTF-8 serial log as `GUEST/PHASE/events.log`. The two guest directory arguments above are `clean` and `upgrade`. Use English command output. Begin each log with `A18-SETUP`, then emit `A18-RUN ID-GUEST PHASE` and the contents of `/etc/os-release`. For example, the second boot of the upgrade guest in run `job42` reports `A18-RUN job42-upgrade live`.

| Guest | Phase | Evidence to record |
|---|---|---|
| clean | install | Print both new file digests, install both packages, and check the version and unit. |
| clean | login | Reboot and log in through vtium on tty3. |
| upgrade | old | Install the previous pair as in install. Append `# keep this on upgrade` to the guest's vtium.conf. |
| upgrade | live | Reboot, print the old version, log in on tty3, and run the live transaction below. |
| upgrade | login | Reboot and log in on tty3 again. |
| upgrade | remove | Remove both packages and check that no vtium units remain installed. |
| upgrade | getty | Reboot and log in through getty on tty1. |

Print `sha256sum` output from the directory containing the exact files about to enter the transaction. Preserve pacman's progress lines or apt's dpkg output. Record the version with `vtium --version`. The install and old phases then print `systemctl is-enabled vtium@tty3.service`.

In login and getty, list the active units with `systemctl list-units` before announcing readiness. In all three interactive phases, print `A18-READY` and wait for the driver to log in and enter a command. Print `ps -eo user,pid,ppid,tty,cmd`, including the tester account's login shell (`-bash`), followed by `A18-SHELL`.

For the live transaction, a guest service reads the console's MainPID and the shell's PID supplied by a command in that shell.

1. Print `before upgrade console=C shell=S`, with the two process IDs in place of C and S.
2. Print the candidate digests, upgrade both packages, and print the new version. Read back the preserved configuration line and emit `A18-UPGRADED`.
3. Have the driver enter another command in the same shell. Read both IDs again and print `after upgrade console=C shell=S` with the observed values.

Emit `A18-FAIL` on any failed guest check. End a successful log with `A18-PASS`. The checker exits nonzero at the first missing or inconsistent phase. See [the fixtures](tests.rs) for example lines.

## Scope

The serial logs must come from a trusted driver. The run ID detects accidental reuse. It cannot authenticate a guest or replace package signature checks. The distribution still supplies the pinned image, package manager commands, and boot driver. Keep the guest identity, captures, and logs with the package digests. The check leaves saved looks, font activation, keyboard layouts, display manager protection, and pixel comparisons to separate tests.

Run `python3 -I -B tools/tier3/test_t3.py NativePackagesTest` to exercise the checker without a guest.
