# Test native packages in two guests

The Arch Linux and Debian 13 packagers can run the same seven boots against two revisions of their packages. A clean guest installs the candidate. An upgrade guest starts on the previous revision. Both guests run the native package manager, systemd, and a real login session. These checks leave tier 3's install-tree tests in place.

## Run from a packaging repository

Use the packager's `ci/test-native` command with the two build directories. It selects a revision of these tools, supplies the image pins, and reads the package version from its own recipe. The driver needs Linux x86_64 with KVM, QEMU, xorriso, Python 3.11 or newer, rustc, and GNU coreutils. Run it as your regular user. Keep publishing credentials out of this job.

The driver copies just the named packages from each build into a new private directory. A package file in the build directory that the manifest does not name stops the run. The driver checks the digests against the build manifests before boot and again when making each installation disc. It checks the image against the distribution's pin, including Arch's backing image. Only the Debian provisioning boot has a network. The Debian guest installs runtime dependencies before receiving any packages under test.

On the old version the guest saves a Nord look with Cullet Mono, Unifont, and 10×24 cells. In a 1024×768 window the login shell must report 102 columns and 32 rows. With the GB layout, Shift+2 must type a double quote. The driver repeats both checks after a reboot and verifies the saved files against their original checksums.

Each boot has a directory under `clean/` or `upgrade/`. Keep `run`, the two manifests, the serial logs, and the PPM captures. The driver writes `passed` with the run ID only after the last boot and all seven log checks pass. A failure leaves the evidence in place. Use a new directory for a retry. The disposable guest disks contain local accounts and belong on the test machine.

## Add a packaging adapter

Compile `check.rs` as below. Use this command for a new run.

```sh
"$out/check-native" --drive "$os" tools/tier3/native "$adapter" "$image" \
    "$old_version" "$old_packages" "$old_sums" \
    "$new_version" "$new_packages" "$new_sums" "$fresh_directory"
```

The adapter directory supplies `image.sha256` with the image digest on the first line and, for Arch, the backing digest on the second. Debian supplies a cloud-init `user-data.in` template for the tier 3 install hook. The adapter's `packages` file defines three Bash functions. The guest calls `install_pair PHASE NEW_VERSION OLD_VERSION`, `expect_pair VERSION`, and `remove_pair`. Install every package on the disc, check upgrade ordering with the native package manager, and check each installed version. The driver runs these functions only inside the disposable guests. Never source the adapter on the host.

## Replay existing evidence

You can also check a saved run without starting QEMU. Use the original manifests from the builder and the checker from the same revision as the guest driver. Earlier logs lack the foreground VT and the process list after the upgrade.

Keep each build's trusted `SHA256SUMS` outside the guest. The file holds the output of `sha256sum` on the build's packages, with bare filenames, and nothing else. [The packages of a build](#the-packages-of-a-build) says what the checker expects of it. The release and package revision come from the build. The distribution checks the upgrade order with its package manager.

Choose a unique run ID before booting either guest. Use only ASCII letters, digits, hyphens, dots, and underscores. Send the ID and phase to the guest on its test disc. A fresh ID on each attempt protects against old logs passing a retry.

For example, the following commands check a trial upgrade between two Arch package revisions. Set `run` to the ID sent to the guests.

```sh
out=$(mktemp -d)
rustc --edition=2021 tools/tier3/native/check.rs -o "$out/check-native"
"$out/check-native" arch "$run" clean upgrade \
    0.1.0alpha.17-1 old/SHA256SUMS 0.1.0alpha.17-2 new/SHA256SUMS
```

For Debian, use `debian` and versions such as `0.1.0~alpha.17-1`. A change to the package revision alone leaves the output of `vtium --version` unchanged. The guest must see the expected package filenames and digests at each step.

## The packages of a build

The checker takes the packages from `SHA256SUMS`, so an adapter adds a package without a change here. The list needs `vtium` at the version named on the command line, and `vtium-terminfo` from the same release. Any other package has a name that begins with `vtium-` and a version of its own. Alpha 18's builds have the two packages, and an Arch build from alpha 19 on has six.

Each transaction has to finish every package of the list once, and no other package. A package that is missing, extra, or repeated fails the run. pacman's counts, such as `(3/6)`, can have any total.

During the upgrade, a package can have the same version in both builds. pacman reinstalls it. apt leaves it alone and says that it is already the newest version, so for apt the two builds must then hold the same file.

## Guest protocol

Save a separate UTF-8 serial log as `GUEST/PHASE/events.log`. The two guest directory arguments above are `clean` and `upgrade`. Use English command output. Begin each log with `A18-SETUP`, then emit `A18-RUN ID-GUEST PHASE` and the contents of `/etc/os-release`. For example, the second boot of the upgrade guest in run `job42` reports `A18-RUN job42-upgrade live`.

| Guest | Phase | Evidence to record |
|---|---|---|
| clean | install | Print the digest of every new package, install them all, and check the version and unit. |
| clean | login | Reboot and log in through vtium on tty3. |
| upgrade | old | Install the previous build as in install. Append `# keep this on upgrade` to the guest's vtium.conf. |
| upgrade | live | Reboot, print the old version, log in on tty3, and run the live transaction below. |
| upgrade | login | Reboot and log in on tty3 again. |
| upgrade | remove | Remove every package and check that no vtium units remain installed. |
| upgrade | getty | Reboot and log in through getty on tty1. |

Print `sha256sum` output from the directory containing the exact files about to enter the transaction. Preserve pacman's progress lines or apt's dpkg output. Record the version with `vtium --version`. The install and old phases then print `systemctl is-enabled vtium@tty3.service`.

In each interactive phase, wait for the unit to become active and list it with `systemctl list-units`. Print `A18-READY` and wait for the driver to log in and enter a command. Read `/sys/class/tty/tty0/active` and print `foreground tty3` for vtium or `foreground tty1` for getty. Follow it with the output of `ps -eo user,pid,ppid,tty,cmd`. On tty3 the parent IDs must lead from the tester's shell through `login` to that console's vtium process. On tty1 the shell must use tty1 directly. End the login checks with `A18-SHELL`.

In the upgrade guest, the live, login, and remove phases check the saved configuration and font set at boot. Record both lines from `sha256sum --check` in order, `/etc/vtium/vtium.conf: OK` and `/etc/vtium/fonts/trial-glass.vtfrit: OK`. In live and login, follow the process list with the double quote from Shift+2 and the terminal size `32 102` on separate lines. Repeat the checksum check before `A18-SHELL`.

For the live transaction, a guest service reads the console's MainPID and the shell's PID supplied by a command in that shell.

1. Print `before upgrade console=C shell=S`, with the two process IDs in place of C and S.
2. Print the candidate digests, upgrade the packages, and print the new version. Read back the preserved configuration line, check both saved files again, and emit `A18-UPGRADED`.
3. Have the driver enter another command in the same shell. Record the foreground VT and process list again. Check that the console, login process, shell, and pseudo-terminal stay the same. Read both IDs again and print `after upgrade console=C shell=S` with the observed values.

After removing the packages, check that `systemctl list-unit-files --no-legend --no-pager --plain` succeeds and lists units. Check that no unit name begins with `vtium`. Only then print `A18-REMOVED`.

Emit `A18-FAIL` on any failed guest check. End a successful log with `A18-PASS`. The driver waits up to 40 seconds for QEMU to exit successfully before it uses the disk again. The checker exits nonzero at the first missing or inconsistent phase. See [the fixtures](tests.rs) for example lines.

## Scope

The serial logs must come from a trusted driver. The run ID detects accidental reuse. It cannot authenticate a guest or replace package signature checks. The driver tests local file installation. It leaves repository signatures, a display manager’s VT, and pixel comparisons outside this run. Replaying a log alone cannot verify the appearance of the screen.

Run `python3 -I -B tools/tier3/test_t3.py NativePackagesTest` to exercise the checker without a guest.
