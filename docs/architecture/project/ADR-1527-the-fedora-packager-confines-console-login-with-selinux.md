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
status: proposed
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

A contributor reported a working Fedora 45 configuration. The two Fedora releases supply different login interfaces. Each build needs to use interfaces available on its target.

## Decision

### D1. Give the service its own domain

The packager labels the console executable and matches the installed unit paths. The service enters its own domain. It hands authentication to Fedora’s local login domain. Fedora’s login policy chooses the user’s session domain.

Keep the console’s process split, the service settings, and Fedora’s enforcement in place. Review permissions against the installed files and the guest’s audit log. Record grants that affect processes outside the service. Keep diagnostic denials visible.

The service copy in `/usr/libexec/vtium/` has its own inode. The administrator command and emergency getty use the ordinary binary in `/usr/bin/`. This keeps service management out of the console domain.

To preserve sessions across restarts, systemd holds open pseudo-terminal masters. Fedora checks the receiver as well as the sender. Allow PID 1 to read and write those descriptors. The rule affects the entire init domain. It gives no permission to open the device.

### D2. Test the policy with its RPM

Build the policy from reviewed source in the RPM repository. Install the policy and check the labels before enabling the console on an enforcing machine. A failed policy setup must leave a recovery login available.

Check a real shell after authentication and the labels of the running processes. Verify the live upgrade, removal, and return to getty. Keep the publication decision separate for each distribution and release.

Refuse final removal while processes still use the domain. The administrator stops the consoles from a separate login after users have saved their work. An upgrade keeps the domain available.

## Consequences

The Fedora recipe can follow changes to Fedora’s policy without a new console API. A successful build alone leaves login unverified. The packager needs a booted guest for each supported release.

## Alternatives Considered

Allowing the generic service domain to start a user shell would affect unrelated services. Reusing another terminal’s executable label would tie vtium’s permissions to that terminal’s policy. The dedicated domain lets the packager review each grant against vtium’s own behavior.
