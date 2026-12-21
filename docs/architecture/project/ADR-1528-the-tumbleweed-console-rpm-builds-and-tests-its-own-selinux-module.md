---
contract: adr/v1
kind: decision
verb: add
capability: process
basis:
  - precedent: ADR-1527
  - operator: aaronsb
    level: guided
    said: "I think each packaging repo will have peculularities"
    via: "Distribution policy discussion, 2026-12-20"
  - evidence: "The enforcing Tumbleweed guest on snapshot 20261219 denies the shell transition from unconfined_service_t and systemd access to ptmx_t. The recovery trial reaches getty after removal."
  - evidence: With sys_admin denied, the Tumbleweed trial obtained a shell once. On another boot the active VT changed to tty3 and no client held DRM master. The broker reported a busy device.
agent:
  name: Codex
  model: GPT-6
considered:
  - operator: aaronsb
    said: "I agree with your order. I like the spectrum animation and we can get that completed."
    via: Alpha 18 priorities, Tumbleweed first, 2026-12-21
  - operator: aaronsb
    said: "1. yes 2. yes 3. yes. let's also ensure we have branch protection enabeld"
    via: 21 December 2026. Item 1 approves the Tumbleweed sys_admin rule for the draft RPM and enforcing guest tests, with no worker capabilities.
  - operator: aaronsb
    said: "adr 1528 is acceptable too; my observation is that these distros are relatively tight in their integration of certain packages it seems."
    via: Alpha 18 review of Fedora and Tumbleweed SELinux policy, 2026-12-21
status: accepted
date: 2026-12-21
deciders:
  - aaronsb
related: []
---

# ADR-1528: The Tumbleweed console RPM builds and tests its own SELinux module

## Summary

Build the console policy with the Tumbleweed headers. Test the signed RPM pair on a pinned Tumbleweed guest with SELinux enforcing. Keep the policy, package dependencies and recovery instructions with the RPM recipe.

## Context

The Tumbleweed package installs in a Zypper client. In a booted guest the password succeeds but the login program cannot start the shell. The distribution supplies its own policy for login and a module for kmscon. The tools and policy packages have different names on Fedora and Tumbleweed.

## Decision

### D1. Build against the target distribution

Apply the service and login boundaries of ADR-1527 D1 to Tumbleweed. Share source where the interfaces match. Compile each module with the headers for its own target. The terminfo package stays independent of the console and its policy.

The Tumbleweed service runs in its own domain. The administrative command and the emergency getty retain their original entry points. The login program chooses the session context through the distribution policy. Keep the permission for the systemd descriptor store limited to reading and writing open PTY masters. This rule affects the entire init domain.

### D2. Check the direct console on a rolling release

For the draft RPM and disposable guests, allow the console domain to use the broker’s existing `sys_admin` capability as in ADR-1527 D2. The permission covers the domain and operations beyond DRM. A compromised broker could use it outside display control. Keep enforcement on and preserve the worker restrictions. Review the trial separately before publication.

Check the installed policy and device handoff on the pinned image. Record the capabilities available to the broker separately from those of the workers. Check that drawing and session workers have no permitted, effective or bounding capabilities and cannot gain privileges on execution.

Apply ADR-1527 D3 to the Tumbleweed pair. Check login, switching between two active consoles, upgrade while a session runs, refusal to remove an active console and recovery after removal. When the pinned image changes, repeat the checks before offering the new target.

## Guest evidence

The Tumbleweed snapshot from 19 December 2026 permits its kmscon domain to use `sys_admin` and `sys_tty_config`. The first console trial omits `sys_admin` in the vtium domain. A login succeeds and the workers have empty capability sets. On repeated boots, the audit log records denials and the kernel reports no DRM master after a switch. A successful shell alone leaves the display handoff unproven.

With the broker permission, the guest passes installation, login, live upgrade, refusal to erase an active console and recovery to getty. Three more boots confirm that each of the six brokers takes DRM master in turn. This evidence covers direct mode with CPU rendering and two revisions of the same upstream release. Seat mode, physical GPUs and upgrades between upstream versions remain open.

## Consequences

The RPM repository can support two distributions with one source tree. A rolling release can change interfaces and login policy between snapshots. A failed trial holds that target back from publication.

## Alternatives Considered

Giving the generic service domain permission to start the shell would affect unrelated services. Shipping a module compiled for Fedora would leave the Tumbleweed interfaces unchecked.
