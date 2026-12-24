---
contract: adr/v1
kind: decision
verb: add
capability: process
basis:
  - operator: aaronsb
    level: directed
    said: "let's implement it ourselves"
    via: "Fedora packaging discussion, 2026-12-20"
  - precedent: ADR-1522
  - evidence: "The enforcing Fedora 44 guest denied a transition from unconfined_service_t when login executed Bash. The Fedora 44 policy headers lack the noatsecure interface in the Fedora 45 headers."
  - evidence: A shared executable label blocked systemctl during recovery. The Fedora builder joined identical executables until the recipe limited duplicate detection to data files. Unloading the policy from a live console left processes with invalid labels.
  - evidence: "Enforcing guests with the published Alpha 18 packages, Fedora 44 and Tumbleweed 20261219, 2026-12-23: vtium shows images sent inline and refuses every image sent as a file, a temporary file or shared memory. A Fedora 44 guest that was permissive before the console started showed all of them."
  - upstream: "fedora-selinux/selinux-policy, rawhide branch, read 2026-12-23: userdom_read_user_home_content_files grants read on every type with the attribute user_home_type. ssh_home_t and gpg_secret_t have that attribute. The policy capability nnp_nosuid_transition is on."
  - operator: aaronsb
    level: guided
    said: "we might need to have directives or configuration options for where things are stored - each packager could set them"
    via: "Review of the draft of D4, 2026-12-23"
  - upstream: "fedora-selinux/selinux-policy, rawhide branch, policy/global_tunables, read 2026-12-23: the booleans use_nfs_home_dirs and use_samba_home_dirs, both off by default."
  - operator: aaronsb
    level: guided
    said: "'where things are stored' is the root owned /etc/vtium.conf which is system imposing"
    via: "Review of the draft of ADR-1527 D4, 2026-12-23"
agent:
  name: Codex
  model: GPT-6
considered:
  - operator: aaronsb
    said: "I permit it"
    via: Fedora policy discussion, permission for the sys_admin rule in the draft RPM and guest tests, 2026-12-20
  - operator: aaronsb
    said: "my rationale is that this is how kmscon works too"
    via: Fedora policy discussion, specifically kmscon on Fedora, 2026-12-20
  - operator: aaronsb
    said: "I accept adr 1527."
    via: Alpha 18 review of Fedora and Tumbleweed SELinux policy, 2026-12-21
  - operator: aaronsb
    said: "ok, let's accept this and move forward [D4, a separate SELinux domain for the image helper]"
    via: Review of the draft of D4, 2026-12-23
  - operator: aaronsb
    said: "I'd follow the system's switch. … we have to implciity trust root owned files. if the system volume itself is nfs mounted, then we trust that too. it's more about ownership and rights on the file system"
    via: Review of the image helper's access to network home directories, 2026-12-23
status: accepted
date: 2026-12-20
deciders:
  - aaronsb
related: []
---

# ADR-1527: The Fedora packager confines console login with SELinux

## Summary

The Fedora packager builds a local SELinux policy with Fedora’s development headers. It tests login in a guest with enforcement on. The policy belongs to the distribution package. The console and the image helper each run in a domain of their own, so only the helper may read a user's images.

## Context

In the Fedora 44 trial the service ran in the generic service domain. Authentication succeeded. SELinux refused the transition from that domain to the user’s shell. The audit log also recorded systemd access to the pseudo-terminal master.

[auhsoj05](https://github.com/auhsoj05) reported a working Fedora 45 configuration and contributed the SELinux rules that made it work. The two Fedora releases supply different login interfaces. Each build needs to use interfaces available on its target.

## Decision

### D1. Give the service its own domain

The packager labels the console executable and matches the installed unit paths. The service enters its own domain. It hands authentication to Fedora’s local login domain. Fedora’s login policy chooses the user’s session domain.

Keep the console’s process split, the service settings, and Fedora’s enforcement in place. Review permissions against the installed files and the guest’s audit log. Record grants that affect processes outside the service. Keep diagnostic denials visible.

The service copy in `/usr/libexec/vtium/` has its own inode. The administrator command and emergency getty use the ordinary binary in `/usr/bin/`. This keeps service management out of the console domain.

To preserve sessions across restarts, systemd holds open pseudo-terminal masters. Fedora checks the receiver as well as the sender. Allow PID 1 to read and write those descriptors. The rule affects the entire init domain. It gives no permission to open the device.

### D2. Allow the broker to acquire DRM master in direct mode

Fedora’s packaged policy for kmscon allows its domain to use `sys_admin` and `sys_tty_config`. We checked Fedora 44 and 45. The maintainer chose that precedent for the Fedora trial.

The first VT can open the card while it is free. A second VT can open the same card while the first owns it. When the second VT takes over, [the kernel checks who may take DRM master](https://github.com/torvalds/linux/blob/master/drivers/gpu/drm/drm_auth.c). A descriptor that has never held master needs a caller with `CAP_SYS_ADMIN`. A working first login can therefore hide a failure on the next VT.

Allow the console domain to use `sys_admin`. SELinux checks the whole domain, and [this capability covers other operations](https://man7.org/linux/man-pages/man7/capabilities.7.html) beyond display control. The rule adds no Linux capabilities to any process. It increases what a compromised broker can do.

Keep the split in ADR-1400 D4. The root broker holds this capability. Check the drawing and session workers for empty permitted, effective, and bounding sets and for `NoNewPrivs`. Check which broker holds the card after a switch in each direction. In seat mode the seat manager handles the devices. The direct mode trial leaves that path open.

### D3. Test the policy with its RPM

Build the policy from reviewed source in the RPM repository. Install the policy and check the labels before enabling the console on an enforcing machine. A failed policy setup must leave a recovery login available.

Check a real shell after authentication and the labels of the running processes. Verify the live upgrade, removal, and return to getty. Keep the publication decision separate for each distribution and release.

Refuse final removal while processes still use the domain. The administrator stops the consoles from a separate login after users have saved their work. An upgrade keeps the domain available.

### D4. Give the image helper a domain of its own

Added 2026-12-23.

A program can send vtium an image as the name of a file, a temporary file or a shared-memory object. The root broker finds out who is logged in and starts the image helper as that user. The helper then opens the file (ADR-1101 D2 and D5). SELinux checks both steps.

**The broker finds the user.** Allow the console domain to read the login process's control group and logind's session and seat records. When it cannot read them, vtium acts as it does before login and refuses every file. These rules give the broker no access to the user's files.

> Added 2026-12-23, from building the policy: vtium notices a login by the owner of the session's terminal, and logind's library reads the control group of process 1. The console domain therefore also opens user terminals for reading and writing, and reads the `/proc` files of login processes and of process 1. SELinux gives the things that these rules cover one label, so they reach further than vtium needs: to every user's terminals, SSH sessions included, and to more than the control groups. File ownership still applies.
>
> The broker also uses the `kill` capability, because the helper runs under the user's account. Without it, a helper that hung outlived its session. The process rules limit the signals to vtium's own domains.

**The helper reads the file.** Label `/usr/bin/vtium-image` with a type of its own, and switch to the helper's domain when the broker starts it. vtium sets no-new-privileges first, and SELinux then allows a change of domain only with the `nnp_transition` permission. Grant that permission for this one switch. The helper's domain gets no capability, no network and no device. It exchanges requests and images with the console only through the descriptors that they pass to each other.

**Name each file type the helper may read.** Allow these:

- ordinary files in a home directory (`user_home_t`) and cached files (`cache_home_t`), where file managers keep thumbnails
- the user's files in `/tmp` and `/dev/shm` (`user_tmp_t`), which the helper may also delete, because the kitty graphics protocol has the terminal remove them
- files that packages install under `/usr`

Do not use the distribution's interface for all home content. It also covers the types of `~/.ssh` and `~/.gnupg`. The helper still runs as the user, so ordinary file permissions apply as well.

> Added 2026-12-23: files in `/run/user` also have the type `user_tmp_t`, so the helper may read those that belong to the user.

**Each packager sets the places.** A packager already chooses where vtium's programs and data go, with `PREFIX` and the build's path settings. The recipe derives its file labels from the same settings, so a helper installed in another folder still gets its label. The list above is the default, and each packager adapts the type names to its distribution.

A place that only some machines need gets an SELinux boolean, a switch that an administrator turns on with `setsebool`. The packager sets its default. Home directories on NFS and Samba follow the distribution's own booleans, `use_nfs_home_dirs` and `use_samba_home_dirs`. Files there normally share one type, so SELinux cannot keep the helper from `~/.ssh` on a network home directory. Removable media get a boolean of vtium's, `vtium_image_read_removable`, which is off by default.

> Decided 2026-12-23: vtium adds no boolean of its own for network home directories. Trust rests on who owns a file and on its permissions, whatever file system holds it. The helper runs as the user and reads only what that user may read, on a network home directory as on a local one.

`vtium.conf` names the folders that vtium itself reads images from, with `image-paths` (ADR-1101 D5). On a system with SELinux, both have to allow a file. `image-paths` can narrow what the policy allows and cannot widen it, so a folder of a type the policy leaves out needs its boolean as well.

**Test each way of sending an image.** In an enforcing guest, send one image inline, from the home directory, from `/tmp`, as a temporary file and through shared memory. Check vtium's reply to each, and that the temporary file and the shared-memory object are gone. Check that the helper runs in its own domain. Check that the helper cannot read a file in `~/.ssh`, and that the broker cannot read one in the home directory. Check each boolean that the package defines, both off and on. Set enforcement before the console starts, because a running console can keep refusing files after enforcement changes.

The Tumbleweed package takes the same rules, built and tested against its own policy (ADR-1528 D1).

## Consequences

The Fedora recipe can follow changes to Fedora’s policy without a new console API. A successful build alone leaves login unverified. The packager needs a booted guest for each supported release.

vtium keeps refusing an image whose file has any other type, such as one under `~/.config`, or one on a USB drive while its boolean is off. A program gets the same reply as for a missing file, so the person has to look in the audit log for the reason. The package's documentation names the booleans. Allowing a type that no boolean covers takes a change to the policy.

Labels protect only what the distribution labels. A secret kept in an ordinary home file has the type `user_home_t`, and the helper may read it. The helper's sandbox limits what it can do with such a file.

## Alternatives Considered

Allowing the generic service domain to start a user shell would affect unrelated services. Reusing another terminal’s executable label would tie vtium’s permissions to that terminal’s policy. The dedicated domain lets the packager review each grant against vtium’s own behavior.

Letting the console domain read the user's files would need fewer rules, because the helper runs in that domain today. The root broker would gain the same access, and a compromised broker could then read home directories that SELinux now closes to it.

Supporting only inline images would need no new rules. Programs that send a file name would show no images on Fedora and Tumbleweed, though the same programs work on distributions without SELinux.
