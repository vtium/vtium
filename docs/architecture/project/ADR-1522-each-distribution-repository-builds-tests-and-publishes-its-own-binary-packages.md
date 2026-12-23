---
contract: adr/v1
kind: decision
verb: change
capability: process
amends:
  - "ADR-1500#D1: one recipe repository per package manager, submoduled into vtium"
  - "ADR-1500#D6: what the package tests, and what happens to what it finds"
  - "ADR-1512#D1: the packages follow vtium-arch's split"
  - "ADR-1512#D4: how the packages are built"
  - "ADR-1512#D5: where the packaging lives"
  - "ADR-1512#D6: the targets, and how a release adds or drops one"
  - "ADR-1512#D7: how each package is checked"
  - "ADR-1512#D9: when the work is built"
basis:
  - operator: aaronsb
    level: directed
    said: "the pattern we want is a per-repo builder that takes the main vtium repos and packages"
    via: "the alpha 18 planning conversation, 2026-12-20"
  - operator: aaronsb
    level: directed
    said: "I ran 'yay vtium' on the padnoir host last night and observed that it compiled from source rather than used the binaries"
    via: "the same conversation, on the Arch installation"
  - operator: aaronsb
    level: directed
    said: "I think that's the principle goal of alpha 18."
    via: "the same conversation, after discussing independent binary packages with container and VM checks"
  - precedent: ADR-1500
  - precedent: ADR-1512
  - evidence: "The integration tree a5bee396b, vtium-arch's alpha 17 recipe and build workflow, and vtium-debian at 587efe6, 98c4471, and 931ae8d. The gaps below refer to these revisions."
  - evidence: The native package targets in the upstream Makefile and the Debian 13 alpha 17 trial build agree on target/install/minspec/vtium.
agent:
  name: Codex
  model: GPT-6
considered:
  - operator: aaronsb
    said: "we're not trying to get vtium into package distributions yet"
    via: Alpha 18 delivery, 2026-12-20
  - operator: aaronsb
    said: "well - you know what I mean - available (if someone were to download the deb, or add the appropriate packages.vtium.org url"
    via: Alpha 18 delivery, 2026-12-20
  - operator: aaronsb
    said: "each package repo can be independent in vendoring too (obviously, relating upstream to vtium repos)"
    via: Alpha 18 delivery, 2026-12-20
  - operator: aaronsb
    said: "I think focusing on alpine linux rather than postmarketos"
    via: Alpha 18 packaging discussion, 2026-12-20
  - operator: aaronsb
    said: "if the alpine distro format and structure differs significantly than other linux distros, we could carve out the repo but defer that work until later."
    via: Alpha 18 packaging discussion, 2026-12-20
  - operator: aaronsb
    said: "you can release main alpha once all reviews and cehcks pass. I just want to hold off on publishing to vtium.org - but get everything to the point where we can simulate it through ngix - you're aware of the pattern we can borrow from our other sites right?"
    via: Alpha 18 review discussion, 2026-12-20
  - operator: aaronsb
    said: "I've gone through the ADRs and accept them"
    via: Maintainer review of the eight outstanding Alpha 18 proposals, 2026-12-21
status: accepted
date: 2026-12-20
deciders:
  - aaronsb
related: []
---

# ADR-1522: Each distribution repository builds, tests, and publishes its own binary packages

## Summary

- **Direction from the maintainer.** Each packaging repository takes a vtium release and supplies binaries that a user can install and upgrade without a compiler. Each packager checks the installation in a container and boots the packages in a virtual machine (VM).
- **Proposal for review.** Start with Arch Linux and Debian 13 on x86_64. Each repository publishes the tested files on its own release page. A package fix can reach users without another vtium release.
- **Trade-off.** Distributions can run different revisions. The installation guide must show where to find the latest successful build for each one.
- **Reversibility.** The builder can move later. Package names and version order matter as long as users upgrade from these builds.
- **Probes**
  - *Confident (first targets):* Arch already has working recipes and Debian has a trial build. Can the first pair ship the console and terminfo while the remaining package variants and distributions follow?
  - *Not confident (delivery):* Should the first release offer verified package downloads alone, or must users receive updates through signed package indexes from day one?
  - *Not confident (approval):* Should the maintainer sign each merge and packaging tag, including for an automatic version bump?
- **Inversion.** A single upstream build ties release dates together. Leaving compilation to each user repeats the build. One build per distribution and revision puts the work where its dependencies and install scripts live.

## Context

Under the design in ADR-1512 D4–D7, the upstream release workflow builds packages for seven distribution targets. One failed package holds the entire draft. The upstream tag fixes each recipe through a submodule pointer, so even a corrected dependency name needs another upstream release. The workflow has yet to implement that design.

| Starting point | Gap |
|---|---|
| `vtium/vtium` | `release-vendor.yml` attaches attested sources and dependencies to the draft. The release lacks the proposed fonts archive. Tier 3 unpacks a staged tree. Its Debian guest uses sysvinit. |
| `vtium/vtium-arch` | `build.yml` checks recipes in Arch containers and publishes selected recipes to the Arch User Repository (AUR). A user who selects `vtium` there still builds from source. |
| `vtium/vtium-debian` | The packaging branch builds alpha 13 offline and tests installation and purge with apt. A separate branch adds resource activation on upgrade. Neither has reached main. |
| Debian build | Matching Arch's alpha 17 features requires adding `session-processes` to the alpha 13 recipe. Debian already checks the native binary at `target/install/minspec/vtium`. |
| Debian dependencies | `debian/control` recommends `libegl1`, `libgbm1`, and `libpam-systemd`. ADR-1512 D3 requires them. The packager needs to reconcile this difference before publication. |
| Debian publication | `ci/publish-release` adds revisions to a single release per upstream tag and rewrites its checksum list. Finding one package name suffices to skip the upload. The script leaves the second file and both digests unchecked. |

## Proposed decision

### D1. Each repository owns the package revision

The source release remains immutable. A scheduled or manual check in each packaging repository selects a published tag, including a prerelease. A notification can prompt that check. The builder records the upstream tag and commit, the recipe commit, the distribution and architecture, and the native package version. The existing Arch submodule can remain a reference. For binaries, the packaging repository selects the recipe at an approved commit.

The first builds supply `vtium` and matching `vtium-terminfo`. The packaging keeps ADR-1500 D3–D5, D7, and D8 and the family rules in ADR-1512 D2 and D3. The AUR keeps its source recipes, including the builds from main. The additional variants and targets in ADR-1512 D1 and D6 can follow independently.

A recipe correction increments the native revision for the same source tag. For example, Arch upgrades from `0.1.0alpha.17-1` to `0.1.0alpha.17-2`, then to `0.1.0alpha.18-1`. Each builder checks the upgrade order with its own package manager.

### D2. Verify the inputs and build once

Each packaging repository chooses how it vendors dependencies. It can consume the upstream vendor archive, prepare its own from the pinned sources and lockfiles, or use pinned distribution packages. Record the upstream vtium repository and revision for each component, the dependency inputs, and how to reproduce the package. A change in vendoring belongs to the native recipe revision. The shared guest driver consumes the tested package bytes and checksums regardless of that choice.

1. Verify the upstream tag against the maintainer's trusted keys. Check each upstream archive and manifest used against `SHA256SUMS`. Verify the provenance of those files and the checksum list against the release workflow, tag, and exact commit as `tools/release/check` does. Verify locally prepared dependencies against the approved lockfiles or distribution snapshots.
2. Pin the build image and distribution package sources. Record the native compiler, Cargo, and FontForge versions. Rust must meet the release's minimum version. Arch supplies Rust and FontForge as packages. The Debian 13 trial uses Rust from trixie-backports and builds FontForge from pinned source. Verify each source archive, including the fonts.
3. Disable networking for the build. Until upstream supplies an attested fonts archive, build the Cullet Mono faces and verify them against the release's pins. Arch's `makepkg` builds the commit named by the signed tag. Debian's `dpkg-buildpackage` builds the release source archive. Both use the vendored crates. A missing input fails the build.
4. Use `make install-build` to link against the distribution's own libraries. Stage each package with `make install` or `make install-terminfo`. The separate `make install-tree` target uses a pinned sysroot for tier 3.
5. Record each package's digest and pass the same files through lint, installation, and publication.

Each packager records any compiler profile change with the recipe. The RPM trial uses ThinLTO for the minspec build. On Fedora, full link-time optimization fails in the renderer's `doubled_glyph` with Rust 1.94.1 and 1.100.1. Keep the upstream profile and the other builders unchanged. A successful build still needs a login under the distribution's default security policy.

### D3. Exercise both installation paths

Each packaging repository pins its guest image and provides the native installation and removal commands. A shared driver reuses tier 3's VM control, keyboard input, and screen capture. The existing tests of the staged tree continue separately. Both VMs start from disposable copies of an image without build tools.

- A clean runtime container has no Rust, Cargo, or C compiler. The package manager installs the candidate and resolves runtime dependencies from the distribution. Check the version, features, units, accounts, fonts, terminfo, and configuration. With no running systemd, installation claims no virtual terminal (VT). Remove the packages and check what remains.
- A fresh VM boots the distribution's systemd and logind. Install the candidate, reboot, and log in on a free VT. Verify the keyboard layout and login session. On a guest with a display manager, check that it keeps its own VT.
- A second VM starts with the previous packages. For the upgrade to alpha 18, start with unpublished alpha 17 binaries. Log in, rename a look, choose a font, and save. Upgrade from that shell. Check that the same shell and console processes survive and accept input. Reboot and verify the new version, saved choices, and newly shipped resources. Resources the user disabled stay disabled.
- Remove the console package and reboot. A login through the restored getty must succeed. Keep the package digests, guest image identity, logs, and screenshots with the result.

### D4. Publish only the files that passed

The release build runs at the approved recipe commit. Build and test jobs have no publishing credentials. A separate job verifies approval of that commit, the test results, and the file digests. The packaging workflow attests the binaries and a manifest that links them to the inputs in D1 and D2. For individual downloads the install guide explains how to check the attestations before installation.

The approval mechanism remains open. One option is for the maintainer to sign the merge and the packaging tag outside CI. That would require a manual step even when the release watcher queues a version bump for automatic merge.

Each distribution, architecture, upstream version, and revision together identify one release in the packaging repository. Only a complete set of tested files, checksums, and attestations can go public. A retry first checks for an existing release. An identical set needs no action. A digest mismatch stops publication. A failed target keeps its last working release available while other targets and the upstream project proceed. A test with a broken installation script must show that publication stops.

The packager stages the complete set in a draft GitHub Release. Use [immutable releases](https://docs.github.com/en/code-security/supply-chain-security/understanding-your-software-supply-chain/immutable-releases) so that publication locks the tag and assets. A correction gets a new native revision and tag. Download the published assets and compare their digests with the tested files before advertising them. ADR-1523 D5 describes how the website and package managers reach those assets.

### D5. List the installation routes a user can use

The project's release notes distinguish two ways to get binaries. A download supplies the console and its matching terminfo package for manual installation. A subscription to a signed repository under `packages.vtium.org` also delivers updates. Either route can become available before the other. For each route list the target, architecture, package revision, and instructions once a clean client has obtained and installed that revision from the advertised location. Leave unpublished builds, local rehearsals, and terminfo alone off the list of available consoles. The project can add a route after the upstream release.

The packaging repositories supply the binaries. Submission to a distribution archive is outside this release. A source recipe remains available separately.

### D6. Reserve the APK repository for Alpine Linux

The project reserves `vtium/vtium-apk` for Alpine Linux and defers the builder and guest until after alpha 18. [Alpine uses musl, apk, and OpenRC](https://alpinelinux.org/about/). The packager needs an Alpine build against musl, a signed APK repository, and a guest that checks login and getty recovery under OpenRC. The systemd guest in D3 cannot exercise those service scripts.

Each packaging repository can add ARM builds independently. ADR-1512 D8 still requires a guest or real hardware to check aarch64 packages. Reserving a repository adds no architecture to the release list.

## Consequences and alternatives

The packages can arrive after the upstream announcement. The packager checks the installation instructions for each target in a clean guest. A downloaded file alone gives users no automatic updates. A signed pacman or apt repository needs a choice of address, signing authority, and key distribution before the first client subscribes. An AUR `vtium-bin` recipe could offer Arch users another way to fetch the same binaries.

A container alone exercises dependency resolution and the refusal to claim a VT. A booted guest also exercises a successful claim, a live upgrade, and recovery of the login prompt. An upgrade test that replaces files by hand would skip the very scripts the package needs to prove.
