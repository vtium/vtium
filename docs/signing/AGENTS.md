# Sign VTium packages and stage drafts

For a routine Arch, Debian, and Ubuntu release, use the working vault on a trusted workstation. Leave the recovery drives and revocation certificates offline. Move the vault only while locked. See [ADR-1524](../architecture/project/ADR-1524-each-package-manager-verifies-the-signed-packages-or-index-before-installation.md).

## Review the candidates

1. Follow [Arch delivery](https://github.com/vtium/vtium-arch/blob/main/delivery.md) and [Debian delivery](https://github.com/vtium/vtium-debian/blob/main/delivery.md) at the exact recipe commits. Check the GitHub identity, protected tags, immutable releases, signed source, and successful candidate runs on `main`. Keep both recipes at those commits through staging.
2. Run each recipe's `ci/delivery review`. Compare the attestations, package digests, and guest receipts with the run and seven boot logs per target. Check login, live upgrade, removal, and getty recovery. Keep the original review directories unchanged.
3. Compare each full fingerprint in the signed recipe's `ci/release.gpg` with the [downloads page](https://packages.vtium.org/#signing-keys). Stop on any difference. The Arch key signs both package archives. The APT key signs one `SHA256SUMS` per suite. For Fedora and openSUSE, follow [Sign the RPMs](#sign-the-rpms).

## Prepare one batch

The workstation keeps its local helpers under `$HOME/.local/share/vtium-vault/signing`. Check their ownership and contents before use. The local checksum list detects accidental changes. Review the scripts themselves on a new machine. The launcher pins the vault identity, the FIDO2 enrollment, and the local account. Review those settings when moving hosts. Keep the vault, keys, and private review files outside version control.

The workstation helpers check release-specific names and versions. Before a new revision, review the checks and rehearse with disposable keys. Confirm that a changed input fails. Use Bash with `set -euo pipefail` and `umask 077`. Set `ARCH`, `TRIXIE`, `NOBLE`, and `RESOLUTE` to the four absolute paths ending in `/review`. Choose new absolute directory names for `INVENTORY` and `SIGNED` on private storage. Stop on the first failure.

```bash
HELPERS="$HOME/.local/share/vtium-vault/signing"
(cd "$HELPERS" && sha256sum --strict -c SHA256SUMS)
"$HELPERS/prepare" "$INVENTORY" "$ARCH" "$TRIXIE" "$NOBLE" "$RESOLUTE"
```

Read the four receipts and the five rows of `SIGNING-INPUTS.txt` with the maintainer. Record the SHA-256 of `INVENTORY.sha256` with the approval. Set `APPROVED` from that independent record. A changed input requires a new review. Confirm the scope includes pushing protected approval tags and staging drafts before doing either.

## Sign once and close the vault

Run the launcher in a separate local terminal. The maintainer enters all secrets there. Never put a PIN or passphrase in chat, a command, an environment variable, or a log.

```bash
konsole --separate -e /usr/bin/bash "$HELPERS/sign" "$INVENTORY" "$APPROVED" "$SIGNED"
```

The launcher checks the inventory and copies the reviewed files to the new directory. Authorize the local mount, enter the FIDO2 PIN, and touch the YubiKey when it flashes. Enter the Arch and APT passphrases at the GnuPG prompts. The touch unlocks the vault for the session. Each key keeps its own passphrase.

Wait for all five verification messages and `Vault closed. Signing complete.` in `$SIGNED/status`. On success, cancellation, or failure, check that the signing agents stopped, the private mount disappeared, and the vault has no open mapping. If closure fails, stop and report the open mapping. Keep partial output separate. Never sign over existing signatures or fall back to a copy outside the vault.

## Approve each target and stage its draft

Work from the clean recipe checkout. Set `TARGET` to `arch`, `trixie`, `noble`, or `resolute`. For Debian and Ubuntu, export `VTIUM_SUITE="$TARGET"` before every delivery command. For Arch, unset `VTIUM_SUITE`. Confirm `origin`, the remote `main` commit, and the receipt's `build.recipe` agree with the reviewed checkout. Stop if a tag or draft already exists and inspect it before retrying.

```bash
ci/delivery approve "$SIGNED/$TARGET" >"$SIGNED/$TARGET-approval.json"
tag=$(ci/delivery tag)
git tag -s "$tag" -F "$SIGNED/$TARGET-approval.json" HEAD
```

The approval includes the guest receipt and public signatures. Verify the SSH signature with the recipe's `allowed_signers` file. Set `ALLOWED` to `vtium/allowed_signers` for Arch or `ci/allowed_signers` for Debian and Ubuntu. Compare the tag message byte for byte and check the target commit before pushing.

```bash
git -c gpg.ssh.allowedSignersFile="$PWD/$ALLOWED" -c gpg.minTrustLevel=fully verify-tag "refs/tags/$tag"
test "$(git rev-parse "refs/tags/$tag^{commit}")" = "$(git rev-parse HEAD)"
git for-each-ref --format='%(contents:subject)' "refs/tags/$tag" | cmp - "$SIGNED/$TARGET-approval.json"
git push origin "refs/tags/$tag"
```

The tag is public and protected against changes. Confirm the remote tag object matches the local one. Run only the matching command below and wait for the workflow to finish. Debian and Ubuntu share one queue. Run one suite at a time.

```bash
# Arch
gh workflow run draft.yml -R vtium/vtium-arch --ref main
# Debian or Ubuntu
gh workflow run draft.yml -R vtium/vtium-debian --ref main -f "suite=$TARGET"
```

## Review before publishing

The workflow supplies a reminder for the maintainer. Replace that reminder with instructions for the target before final review. Include the pinned public key, independent fingerprint link, verification steps, and any kernel requirement.

When editing a draft through the GitHub API, send the original `tag_name` and `draft: true` with the new body. Preserve the prerelease flag. A body-only update can detach the draft from its tag. Read the release back by numeric ID. Check the tag name, draft flag, asset IDs, and digests again. The temporary URL can change after an edit. Use the latest link for the maintainer.

Check that GitHub still marks each release as a draft and that the workflow ran at the approved recipe commit. Compare every asset name and SHA-256 with the two packages, checksums, signatures, `build.json`, and `delivery.json`. Download each draft into a fresh directory. Run the signature, checksum, and per-file attestation checks from the recipe's delivery guide. Stop on a partial upload or any mismatch. Never replace a published revision.

Test fresh installs, upgrades, and removal with the verified downloads in disposable clients. Repeat the guest checks, including the live shell and saved configuration across an upgrade.

To check a saved look, use a disposable guest. Open the editor on the previous release and save a renamed look with a different font. Disable a palette. Upgrade from the same shell and confirm the shell and console processes survive. After reboot, check the saved configuration, active font, and disabled palette.

Give the maintainer the drafts, test results, and remaining gaps. Wait for a publication decision for each family. After publication, verify immutability and repeat the download checks before linking the packages. Signing repository indexes and enabling subscriptions require separate review.

## Sign the RPMs

Use [the RPM delivery guide](https://github.com/vtium/vtium-rpm/blob/c6ce47bd8c5159ba879ba5244ba96d2514ed06aa/delivery.md). This example uses the workstation helpers for Alpha 18 revision 1. Keep the recovery media offline. Do not mount a recovery volume during a release. Enter secrets only at the local prompts.

### Prepare the four inputs

1. Pin the packaging checkout and verify its signed commits and the upstream files with `ci/verify`. Build offline and test both distributions as in [CONSOLE.md](https://github.com/vtium/vtium-rpm/blob/c6ce47bd8c5159ba879ba5244ba96d2514ed06aa/CONSOLE.md). Record the builder and client image IDs. Review the enforcing guest logs, including login, activation of an idle VT, live upgrade, removal and getty recovery.
2. Set `RECIPE` to the verified RPM checkout. Set `FEDORA` and `TUMBLEWEED` to the private build directories produced by `ci/rehearse-console`. Each contains `trial/unsigned`. Set `INVENTORY` and `SIGNED` to new absolute directory names under private storage. Do not use a directory from a previous run. The four input digests must match the recorded unsigned files. Exclude Alpha 17, disposable signatures and metadata from test repositories.
3. The helper pins the product, version, revision, two distribution suffixes, architectures and signing fingerprint. For another release, update the release-specific checks and test them with a disposable key first. Reject a modified input. Review the helper contents before refreshing their local checksum list.

Run the following in Bash.

```bash
set -euo pipefail
umask 077
HELPERS="$HOME/.local/share/vtium-vault/signing/rpm"
(cd "$HELPERS" && sha256sum --strict -c SHA256SUMS)
mkdir "$INVENTORY"
cp "$RECIPE/ci/release.asc" "$INVENTORY/"
for root in "$FEDORA" "$TUMBLEWEED"; do
    (cd "$root/trial/unsigned" && sha256sum --strict -c SHA256SUMS)
    cp "$root"/trial/unsigned/*alpha.18-1.*.rpm "$INVENTORY/"
done
(cd "$INVENTORY" && LC_ALL=C sha256sum release.asc *.rpm >INVENTORY.sha256 && cat INVENTORY.sha256 && sha256sum INVENTORY.sha256)
gpg --show-keys --fingerprint "$INVENTORY/release.asc"
```

Compare the complete RPM fingerprint with [the independent record](https://packages.vtium.org/#signing-keys). Review all four RPM digests and the public key digest with the maintainer. Set `APPROVED` to the independently recorded digest of `INVENTORY.sha256`. Any change requires a fresh review.

### Sign once on this trusted workstation

```bash
python3 -I "$HELPERS/check" "$INVENTORY" "$APPROVED"
konsole --separate -e /usr/bin/bash "$HELPERS/sign" "$INVENTORY" "$APPROVED" "$SIGNED"
```

Check the inventory displayed in Konsole. The maintainer authorizes the local mount, enters the FIDO2 PIN, touches the YubiKey and supplies the RPM passphrase at the GnuPG prompt. The signer uses the RPM key in the mounted vault and an isolated RPM database. It writes signed copies under `$SIGNED/signed`. Leave the unsigned originals intact.

Require four verification messages, `All four RPM signatures verified.` and `Vault closed. Signing complete.` in `$SIGNED/status`. Check that the signing agent, the private mount and the device mapping have gone away. If the session fails, verify closure before doing anything else. Never publish a partial batch.

### Test the signed copies and publish

Compare the signed files with the unsigned inputs. The signature header changes. The main header and payload must match. Import only the pinned public key into an empty verification database and verify every signature and fingerprint. Repeat the native tests and the offline DNF and Zypper tests with the signed packages. Keep the disposable Alpha 17 upgrade key separate. Use only the production key for the current pair in clean guests. Include the current receipt and the three checksums in each release as the delivery guide describes. Keep the SHA-256 digest of the checksum file in the signed tag message.

Check the GitHub account, immutable release setting, default branch and release tag rules. Run the release verifier locally before pushing protected tags. Stage prerelease drafts and run the delivery workflow with each numeric draft ID. Redownload and verify the draft assets and workflow attestations. Have the maintainer review the notes and authorize publication. Recheck the draft IDs, tag objects, names and hashes before publishing. Never replace an existing release. Verify the public files, signatures, attestations and clients again before linking the releases. Keep subscription repositories separate.
