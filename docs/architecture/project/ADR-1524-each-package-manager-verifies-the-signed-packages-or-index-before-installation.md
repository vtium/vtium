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
status: proposed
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

The builder records the upstream release, recipe revision, target, and approved package digests as proposed in ADR-1522. An isolated signer verifies the input list and signs only that set. Test keys are disposable. The release authority controls separate production keys outside pull request jobs. The project publishes full fingerprints through a second authenticated channel before asking a user to install a key.

### D2. Use each client's verification model

| Client | What the client checks |
|---|---|
| pacman | The signature on the database and each package, with required signatures from trusted keys. |
| apt | The signature on InRelease, its validity interval, the hashes of the indexes, and the package hashes in those indexes. A source entry limits the key with `Signed-By`. |
| DNF and Zypper | Package signatures and signed repository metadata. The client is configured to require both. |

A detached signature leaves a package unchanged. An embedded RPM signature changes the file. In that case, sign before the final installation test and record the digest of the signed RPM. An upload uses the exact signed snapshot the final client accepted.

### D3. Keep publication separate

A new revision gets a new immutable path. A publisher rejects a changed digest under an existing revision. The publisher updates the current index only after a clean client accepts the snapshot and rejects a wrong key or altered content. Keep the previous packages available to clients with older indexes. APT needs a scheduled refresh before metadata expires even when the package set stays the same.

A production rollout needs an owner for revocation, a tested key rotation, a recovery procedure, and a decision on who authorizes each release. An archive maintained by a distribution follows that distribution's review and signing process.

### D4. Rehearse a planned APT key change

Test the first update without a trusted key and with a wrong fingerprint. Authorize the initial key only for this source. For a planned change, verify the successor fingerprint through the independent channel. Allow both fingerprints for the transition, check a fresh index with the successor, then remove the old fingerprint and key. Confirm that the client refuses the old signer. This procedure assumes that both keys remain under the signer's control. It does not cover a compromise.

A failed index refresh stops the install even when a cached index exists. Check the clock, trust settings and snapshot before a new attempt. An expired snapshot needs fresh signed metadata. Keep the same verified package bytes. Test both the refusal and the successful retry without changing the client's clock or relaxing its checks.

### D5. Rehearse a pacman key change in a disposable keyring

The local signature that grants a key trust applies across pacman's keyring. Keep that trust inside the test guest. Importing the successor alone must leave its database untrusted. After authorizing both fingerprints, refresh with each signed database. Retire the first key, check that the first database fails and retry with the successor. Verify the packages from that database against the approved digests.

A key's expiry and an index's age are separate questions. Measure how the client treats a signature from a key that has since expired. Keep the decision on freshness for a public pacman mirror open.

## Gaps

The Arch and Debian trials use local repositories. They establish neither a public trust anchor nor automatic renewal. Fedora and openSUSE need separate installation and upgrade results. Ubuntu needs its own suite and kernel checks. The release hold includes all public indexes.

## Consequences

Clients can install and update by name. Each repository needs ongoing signing, metadata maintenance, and recovery tests.
