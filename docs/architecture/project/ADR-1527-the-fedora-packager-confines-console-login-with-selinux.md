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
status: accepted
date: 2026-12-20
deciders:
  - aaronsb
related: []
---

# ADR-1527: The Fedora packager confines console login with SELinux

## Summary

The Fedora packager builds a local SELinux policy with Fedora’s development headers. It tests login in a guest with enforcement on. The policy belongs to the distribution package.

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

## Consequences

The Fedora recipe can follow changes to Fedora’s policy without a new console API. A successful build alone leaves login unverified. The packager needs a booted guest for each supported release.

## Alternatives Considered

Allowing the generic service domain to start a user shell would affect unrelated services. Reusing another terminal’s executable label would tie vtium’s permissions to that terminal’s policy. The dedicated domain lets the packager review each grant against vtium’s own behavior.
