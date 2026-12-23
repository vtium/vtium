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
  - evidence: In two private HTTPS tests, pacman 7.1 accepted the signed packages through opaque final paths but failed to retrieve signatures when the final paths ended in package names.
agent:
  name: Codex
  model: GPT-6
considered:
  - operator: aaronsb
    said: "for now, we'll use github pages to publish"
    via: Alpha 18 library documentation discussion, 2026-12-20
  - operator: aaronsb
    said: "once we have consistent sets of pages in github pages, I think thats when we can figure out how to publish onto one vtium.org page"
    via: Alpha 18 library documentation discussion, 2026-12-20
  - operator: aaronsb
    said: "github will hold artifacts for us, we don't want to bear the cost of egress on our websites"
    via: Alpha 18 hosting discussion, 2026-12-20
  - operator: aaronsb
    said: "I think that github ultimately is responsible for holding downloadable artifacts, from a trust perspective and our vtium.org domains and subdomains point downloadable resources there. (the domains are where we keep static content at) - I think that we might end up with a repository in the vtium org for the website(s) too, so all builds and releases are ci pipelines"
    via: Alpha 18 hosting discussion, 2026-12-20
  - operator: aaronsb
    said: "my actual need is to publish static pages, but I don't want them on github pages"
    via: Hosting and domain review, 2026-12-21
  - operator: aaronsb
    said: "I've gone through the ADRs and accept them"
    via: Maintainer review of the eight outstanding Alpha 18 proposals, 2026-12-21
status: accepted
date: 2026-12-20
deciders:
  - aaronsb
related: []
---

# ADR-1523: The project uses vtium.org and reserves packages.vtium.org for distribution repositories

## Summary

- **Direction from the maintainer.** The project's canonical address is `https://vtium.org/`.
- **Proposal for review.** Serve the documentation, Rust guide, and download links as static pages on Cloud Run. GitHub hosts the release files.
- **Trade-off.** A short address for each audience means maintaining certificates and checking redirects for several hosts.
- **Reversibility.** The web server can move. Changing an address in a package manager's configuration requires cooperation from every installation.
- **Probes.** Do the aliases preserve the path and query? Can a reader follow a Rust example to its source and load the demo from the console guide?
- **Inversion.** The project can give readers several ways into one set of pages without maintaining several copies.

## Context

A reader looking for a console, a developer embedding the engine, and a package manager looking for an update need different starting points. The documentation already has a build and a publication path. ADR-1502 D5 assigns the site to GitHub Pages. ADR-1508 D1 puts the generated Rust reference beside the guides under `api/`.

## Decision

### D1. The project address

The project names `vtium.org` as its main domain. The web aliases are `vtium.io`, `vtium.com`, and the `www` name of each of the three domains. A request for `https://www.vtium.io/ansi-art/?from=guide` goes to `https://vtium.org/ansi-art/?from=guide`. The redirect preserves the path and query and always names the same destination host.

### D2. The library and distribution repositories

The address `lib.vtium.org/` serves the standalone library site from D4. Keep short links such as `lib.vtium.org/vtium_term/struct.Terminal.html` working with a redirect to `/api/vtium_term/struct.Terminal.html` on that host. The Rust reference and guide come from the same revision. The library keeps its own entry point if the documentation moves.

[Downloads](https://packages.vtium.org/) links to the release files on GitHub. Reserve the package index paths on this host for the distribution repositories. Until a repository is available, requests for its files return HTTP 404. Each package manager needs a verification policy and a tested upgrade path before the project offers a subscription.

### D3. Serve the public sites on Cloud Run

One nginx container serves static files for the three hosts. Cloud Run maps the eight names in D1 and D2 to the same service and terminates HTTPS with Google-managed certificates. The aliases return HTTP 302. The console site also redirects `/downloads/` to the downloads host.

The production build uses `https://vtium.org/` for the console's canonical links, social cards, and sitemap. This changes the public address in ADR-1502 D3 and D5. The existing Docs workflow still builds the GitHub Pages copy with its original base URL. Publishing that copy does not change the Cloud Run revision.

### D4. Build the library pages from a selected revision

The `vtium/libvtium-docs` repository holds a revision number, a site template and the build. It reads the guide, examples, doc comments and Rust source from one commit of `vtium/vtium`. A change to the pin rebuilds the pages. A reader can look up an item, open its source and find the full revision in GitHub.

The library reference identifies its feature set. A revision under development can differ from the console site's main branch. Keep links between the guide, reference and source inside the selected revision. The console's Docs workflow continues to publish its own revision under `/api/`.

Keep the library’s internal links relative so the same build works in the preview and at `lib.vtium.org`.

### D5. GitHub serves the downloads

Each repository attaches its downloadable files to a [GitHub Release](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases). These include the console sources, demo images, packages, signatures, and checksums. The website links directly to the owner's release asset at a specific tag. Download traffic goes from GitHub to the client. The website never stores, proxies, or caches the files.

When a packager offers subscriptions, `packages.vtium.org` will serve small signed indexes and HTTP redirects for that repository. Each packager generates exact redirects from the verified release manifest. For example, an APT request for a file under `pool/` gets a redirect to that file on the Debian packager's release. Keep the package path and the GitHub asset name as separate fields. Use the published download URL. A temporary URL that GitHub returns during a download can expire. Reject unknown paths and retain older mappings while clients can still use their indexes.

The packager checks each uploaded file against the approved digest before adding its route. Test the redirects with the native client, including any detached signatures. The client must still enforce ADR-1524. Offer only direct downloads for a target whose client cannot follow the redirects. A proxy would put every downloaded byte on the project's hosting bill.

In a private HTTPS trial, APT followed two redirects and installed both packages. With pacman 7.1 the final path mattered. When that path ended in the package name, the client appended `.sig` to the query and failed to fetch the signature. When the final path used an opaque identifier and the query carried the filename, the client fetched each signature through the original host. Both packages installed with signature checks required.

The second trial reproduced the form of a GitHub release redirect observed on 21 December 2026. GitHub can change that form. Test the actual release URLs with the default client before offering a subscription. An external downloader would change downloads for every repository on the machine.

### D6. Separate site deployment from artifact publication

The [website repository](https://github.com/vtium/website) selects the console and library revisions, builds the downloads page, and configures routing. Its CI workflow checks links against the selected releases and previews the site before deployment. Each project keeps its own build and release workflow. The website needs read access to published releases and no package signing keys or release permissions.

For a site change, check the assembled files and host routing in the preview. Deploy the image without traffic and verify its health before switching traffic. Keep the previous revision available for rollback.

Before publishing a package index, validate the packager's signed metadata and route list in a separate step. Keep the previous working snapshot on failure.

## Consequences

The browser demo loads on demand from `https://vtium.github.io/vtium-demo/`. It runs on a different origin from the public console guide. The browser check loads the embedded frame and verifies that the start button is visible and ready to click.

On 21 December 2026 the deployment passed 38 public route checks and certificate checks for all eight names. The checks covered the redirects, downloads, and Rust reference. The browser walkthrough also exercised search and Rust source navigation.

## Alternatives considered

Copying the library sources into a second repository would give the examples and reference two places to change. Selecting a revision keeps them together. Sending requests for every subdomain to the website would also send a package manager an HTML page when it expects a repository index.
