"""The unapproved lists, the files named unapproved.tsv that list the
baselines the maintainer has not approved yet. A listed baseline is compared
and reported, and fails no run.

Every list has one format, which the Rust crate vtium-unapproved
(tools/unapproved) reads too, with the same refusals and the same messages.
A line that starts with # is a comment, and a blank line is skipped. Every
other line is a row: the baseline's key, a tab, and the reason it waits for
review. A row with no tab, a second tab, no key or no reason, and a key
listed twice, is refused with the file and the line. Each caller checks on
its own that a key names one of its baselines.

References:
- ADR-1503 D10: a baseline written from vtium's own output waits for review.
- ADR-1503 D11: an unapproved baseline is compared and reported, and fails
  no run; each store's list is a file named unapproved.tsv.
"""

FILE = "unapproved.tsv"


def rows(path, name=None):
    """The rows of the list at `path`, as (line, key, reason) in the file's
    order. A bad row raises ValueError, whose message names the list as
    `name`, or as `path` when no name is given, and the line."""
    name = path if name is None else name
    out = []
    first = {}
    with open(path, encoding="utf-8", newline="") as f:
        text = f.read()
    for n, line in enumerate(text.split("\n"), 1):
        line = line.removesuffix("\r")
        if line.startswith("#") or not line.strip():
            continue

        def fault(what):
            return ValueError("%s:%d: %s" % (name, n, what))

        if "\t" not in line:
            raise fault("this row has no tab. A row is the key, a tab and the reason.")
        key, reason = line.split("\t", 1)
        if "\t" in reason:
            raise fault("this row has a second tab. A row is the key, a tab and the reason.")
        if not key:
            raise fault("this row has no key before its tab.")
        if not reason.strip():
            raise fault("%s has no reason after its tab." % key)
        if key in first:
            raise fault("%s is listed twice. It is listed first on line %d." % (key, first[key]))
        first[key] = n
        out.append((n, key, reason))
    return out


def read(path, name=None):
    """The list at `path` as {key: reason}. A bad row raises ValueError, as
    rows() does."""
    return {key: reason for _, key, reason in rows(path, name)}
