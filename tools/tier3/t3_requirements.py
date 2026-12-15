#!/usr/bin/env python3
"""The requirement each of tier 3's test cases verifies, and the orphan
tests that verify none yet.

A requirement is a row of ADR-1000's tables, named by its id (`sgr.bold`,
`DEC-2026`), or a numbered decision of a record, named as `ADR-1401 D16`.
Tier 3 links its test cases to requirements in two places:

- a screen script's `# covers:` line (guest/screens/NAME.sh), in the form
  of tier 1's `# covers:` tags: the requirements separated by commas. A
  showcase scene that draws a run view (its `run_view GRID ID...` line)
  has none: its link is the requirements its test cases' `covers` fields
  name;
- `t3_scenario.REQUIREMENTS`, the same form for each variant that is an
  end-to-end system test, one that checks what the installed vtium does on
  the guest beyond drawing its screens. `t3_scenario.CONFIGURATIONS` names
  the variants that are only test configurations: each draws screens,
  whose own lines link them.

A screen script without a `# covers:` line, and a variant whose entry is
empty, is an orphan test. `check` reports every link that names no row or
decision, and the run of this file lists the orphans with their counts, as
ADR-1503 D11's check starts as a report.

Usage:
    t3_requirements.py          list the orphan tests and count the links

References:
- ADR-1503 D11: each test case traces to a requirement, a row of a
  requirement table or a numbered decision of an ADR, and a check reports
  an orphan test.
"""

import csv
import glob
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import t3_evaluate  # noqa: E402
import t3_scenario  # noqa: E402
from t3_common import GUEST, ROOT  # noqa: E402

TABLES = [os.path.join(ROOT, "docs", "architecture", "term", name)
          for name in ("ADR-1000-modes.tsv", "ADR-1000-features.tsv")]
RECORDS = os.path.join(ROOT, "docs", "architecture")
SCREENS = os.path.join(GUEST, "screens")

# One requirement in a link: a decision of a record, or a row's id, which
# holds no space or comma.
DECISION = re.compile(r"^ADR-(\d+) D(\d+)$")
ROW = re.compile(r"^[A-Za-z0-9][A-Za-z0-9.-]*$")


def parse(link):
    """The requirements a link names, in its order: `link` is the text
    after `covers:`, the requirements separated by commas."""
    return [part.strip() for part in link.split(",") if part.strip()]


def rows(tables=TABLES):
    """The ids of the rows of ADR-1000's tables."""
    ids = set()
    for path in tables:
        with open(path, newline="") as f:
            ids.update(row["id"] for row in csv.DictReader(f, delimiter="\t",
                                                           quoting=csv.QUOTE_NONE))
    return ids


def decisions(number, records=RECORDS):
    """The numbers of the decisions the record ADR-`number` holds, its
    `### DN:` headings, or None when no record has that number."""
    paths = glob.glob(os.path.join(records, "*", "ADR-%s-*.md" % number))
    if not paths:
        return None
    with open(paths[0]) as f:
        return {int(m.group(1)) for m in re.finditer(r"^### D(\d+)\b", f.read(), re.M)}


def check(links, known_rows=None, records=RECORDS):
    """An error for each requirement in `links`, {test: link}, that names no
    row of ADR-1000's tables and no decision of a record, and for a link
    that cannot be read."""
    known_rows = rows() if known_rows is None else known_rows
    held = {}
    errors = []
    for test, link in sorted(links.items()):
        if link.strip() and not parse(link):
            errors.append("%s: the link %r names no requirement" % (test, link))
        for part in parse(link):
            m = DECISION.match(part)
            if m:
                number, decision = m.group(1), int(m.group(2))
                if number not in held:
                    held[number] = decisions(number, records)
                if held[number] is None:
                    errors.append("%s: %s names no record" % (test, part))
                elif decision not in held[number]:
                    errors.append("%s: ADR-%s has no decision D%d" % (test, number, decision))
            elif not ROW.match(part):
                errors.append("%s: %r is neither a row's id nor a decision written as "
                              "ADR-NNNN DN" % (test, part))
            elif part not in known_rows:
                errors.append("%s: %s is no row of ADR-1000's tables" % (test, part))
    return errors


def screen_links(screens=SCREENS):
    """{screen: link} for each screen script, "" for one with no
    `# covers:` line; several lines join. A showcase scene that draws a run
    view carries no line of its own: its link is its test cases'
    (t3_showcase.run_view_links)."""
    import t3_showcase  # its own imports reach far, so only when asked
    views = t3_showcase.run_view_links(screens)
    out = {}
    for path in sorted(glob.glob(os.path.join(screens, "*.sh"))):
        name = os.path.basename(path)[:-3]
        out[name] = ", ".join(t3_evaluate.header(None, path)["covers"]) or views.get(name, "")
    return out


def variant_links():
    """{variant: link} for each variant t3_scenario.REQUIREMENTS names."""
    return dict(t3_scenario.REQUIREMENTS)


def main(argv=None):
    screens, variants = screen_links(), variant_links()
    errors = check({"screen " + k: v for k, v in screens.items()}) + check(
        {"variant " + k: v for k, v in variants.items()})
    for error in errors:
        print("t3_requirements: %s" % error, file=sys.stderr)
    for kind, links in (("screen", screens), ("variant", variants)):
        orphans = sorted(k for k, v in links.items() if not parse(v))
        print("%ss: %d linked, %d orphans%s" % (kind, len(links) - len(orphans), len(orphans),
                                                ": " + ", ".join(orphans) if orphans else ""))
    print("variants that are test configurations: %d" % len(t3_scenario.CONFIGURATIONS))
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
