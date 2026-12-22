---
contract: adr/v1
kind: decision
verb: add
capability: process
basis:
  - operator: aaronsb
    level: directed
    said: "I think binary distributions with signatures, and getting other common package format repos established is a good goal for this alpha."
    via: "Alpha 18 planning, 2026-12-20"
  - precedent: ADR-1522
  - evidence: "The signed pacman and apt rehearsals use separate signers and clients with Alpha 17 inputs. The Arch trial rejects an unsigned package even in a signed database. The apt trial rejects a changed InRelease file and changed package bytes."
agent:
  name: Codex
  model: GPT-6
considered:
  - operator: aaronsb
    said: "1. yes 2. yes 3. yes. let's also ensure we have branch protection enabeld"
    via: 21 December 2026. Items 2 and 3 cover separate offline signing keys per package family and immutable releases on the three packaging repositories.
  - operator: aaronsb
    said: "I've gone through the ADRs and accept them"
    via: Maintainer review of the eight outstanding Alpha 18 proposals, 2026-12-21
  - operator: aaronsb
    said: "I think the yubikey protected working vault is fine. it means that technically, the vault is rather portable - we should be careful with it, but when operations are ran from a trusted machine it's fine."
    via: 22 December 2026. The maintainer approves the change to D1 for routine package signing on a trusted machine.
status: accepted
date: 2026-12-20
deciders:
  - aaronsb
related: []
---

# ADR-1524: Each package manager verifies the signed packages or index before installation

## Summary

The project offers binary packages through the distribution's normal client. A repository signature protects the index. The client verifies each package against that index.

## Context

A project download, a project package repository, and a distribution archive have different owners. A checksum beside a download cannot tell a new user who published it. A signed Git commit covers source history. A package manager consumes a different object.

## Decision

### D1. Verify the inputs and keep the tested bytes

The builder records the upstream release, recipe revision, target, and approved package digests as proposed in ADR-1522. The signer verifies the input list and signs only the files the maintainer approves. Test keys are disposable.

The maintainer controls a separate OpenPGP signing key for each family. Arch has one, Debian and Ubuntu share one, and Fedora and openSUSE share one. Each packaging repository pins only its own public keyring in a reviewed commit. Keep private keys and revocation certificates off the runners. The project publishes full fingerprints through a second authenticated channel before asking a user to install a key.

#### Amendment of 22 December 2026

The earlier rule read “An isolated signer verifies the input list and signs only that set. Test keys are disposable. The maintainer controls a separate offline OpenPGP signing key for each family.” Moving private keys between machines for every release creates opportunities to copy them to the wrong place.

For routine releases, the maintainer may keep working copies in a portable, encrypted LUKS2 vault. Move the vault only while locked. Unlock it only on a trusted release machine using the YubiKey's [FIDO2 PIN and touch](https://www.freedesktop.org/software/systemd/man/latest/systemd-cryptenroll.html). Keep the recovery copies and revocation certificates offline. The working vault has no separate password unlock. Each OpenPGP key keeps its own passphrase.

The touch authorizes access to the vault. The maintainer still approves the package digests and reviews the drafts before publication. The signer rechecks the approved files, signs them, and verifies each signature against the pinned public key. On success, failure, or cancellation, stop the signing agent, unmount the filesystem, and close the encrypted volume. Report any failure to lock it.

### D2. Use each client's verification model

| Client | What the client checks |
|---|---|
| pacman | The signature on the database and each package, with required signatures from trusted keys. |
| apt | The signature on InRelease, its validity interval, the hashes of the indexes, and the package hashes in those indexes. A source entry limits the key with `Signed-By`. |
| DNF and Zypper | Package signatures and signed repository metadata. The client is configured to require both. |

A detached signature leaves a package unchanged. An embedded RPM signature changes the file. In that case, sign before the final installation test and record the digest of the signed RPM. An upload uses the exact signed snapshot the final client accepted.

### D3. Keep publication separate

A new revision gets a new immutable path. A publisher rejects a changed digest under an existing revision. The publisher updates the current index only after a clean client accepts the snapshot and rejects a wrong key or altered content. Keep the previous packages available to clients with older indexes. APT needs a scheduled refresh before metadata expires even when the package set stays the same.

The maintainer authorizes the tested digests and owns key rotation and revocation. Review drafts before publication. Enable immutable releases before the first public package release. Protect each project repository’s default branch from deletion and force pushes. These rules leave the existing review and CI requirements in place.

If a key might be compromised, stop publication for that family. Identify affected revisions, publish a warning and the revocation through an independent authenticated channel, and remove trust in the affected key. Verify the replacement fingerprint independently of the old key. Rebuild from reviewed inputs, test the replacement in a clean client and issue a new revision. Rehearse recovery with disposable keys before the first public subscription. An archive maintained by a distribution follows that distribution's review and signing process.

### D4. Rehearse a planned APT key change

Test the first update without a trusted key and with a wrong fingerprint. Authorize the initial key only for this source. For a planned change, verify the successor fingerprint through the independent channel. Allow both fingerprints for the transition, check a fresh index with the successor, then remove the old fingerprint and key. Confirm that the client refuses the old signer. This procedure assumes that both keys remain under the signer's control. It does not cover a compromise.

A failed index refresh stops the install even when a cached index exists. Check the clock, trust settings and snapshot before a new attempt. An expired snapshot needs fresh signed metadata. Keep the same verified package bytes. Test both the refusal and the successful retry without changing the client's clock or relaxing its checks.

### D5. Rehearse a pacman key change in a disposable keyring

The local signature that grants a key trust applies across pacman's keyring. Keep that trust inside the test guest. Importing the successor alone must leave its database untrusted. After authorizing both fingerprints, refresh with each signed database. Retire the first key, check that the first database fails and retry with the successor. Verify the packages from that database against the approved digests.

A key's expiry and an index's age are separate questions. Measure how the client treats a signature from a key that has since expired. Keep the decision on freshness for a public pacman mirror open.

## Gaps

All three packaging repositories pin public keys. The [downloads page](https://packages.vtium.org/#signing-keys) lists the fingerprints. The maintainer signed the Alpha 18 packages and checksum lists with the working vault. Recovery from the offline backup still needs an independent test. APT needs a way to renew signed indexes before they expire. Check each public repository with its native client before offering automatic updates.

## Consequences

The release machine can access all three key files while the vault is open. A compromised machine could copy them or misuse an unlocked key. Removing the YubiKey alone leaves an open volume accessible.

Clients can install and update by name. Each repository needs ongoing signing, metadata maintenance, and recovery tests.
