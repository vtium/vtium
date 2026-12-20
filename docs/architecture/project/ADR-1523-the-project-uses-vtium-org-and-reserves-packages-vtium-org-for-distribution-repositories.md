---
contract: adr/v1
kind: decision
verb: add
capability: process
basis:
  - operator: aaronsb
    level: directed
    said: "I agree that vtium.org is the cannonical domain."
    via: "the domain discussion on 2026-12-20, with the spelling of vtium.org confirmed in the next message"
  - operator: aaronsb
    level: guided
    said: "we could also use lib.vtium.org as well"
    via: "the same discussion"
  - precedent: ADR-1502
  - precedent: ADR-1508
  - evidence: "At a5bee396b the Docs workflow builds the pages and the Rust reference together. docs/try-in-browser.md points to a separate project on the same origin."
agent:
  name: Codex
  model: GPT-6
status: proposed
date: 2026-12-20
deciders:
  - aaronsb
related: []
---

# ADR-1523: The project uses vtium.org and reserves packages.vtium.org for distribution repositories

## Summary

- **Direction from the maintainer.** The project's canonical address is `https://vtium.org/`.
- **Proposal for review.** Give the library a short address, preserve links through the other registered names, and keep package indexes separate from the website.
- **Trade-off.** A short address for each audience means maintaining certificates and checking redirects for several hosts.
- **Reversibility.** The web server can move. Changing an address in a package manager's configuration requires cooperation from every installation.
- **Probes.** Can the library guide and generated pages share the existing build? Which service should terminate HTTPS for the public names?
- **Inversion.** The project can give readers several ways into one set of pages without maintaining several copies.

## Context

A reader looking for a console, a developer embedding the engine, and a package manager looking for an update need different starting points. The documentation already has a build and a publication path. ADR-1502 D5 assigns the site to GitHub Pages. ADR-1508 D1 puts the generated Rust reference beside the guides under `api/`.

## Decision

### D1. The project address

The project names `vtium.org` as its main domain. The proposed web aliases are `vtium.io`, `vtium.com`, and the `www` name of each of the three domains. A request for `https://www.vtium.io/ansi-art/?from=guide` goes to `https://vtium.org/ansi-art/?from=guide`. The redirect preserves the path and query and always names the same destination host.

### D2. The library and distribution repositories

The proposed address `lib.vtium.org/` takes a developer to the embedding guide at `vtium.org/api/getting-started/`. A path such as `lib.vtium.org/vtium_term/struct.Terminal.html` goes to the same path under `vtium.org/api/`. The Rust reference and guide come from the same revision. The library keeps its own entry point if the documentation moves.

Reserve `packages.vtium.org` for distribution repositories. The website does not answer package requests or hold publishing keys. A package manager needs a repository layout, a verification policy, and a tested upgrade path before the project offers an installation command. Reserving the name leaves the decision on when to publish indexes open.

### D3. Keep the current publication working

The public documentation stays at `https://vtium.github.io/vtium/` while the new addresses are under test. This record assigns names. It leaves the existing publication workflow in place. A change of publisher or of the documentation's base URL needs a review of ADR-1502 D3 and D5.

## Consequences

### What the current build provides

- The Docs workflow builds the HTML pages with Zensical and adds rustdoc with `make site-api`. A static server can serve the assembled directory.
- The browser demo loads on demand from `https://vtium.github.io/vtium-demo/`. It shares the current site's origin. Embedding the demo from another origin needs a browser test.

### What remains before the addresses go live

- Check old links, search, the sitemap, canonical URLs, social cards, Rust paths, and the demo against the public origin. Links in markdown must still work from GitHub.
- Verify certificates for each alias before redirecting visitors. Test temporary redirects first. Keep the old publication reachable while testing the switch.

## Alternatives considered

Separate sites for the library and the console could publish different versions of the same interface. A single build ties the examples to the reference that describes them. Sending requests for every subdomain to the website would also send a package manager an HTML page when it expects a repository index.
