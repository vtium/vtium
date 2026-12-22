# Test a signed package repository

You can try vtium packages in a disposable guest before you change a login console. The examples below use local snapshots and disposable keys. For published builds, choose your distribution under [Linux packages](https://packages.vtium.org/#packages) and follow its release instructions. The [Arch User Repository build](install.md#arch-linux) compiles from source.

| System | Packaging project | What you can test |
|---|---|---|
| Arch Linux | [Arch builder](https://github.com/vtium/vtium-arch/tree/d079608e9013c7e13e9bcb78d9ab423129e7cd19) | pacman installs the console and terminfo from a signed local database. |
| Debian 13 | [Debian builder](https://github.com/vtium/vtium-debian/tree/62131489ae2701d7c1c0b7a2ea81aa9c4a969263) | apt installs both packages from a signed trixie snapshot on amd64. |
| Ubuntu | [Ubuntu trial](https://github.com/vtium/vtium-debian/blob/f6f3385230ecaf3899d54537b835a9feb13935e4/ubuntu.md) | Ubuntu 24.04 and 26.04 each use a separate build and suite. |
| Fedora and openSUSE | [RPM trial](https://github.com/vtium/vtium-rpm/blob/e13d0d124a8a3f0b6a79ab10cdd971d54379698e/CONSOLE.md) | Test login, an upgrade, and removal with SELinux enforcing in a disposable guest. |

The packages have individual names. The console package `vtium` depends on `vtium-terminfo` in the Arch and Debian trials. Installing terminfo alone teaches programs about the terminal and leaves the login service alone.

## Before adding a source

Test on a disposable guest. Installing the console can change the login prompt on free virtual terminals at the next boot. Keep a recovery login available. See [Get a usable console back](get-a-usable-console-back.md).

Keep the repository in a directory that only its administrator can change. Run the administrative commands below as root in that guest. Confirm the full signing fingerprint through an independent, authenticated channel. Stop on an unexpected key, an expired index, or a signature failure. A key downloaded beside the packages alone cannot establish who made them.

## Arch Linux

The [signed pacman trial](https://github.com/vtium/vtium-arch/blob/d079608e9013c7e13e9bcb78d9ab423129e7cd19/README.md#how-the-repository-works) uses disposable keys and local repositories. It checks expiry, changes signers and verifies that pacman rejects the retired key. Key expiry alone cannot tell you how recently a mirror refreshed its database. Run the automated trial to reproduce the installation without changing your machine.

For a separate test, mount the signed database, packages, and signatures at `/srv/vtium-arch`. Check the public key with `gpg --show-keys --fingerprint /srv/vtium-arch/trial.gpg`. Set `FINGERPRINT` to the verified fingerprint before you grant trust. Pacman trusts a locally signed key across its keyring.

```sh
pacman-key --add /srv/vtium-arch/trial.gpg
pacman-key --lsign-key "${FINGERPRINT:?verify the signing fingerprint first}"
```

Add this section once to `/etc/pacman.conf`.

```ini
[vtium]
SigLevel = Required TrustedOnly
Server = file:///srv/vtium-arch
```

Run `pacman -Syu vtium/vtium` to select the binary package explicitly. Later system upgrades use `pacman -Syu`. Review any proposed replacement of a package built from the AUR. The [pacman configuration manual](https://man.archlinux.org/man/pacman.conf.5.en) explains signature checks.

## Debian and Ubuntu

Follow the [APT trial](https://github.com/vtium/vtium-debian/blob/62131489ae2701d7c1c0b7a2ea81aa9c4a969263/apt.md) to create the signed snapshot. Mount it at `/srv/vtium-apt` and verify the fingerprint of `vtium.gpg`. Install the verified key with `install -D -m 0644 /srv/vtium-apt/vtium.gpg /etc/apt/keyrings/vtium.gpg`.

On Debian 13 amd64, put these lines in `/etc/apt/sources.list.d/vtium.sources`. Replace `FINGERPRINT` with the verified 40-digit fingerprint. The [source settings](https://manpages.debian.org/trixie/apt/sources.list.5.en.html) restrict this source to the named signer even if the keyring contains several keys.

```text
Types: deb
URIs: file:/srv/vtium-apt
Suites: trixie
Components: main
Architectures: amd64
Signed-By: /etc/apt/keyrings/vtium.gpg FINGERPRINT
```

Run `apt-get update --error-on=any`, then `apt-cache policy vtium vtium-terminfo`. Check the suite, origin, and candidate versions before running `apt-get install vtium`. For upgrades, refresh the index and run `apt-get install --only-upgrade vtium vtium-terminfo`. See [apt-secure](https://manpages.debian.org/trixie/apt/apt-secure.8.en.html) for how the signed index protects package files.

Stop if the refresh fails. APT can keep a cached index. For an expired index, check the clock and get fresh signed metadata before retrying the refresh. The [key change trial](https://github.com/vtium/vtium-debian/blob/62131489ae2701d7c1c0b7a2ea81aa9c4a969263/apt.md#rehearse-a-planned-key-change) checks each signer during the overlap and after retirement.

Use the `noble` snapshot for Ubuntu 24.04 or `resolute` for Ubuntu 26.04. Set `URIs` and `Suites` to match your snapshot. Do not add Debian's trixie repository on Ubuntu. The `main` component above belongs to the test repository. It says nothing about inclusion in Ubuntu's archives.

## Fedora and openSUSE

The following example requires a signed RPM snapshot built for the guest's own distribution and version. It needs a signed `repodata/repomd.xml`, signed RPMs, and a verified public key. Check the fingerprint before accepting any key prompt.

Mount that snapshot at `/srv/vtium-rpm`. Save the following as `/etc/yum.repos.d/vtium.repo` on Fedora or `/etc/zypp/repos.d/vtium.repo` on openSUSE. Adjust the key filename to match the verified export.

```ini
[vtium]
name=VTium local trial
baseurl=file:///srv/vtium-rpm/
enabled=1
gpgkey=file:///srv/vtium-rpm/vtium.asc
gpgcheck=1
repo_gpgcheck=1
```

- On Fedora, run `dnf --refresh info vtium-terminfo`, then `dnf install vtium-terminfo`. For later updates run `dnf upgrade vtium-terminfo`. See the [DNF configuration reference](https://dnf.readthedocs.io/en/latest/conf_ref.html).
- On openSUSE, add `pkg_gpgcheck=1` to the section. Run `zypper refresh vtium`, then `zypper install --from vtium vtium-terminfo`. Check later versions with `zypper list-updates`. See the [libzypp signature settings](https://manpages.opensuse.org/Tumbleweed/libzypp/zypp.conf.5.en.html).

After installation, run `infocmp xterm-vtium` to check that the terminal description is available.

## Remove a test source

Remove the console package with the same package manager while logged in through a separate recovery session. Reboot and check the normal login prompt. Remove only the source entry you added and refresh the package manager's metadata. Retire the test key once no other source uses it. Discarding the disposable guest also removes its test keys.

## Later work on distribution archives

Alpha 18 covers project downloads and project repositories only. These references are for a future decision about distribution archives.

| Destination | How a maintainer starts |
|---|---|
| Arch Linux | Maintain the source recipe in the [AUR](https://wiki.archlinux.org/title/Arch_User_Repository). Keep binary recipes clearly identified. Official repository adoption requires an Arch maintainer. |
| Debian | Check for an existing request, file an intent to package with WNPP, prepare a policy-compliant source package, and seek [review and sponsorship](https://mentors.debian.net/intro-maintainers/). |
| Ubuntu Universe | Start with Debian unstable and follow [Ubuntu's new package process](https://ubuntu.com/project/docs/how-ubuntu-is-made/processes/new-packages/). Check import freezes and proposed migration. An Ubuntu-specific request uses a Launchpad bug tagged `needs-packaging`. A personal package archive does not grant Universe inclusion. |
| Fedora | Submit the spec and source RPM for [Fedora package review](https://fedoraproject.org/wiki/SIGs/Package_Review). Arrange a sponsor for a first package. A COPR build can help reviewers try it. |
| openSUSE | Build in the Open Build Service, find a suitable development project, and follow the [Factory submission process](https://en.opensuse.org/openSUSE:How_to_contribute_to_Factory). |

Before submitting, review the licenses of bundled dependencies and fonts, the PAM configuration, and the distribution's policy on enabling services at installation.
