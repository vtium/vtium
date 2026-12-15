#!/usr/bin/env python3
"""The showcase: screens of what vtium draws on an ordinary monitor, captured
by tier 3's variant showcase-1920x1080 for the documentation (ADR-1502 D6).

The variant's cases carry the status `capture`: they pass and judge
nothing, and no baseline judges them. This module holds what the variant needs
beyond the harness:

- the fonts, each pinned by its URL and SHA-256 and fetched into a cache
  outside the tree, as the specimens pin theirs, and carried into the guest
  on the run's disc (`fetch`, `disc_fonts`);
- the sixel and kitty pictures the pictures scene sends, which this module
  computes from a few lines of arithmetic, so nothing is downloaded
  (`pictures`), and the gallery the shell scene shows, its pictures and
  the gallery tool, which t3_showcase_gallery.py puts on the disc;
- vtium's named palettes, read from vtium-term's table for the color scene
  (`palettes`);
- the run views: a scene that shows test cases of vtium's test repository
  names them and its grid on a line `run_view GRID ID...` (`run_views`),
  and the specimens tool lays them out side by side and writes their
  bytes, which the disc carries in run-views/ (`specimens_run_view`); the
  scene's requirements are its test cases' (`run_view_links`);
- the scenes, which it finds by the category and hero lines in their
  headers (`scenes`), and the figures of behaviours in docs/figures/
  (`figures`), with the check of both sets of header lines
  (`header_faults`);
- the pages: each scene's capture copied into docs/showcase/, the fonts
  scene's four captures cropped to their bands and stacked, the two
  small-machine baselines copied beside them, the grid of nine panes cut
  out of nine screens (`grid`), the showcase page with each category's
  hero, and a page for each category with its scenes and figures, with
  the source of each font and each photograph (`compose`).

    t3_showcase.py fetch-fonts          fetch the pinned fonts into the cache
    t3_showcase.py compose [--out DIR]  write the showcase from the last run
    t3_showcase.py grid [--out DIR]     write the grid from the screens in DIR
"""

import argparse
import datetime
import hashlib
import io
import json
import math
import os
import re
import shutil
import subprocess
import sys
import tarfile
import zipfile
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import t3_evaluate  # noqa: E402
import t3_showcase_gallery as gallery  # noqa: E402
import t3img  # noqa: E402
from t3_common import GUEST, REPORT, ROOT, RUNDIR, rel  # noqa: E402

VARIANT = "showcase-1920x1080"
SPECIMEN_FONTS = os.path.join(ROOT, "tools", "specimens", "src", "fonts.rs")
TIER2_FONTS = os.path.join(ROOT, "tools", "tier2", "src", "fonts.rs")
PALETTE_RS = os.path.join(ROOT, "crates", "vtium-term", "src", "palette.rs")
# Where the guest finds the fonts: under /usr/local/share/fonts, where the
# glyph helper reads outline fonts (docs/managing-vtium.md, Fonts).
GUEST_FONTS = "/usr/local/share/fonts/vtium-showcase"
# Where the page and its images go, from the repository's root.
OUT = os.path.join(ROOT, "docs", "showcase")


def cache_dir():
    """The cache the pinned fonts are fetched into, beside the specimens'."""
    base = os.environ.get("XDG_CACHE_HOME") or os.path.expanduser("~/.cache")
    return os.path.join(base, "vtium", "showcase", "fonts")


def rust_pin(rs, file):
    """(url, sha256) of the font `file` that the Rust source `rs` pins:
    tools/specimens/src/fonts.rs (SPECIMEN_FONTS), whose pin names its URL
    in a field `url`, or tools/tier2/src/fonts.rs (TIER2_FONTS), whose pin
    names it in `Origin::Url`. A font the showcase shares with another set
    is pinned in one place."""
    with open(rs) as f:
        text = f.read()
    for block in re.findall(r"Pinned \{(.*?)\}", text, re.S):
        fields = dict(re.findall(r'(\w+): "([^"]*)"', block))
        if fields.get("file") != file:
            continue
        origin = re.search(r'Origin::Url\(\s*"([^"]*)"', block)
        url = fields.get("url") or (origin and origin.group(1))
        if url:
            return url, fields["sha256"]
    raise ValueError("%s pins no font %s by its URL" % (rel(rs), file))


class Font:
    """One pinned font: its name, version and license as the page gives
    them, what the showcase draws with it, where it comes from in words,
    the download's URL and SHA-256, the file in that download when it is an
    archive (`member`, None when the download is the font), the font file's
    name in the cache and the guest, and that file's SHA-256."""

    def __init__(self, name, version, license, used, source, url, sha256, file,
                 file_sha256=None, member=None):
        self.name, self.version, self.license = name, version, license
        self.used, self.source = used, source
        self.url, self.sha256, self.member = url, sha256, member
        self.file, self.file_sha256 = file, file_sha256 or sha256

    def guest_path(self):
        return "%s/%s" % (GUEST_FONTS, self.file)


def _specimen(name, version, license, used, file):
    url, sha256 = rust_pin(SPECIMEN_FONTS, file)
    return Font(name, version, license, used,
                "the release's file, pinned by tools/specimens/src/fonts.rs", url, sha256, file)


def _tier2(name, version, license, used, file):
    url, sha256 = rust_pin(TIER2_FONTS, file)
    return Font(name, version, license, used,
                "the Noto project's monthly release 24.9.1 on GitHub, pinned by "
                "tools/tier2/src/fonts.rs", url, sha256, file)


# The Noto project's monthly release of September 2024, from which the
# scripts scene's fonts come, as tier 2's Noto Sans Hebrew and Noto Sans
# Arabic do.
NOTO_2409 = ("https://github.com/notofonts/notofonts.github.io/raw/noto-monthly-release-24.9.1/"
             "fonts/%s/hinted/ttf/%s-Regular.ttf")


def _noto(script, version, used, sha256):
    family = "NotoSans" + script
    return Font("Noto Sans " + script, version, "SIL Open Font License 1.1", used,
                "the Noto project's monthly release 24.9.1 on GitHub",
                NOTO_2409 % (family, family), sha256, family + "-Regular.ttf")


# Every font the showcase draws with that vtium does not carry in its own
# tree. GNU Unifont is vtium's built-in font, so it needs no pin (BUILTIN).
FONTS = [
    Font("Iosevka Term", "34.9.1", "SIL Open Font License 1.1",
         "every scene's text, and a band of the fonts scene",
         "the project's release on GitHub, PkgTTF-IosevkaTerm-34.9.1.zip",
         "https://github.com/be5invis/Iosevka/releases/download/v34.9.1/"
         "PkgTTF-IosevkaTerm-34.9.1.zip",
         "3bd57a66a7f1e429a131d3bc35f4d0f3a8eb722f2fe8f59f595e424bda9a33c9",
         "IosevkaTerm-Regular.ttf",
         "430ad4f56c6cd82e4c954efb6dd4b3e2b4cc2b2b1bd4f8143f3d3800096f32b4",
         member="IosevkaTerm-Regular.ttf"),
    Font("Terminus", "4.49.1", "SIL Open Font License 1.1",
         "the bitmap band of the fonts scene, ter-v32n (16x32 cells)",
         "Arch Linux's terminus-font 4.49.1-8 in the archive snapshot 2026/10/20 that tier 3 "
         "pins, which builds the PSF files from the release's BDF sources",
         "https://archive.archlinux.org/repos/2026/10/20/extra/os/x86_64/"
         "terminus-font-4.49.1-8-any.pkg.tar.zst",
         "131b20ba0fcdaa98b7b26ae07939d67108b80770ed6ebcb746c4885f9642ea9f",
         "ter-v32n.psf.gz",
         "5ce141e1d3964bb25e11345e60a221f22ab12dd1ca49bee02bbae3cb035d7e63",
         member="usr/share/kbd/consolefonts/ter-v32n.psf.gz"),
    _specimen("JetBrains Mono", "2.304", "SIL Open Font License 1.1",
              "the second outline band of the fonts scene", "JetBrainsMono-Regular.ttf"),
    Font("Noto Sans CJK SC", "2.004", "SIL Open Font License 1.1",
         "Chinese, Japanese and Korean, which Iosevka Term lacks",
         "the Noto project's release Sans2.004 on GitHub",
         "https://github.com/notofonts/noto-cjk/raw/Sans2.004/Sans/OTF/SimplifiedChinese/"
         "NotoSansCJKsc-Regular.otf",
         "2c76254f6fc379fddfce0a7e84fb5385bb135d3e399294f6eeb6680d0365b74b",
         "NotoSansCJKsc-Regular.otf"),
    Font("Noto Sans Thai", "2.002", "SIL Open Font License 1.1",
         "Thai, which Iosevka Term lacks",
         "the Noto project's release NotoSansThai-v2.002 on GitHub",
         "https://github.com/notofonts/thai/releases/download/NotoSansThai-v2.002/"
         "NotoSansThai-v2.002.zip",
         "af889cc673fc714060ce5e4e088fbad32aa4c0571a19958efeaff128a22da485",
         "NotoSansThai-Regular.ttf",
         "61cf814eec46b294d6ea4401ac295d0cecd5207bd2331dcc5a15e7301d30ee44",
         member="NotoSansThai/hinted/ttf/NotoSansThai-Regular.ttf"),
    _specimen("Noto Color Emoji", "2.051", "SIL Open Font License 1.1", "color emoji",
              "NotoColorEmoji.ttf"),
    _noto("Devanagari", "2.006", "Hindi in the scripts scene",
          "306b53ecfb182a504dd8a7446093c316387d2fd8dc350d0792ed1753fe0996cd"),
    _noto("Bengali", "2.003", "Bengali in the scripts scene",
          "9f8b4dd091f19b111d24ea18daae81bea8684cc67de17ea1acd797e144bf20ba"),
    _tier2("Noto Sans Arabic", "2.012", "SIL Open Font License 1.1",
           "Arabic in the scripts scene", "NotoSansArabic-Regular.ttf"),
    _tier2("Noto Sans Hebrew", "3.001", "SIL Open Font License 1.1",
           "Hebrew in the scripts scene", "NotoSansHebrew-Regular.ttf"),
    _noto("Georgian", "2.005", "Georgian in the scripts scene",
          "d3e33254b09e7bb2c5cf0f17e554b80462056c5a107097f258d495168c3a9346"),
    _noto("Ethiopic", "2.102", "Amharic in the scripts scene, in the Ethiopic script",
          "f6f7fc379db9438959a2b0527e7a2cf36ea9c84626d56ec444fff37fc24c3c10"),
    _tier2("Noto Sans Tamil", "2.004", "SIL Open Font License 1.1",
           "Tamil in the syllables scene", "NotoSansTamil-Regular.ttf"),
    _tier2("Noto Sans Kannada", "2.005", "SIL Open Font License 1.1",
           "Kannada in the syllables scene", "NotoSansKannada-Regular.ttf"),
    _specimen("Symbols Nerd Font Mono", "3.4.0", "MIT", "the prompt's symbols",
              "SymbolsNerdFontMono-Regular.ttf"),
]
# vtium's built-in font, which the fonts scene draws at twice its size.
BUILTIN = {"name": "GNU Unifont", "version": "17.0.03, built into vtium",
           "license": "SIL Open Font License 1.1 (COPYING)",
           "used": "a band of the fonts scene, at twice its 8x16 size",
           "source": "vtium's own tree, crates/vtium-font/data/unifont.hex"}


def pinned(file):
    """The font of FONTS whose file is `file`."""
    for font in FONTS:
        if font.file == file:
            return font
    raise ValueError("t3_showcase.FONTS pins no font %s" % file)


def tier2_pinned(file, rs=TIER2_FONTS):
    """The font `file` as tools/tier2/src/fonts.rs (`rs`) pins it, its
    `Pinned` block naming its file, its SHA-256 and where it comes from: a
    URL (`Origin::Url`), or a member of an archive (`Origin::Member`) whose
    `Archive` block in the same source names the archive's URL and
    SHA-256. Tier 3's text font set takes its fonts from here
    (t3_scenario.TEXT_FONTS), so tier 2 and tier 3 draw the same files."""
    with open(rs) as f:
        text = f.read()
    for block in re.findall(r"Pinned \{(.*?)\}", text, re.S):
        fields = dict(re.findall(r'(\w+): "([^"]*)"', block))
        if fields.get("file") != file:
            continue
        url = re.search(r'Origin::Url\(\s*"([^"]*)"', block)
        if url:
            return Font(file, None, None, "tier 3's text font set",
                        "pinned by tools/tier2/src/fonts.rs", url.group(1), fields["sha256"], file)
        member = re.search(r'Origin::Member\(\s*&(\w+),\s*"([^"]*)"', block)
        if member:
            archive = re.search(r"const %s: Archive = Archive \{(.*?)\}" % member.group(1),
                                text, re.S)
            if archive:
                a = dict(re.findall(r'(\w+): "([^"]*)"', archive.group(1)))
                return Font(file, None, None, "tier 3's text font set",
                            "pinned by tools/tier2/src/fonts.rs", a["url"], a["sha256"], file,
                            fields["sha256"], member=member.group(2))
    raise ValueError("%s pins no font %s by a URL or an archive" % (rel(rs), file))


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def fault(directory, font):
    """Why `font`'s file in `directory` cannot be used: absent, or not the
    pinned bytes. None when it is the pinned file."""
    path = os.path.join(directory, font.file)
    if not os.path.isfile(path):
        return "%s is not in %s" % (font.file, directory)
    got = sha256_file(path)
    if got != font.file_sha256:
        return "%s has SHA-256 %s, not %s" % (font.file, got, font.file_sha256)
    return None


def extract(font, download):
    """The bytes of `font`'s file in the archive `download`: a zip archive,
    a tar archive compressed with bzip2, or a pacman package (a tar archive
    compressed with zstd, which the zstd program decompresses)."""
    if download.endswith(".zip"):
        with zipfile.ZipFile(download) as z:
            return z.read(font.member)
    if download.endswith(".tar.bz2"):
        with tarfile.open(download, "r:bz2") as t:
            return t.extractfile(font.member).read()
    if download.endswith(".tar.zst"):
        tar = subprocess.run(["zstd", "-dc", download], check=True,
                             capture_output=True).stdout
        with tarfile.open(fileobj=io.BytesIO(tar)) as t:
            return t.extractfile(font.member).read()
    raise ValueError("%s: an archive of no kind this module reads" % download)


def fetch(directory=None, fonts=FONTS, curl=("curl", "-fsSL", "--retry", "3")):
    """Fetches each font of `fonts` the cache `directory` lacks with curl,
    checking the download's SHA-256 and then the font file's; a download or
    a file that does not match is removed and the fetch fails. Returns the
    directory."""
    directory = directory or cache_dir()
    downloads = os.path.join(directory, "downloads")
    os.makedirs(downloads, exist_ok=True)
    for font in fonts:
        if fault(directory, font) is None:
            continue
        download = os.path.join(downloads, os.path.basename(font.url))
        if not os.path.isfile(download) or sha256_file(download) != font.sha256:
            part = download + ".part"
            subprocess.run(list(curl) + ["-o", part, font.url], check=True)
            got = sha256_file(part)
            if got != font.sha256:
                os.unlink(part)
                raise RuntimeError("%s has SHA-256 %s, not %s" % (font.url, got, font.sha256))
            os.replace(part, download)
        path = os.path.join(directory, font.file)
        if font.member is None:
            shutil.copyfile(download, path + ".part")
        else:
            with open(path + ".part", "wb") as f:
                f.write(extract(font, download))
        os.replace(path + ".part", path)
        why = fault(directory, font)
        if why:
            os.unlink(path)
            raise RuntimeError(why)
    return directory


def disc_fonts(disc, directory=None):
    """Copies every pinned font from the cache into the disc's
    showcase-fonts/, which guest/setup installs into GUEST_FONTS. Fails,
    naming the command that fetches them, when one is missing or not the
    pinned file."""
    directory = directory or cache_dir()
    for font in FONTS:
        why = fault(directory, font)
        if why:
            raise RuntimeError("%s; tools/tier3/showcase.sh fetches the pinned fonts (or "
                               "python3 tools/tier3/t3_showcase.py fetch-fonts)" % why)
    out = os.path.join(disc, "showcase-fonts")
    os.makedirs(out, exist_ok=True)
    for font in FONTS:
        shutil.copyfile(os.path.join(directory, font.file), os.path.join(out, font.file))


# The showcase's categories, in the order the page shows them, each named as
# a scene's "# category:" line spells it. The shell session alone names the
# front page, a value of its own: it is the front page's hero.
CATEGORIES = ["text and fonts", "scripts and emoji", "styles and modes", "color",
              "lines and blocks", "pictures", "input and pointer", "displays and VTs",
              "small machines"]
FRONT_PAGE = "front page"
SHELL = "showcase-shell.sh"
SMALL_MACHINES = "small machines"
# Where the scenes and the figures are.
SCREENS_DIR = os.path.join(GUEST, "screens")
FIGURES = os.path.join(ROOT, "docs", "figures")
# The fonts scene is four screens, one in each font, whose captures compose
# crops and stacks into one image. Its caption, alt text and header lines
# are those of showcase-fonts.inc, and the band scripts carry no category.
FONTS_HEADER = "showcase-fonts.inc"
FONT_BANDS = ["showcase-fonts-iosevka", "showcase-fonts-terminus", "showcase-fonts-unifont",
              "showcase-fonts-jetbrains"]


class Scene:
    """One scene of the showcase: the script whose header gives its caption,
    alt text, category and hero line; the cases it is made of, one screen
    each; its image in docs/showcase; its category, as its header spells
    it, or None; and whether it is its category's hero."""

    def __init__(self, script, cases, image, category, hero):
        self.script, self.cases, self.image = script, cases, image
        self.category, self.hero = category, hero


def fields(path):
    """The header fields of the script at `path` (t3_evaluate.header).
    t3_evaluate.header joins its argument to the guest's screens, and a
    join with an absolute path gives that path, so `path` may lie in any
    directory."""
    return t3_evaluate.header(None, os.path.abspath(path))


def scene_of(script, cases, image, screens):
    head = fields(os.path.join(screens, script))
    category = head["category"][0] if head["category"] else None
    return Scene(script, cases, image, category, head["hero"] == ["yes"])


def scenes(screens=SCREENS_DIR):
    """The scenes in the directory `screens`: every script showcase-NAME.sh
    whose header names a category, its image NAME.png, the shell session's
    hero.png, and the fonts scene, whose header is FONTS_HEADER's and whose
    cases are FONT_BANDS. So a card adds a scene by adding its script, and
    edits no list here. The shell session comes first, then each category
    in the order of CATEGORIES, the hero first and the other scenes by
    name, and a category no list names last. The variant draws the scenes
    in this order. Each scene switches the console to its own font set
    first, so the order changes nothing on the screen.

    References:
    - ADR-1502 D6, "How the showcase finds its scenes": a scene is found by
      its header, and the fonts scene's bands stay listed."""
    found = []
    for script in sorted(os.listdir(screens)):
        name = script[:-len(".sh")]
        if not (script.startswith("showcase-") and script.endswith(".sh")) or name in FONT_BANDS:
            continue
        scene = scene_of(script, [name], name[len("showcase-"):] + ".png", screens)
        if scene.category:
            if script == SHELL:
                scene.image = "hero.png"
            found.append(scene)
    if os.path.exists(os.path.join(screens, FONTS_HEADER)):
        fonts = scene_of(FONTS_HEADER, FONT_BANDS, "fonts.png", screens)
        if fonts.category:
            found.append(fonts)
    order = [FRONT_PAGE] + CATEGORIES
    return sorted(found, key=lambda s: (order.index(s.category) if s.category in order
                                        else len(order), not s.hero, s.script))


def figure_fields(path):
    """The comment lines an SVG figure starts with, by field: its
    "category:", "caption:" and "alt:" lines, read up to the first line
    that is not such a comment. An XML declaration before them is
    skipped."""
    out = {"category": [], "caption": [], "alt": []}
    with open(path) as f:
        for line in f:
            line = line.strip()
            if line.startswith("<?xml"):
                continue
            if not (line.startswith("<!--") and line.endswith("-->")):
                break
            key, sep, text = line[4:-3].strip().partition(": ")
            if not sep or key not in out:
                break
            out[key].append(text.strip())
    return out


class Figure:
    """One figure the showcase shows: its file's name in docs/figures, its
    category, caption and alt text, whether its claim file, NAME.claims.tsv,
    lies beside it, and, for a figure another page already shows, that
    page (None for the showcase's own figures)."""

    def __init__(self, file, category, caption, alt, claims, page=None):
        self.file, self.category, self.caption, self.alt = file, category, caption, alt
        self.claims, self.page = claims, page


def claim_file(directory, file):
    return os.path.exists(os.path.join(directory, file[:-len(".svg")] + ".claims.tsv"))


def own_figure(directory, file):
    """The showcase's own figure `file`, showcase-NAME.svg, whose first
    comment lines give its category, caption and alt text."""
    head = figure_fields(os.path.join(directory, file))
    return Figure(file, head["category"][0] if head["category"] else None,
                  " ".join(head["caption"]), " ".join(head["alt"]), claim_file(directory, file))


# The file in the figures' directory that lists the figures the showcase
# borrows from other pages, one a line: the figure's file, its category,
# the page under docs/ that already shows it, and the caption the showcase
# gives it. The alt text is the one that page gives the figure.
BORROWED = "showcase-borrowed.tsv"


def page_alt(path, file):
    """The alt text the page at `path` gives the figure `file`, from its
    image line `![ALT](../figures/FILE)`, or None when the page shows no
    such figure or does not exist."""
    if not os.path.isfile(path):
        return None
    with open(path) as f:
        m = re.search(r"!\[((?:[^\]\\]|\\.|\[[^\]]*\])*)\]\((?:\.\./)*figures/%s\)"
                      % re.escape(file), f.read())
    return m.group(1) if m else None


def borrowed(directory):
    """(figures, faults): the figures the showcase borrows, as `directory`'s
    BORROWED file lists them, and what is wrong with a line of it: too few
    fields, a figure that is not in `directory`, or a page that does not
    show the figure. A figure with a fault is left out."""
    path = os.path.join(directory, BORROWED)
    out, faults = [], []
    if not os.path.exists(path):
        return out, faults
    with open(path) as f:
        for n, line in enumerate(f, 1):
            if not line.strip() or line.startswith("#"):
                continue
            row = line.rstrip("\n").split("\t")
            where = "%s line %d" % (BORROWED, n)
            if len(row) != 4 or not all(field.strip() for field in row):
                faults.append("%s has %d fields; a line reads FIGURE, CATEGORY, PAGE and "
                              "CAPTION, one tab between each" % (where, len(row)))
                continue
            file, category, page, text = row
            if not os.path.isfile(os.path.join(directory, file)):
                faults.append("%s names %s, which is not in the figures' directory"
                              % (where, file))
                continue
            alt = page_alt(os.path.join(os.path.dirname(directory), page), file)
            if alt is None:
                faults.append("%s says %s shows %s, but that page has no image of it"
                              % (where, page, file))
                continue
            out.append(Figure(file, category, text, alt, claim_file(directory, file), page))
    return out, faults


def figures(directory=FIGURES):
    """The figures the showcase shows from `directory`: its own, every
    showcase-NAME.svg by name, then the ones it borrows from other pages,
    in the order its BORROWED file lists them.

    References:
    - ADR-1502 D6, "Behaviour figures": where a figure lives, the comment
      lines it starts with, and that a figure another page already shows
      is used as it is, with no copy."""
    own = [own_figure(directory, f) for f in sorted(os.listdir(directory))
           if f.startswith("showcase-") and f.endswith(".svg")]
    return own + borrowed(directory)[0]


def header_faults(screens=SCREENS_DIR, figure_dir=FIGURES):
    """What is wrong with the header lines of the scenes in `screens` and
    the figures in `figure_dir`, one sentence each: a scene script that
    names no category, more than one, or one no list names; a band of the
    fonts scene that carries a category or hero line; a scene other than
    the shell session that names the front page, and a shell session that
    names anything else; a hero line that is not `# hero: yes`; a category
    with scenes and no hero, or with more than one; a figure that names no
    category or an unknown one, or lacks a caption or alt text; a figure of
    the showcase's own with no claim file; and a wrong line of the list of
    borrowed figures (`borrowed`). compose refuses to write the showcase
    while there is any, and ShowcaseTest fails on any.

    References:
    - ADR-1502 D6, "The header lines" and "Behaviour figures": the checks
      ShowcaseTest makes."""
    out = []
    for script in sorted(os.listdir(screens)):
        name = script[:-len(".sh")]
        if not ((script.startswith("showcase-") and script.endswith(".sh"))
                or script == FONTS_HEADER):
            continue
        head = fields(os.path.join(screens, script))
        if name in FONT_BANDS:
            if head["category"] or head["hero"]:
                out.append("%s is a band of the fonts scene, so it carries no category or "
                           "hero line; %s carries them" % (script, FONTS_HEADER))
            continue
        if not head["category"]:
            out.append("%s names no category: add a line `# category: NAME`, NAME one of %s"
                       % (script, ", ".join(CATEGORIES)))
        elif len(head["category"]) > 1:
            out.append("%s names %d categories, and a scene has one"
                       % (script, len(head["category"])))
        elif head["category"][0] == FRONT_PAGE and script != SHELL:
            out.append("%s names the front page, which only %s may name" % (script, SHELL))
        elif script == SHELL and head["category"][0] != FRONT_PAGE:
            out.append("%s names the category %r; the shell session is the front page's "
                       "hero, so its line reads `# category: %s`"
                       % (script, head["category"][0], FRONT_PAGE))
        elif head["category"][0] not in CATEGORIES + [FRONT_PAGE]:
            out.append("%s names the category %r, which is not one of %s"
                       % (script, head["category"][0], ", ".join(CATEGORIES)))
        if head["hero"] and head["hero"] != ["yes"]:
            out.append("%s has the hero line %s; a hero's line reads `# hero: yes`"
                       % (script, ", ".join("`# hero: %s`" % h for h in head["hero"])))
    heroes = {}
    for scene in scenes(screens):
        if scene.category in CATEGORIES:
            named = heroes.setdefault(scene.category, [])
            if scene.hero:
                named.append(scene.script)
    if SMALL_MACHINES in heroes:
        # the small machines' hero is a baseline, which carries no header
        heroes[SMALL_MACHINES].append(SMALL_HERO)
    for category, named in heroes.items():
        if not named:
            out.append("the category %s has scenes and no hero: give one of them the line "
                       "`# hero: yes`" % category)
        elif len(named) > 1:
            out.append("the category %s has %d heroes, %s, and a category has one"
                       % (category, len(named), ", ".join(named)))
    for fig in figures(figure_dir):
        if fig.category is None:
            out.append("%s names no category: start it with `<!-- category: NAME -->`" % fig.file)
        elif fig.category not in CATEGORIES:
            out.append("%s names the category %r, which is not one of %s"
                       % (fig.file, fig.category, ", ".join(CATEGORIES)))
        if not fig.caption:
            out.append("%s has no caption: add `<!-- caption: ... -->` lines" % fig.file)
        if not fig.alt:
            out.append("%s has no alt text: add `<!-- alt: ... -->` lines" % fig.file)
        if fig.page is None and not fig.claims:
            out.append("%s has no claim file beside it, %s.claims.tsv"
                       % (fig.file, fig.file[:-len(".svg")]))
    return out + borrowed(figure_dir)[1]


# The scenes, the shell session first, and the cases the variant draws, one
# for each screen of every scene, in that order.
SCENES = scenes()
SCREENS = [case for scene in SCENES for case in scene.cases]
# The two small-machine baselines of the category small machines, copied into
# docs/showcase/small/ so the README and the site share one copy: each its
# baseline, the copy's name, its alt text and its caption. They are tier 3
# baselines, not scenes of the variant, so they carry no header lines. The
# category's hero is the 320x240 screen, the smallest display vtium
# supports (SMALL_HERO), so each caption stands on its own: the page shows
# either one without the other.
SMALL_INTRO = ("The same console runs on a machine with 512 MB of memory and no GPU. These "
               "screens come from vtium's smallest build, minspec. They are tier 3 baselines: "
               "saved screens that vtium's tests in a virtual machine compare its output "
               "against.")
SMALL = [
    ("tools/tier3/baselines/2d-640x480-psf16/sgr.png", "small/sgr.png",
     "vtium on a 640×480 display: the labels fg30 to fg97 in their own colors and bg40 to "
     "bg107 on their own backgrounds, each set wrapped over two rows, with fg30 and bg40 "
     "drawn black on black; the words bold, underline, reverse, bold-underline-red, faint "
     "and italic in their styles, the 256-color cube as six bands, a 24-bit ramp from green "
     "to red, and a shell prompt with a block cursor",
     "vtium's minspec build draws this on a 640×480 display, in a tier 3 virtual machine "
     "with 1 vCPU and 512 MB of memory. The font is vtium's 8×16 PSF test font, made from "
     "Unifont's glyphs, and the grid is 80 by 30 cells. The font has no italic face, so "
     "vtium slants the word `italic` itself. It moves the upper rows of each letter to the "
     "right in steps of one pixel, and the lowest rows stay where they are."),
    ("tools/tier3/baselines/2d-320x240-psf8/small-console.png", "small/small-console.png",
     "vtium on a 320×240 display: a ruler of 40 columns, a colored directory listing, the 16 "
     "background colors, six color names, bold, faint, underlined, reversed and struck "
     "words, a box of sprite lines around cpu, mem and load figures, a line of Latin-1, "
     "four underline styles, a progress bar at 50%, and a prompt",
     "vtium's minspec build draws this on a 320×240 display, the smallest vtium supports, "
     "in a tier 3 virtual machine with 1 vCPU and 512 MB of memory. The font is vtium's "
     "8×8 PSF test font, made from Unifont's glyphs folded to half height, and the grid is "
     "40 by 30 cells. The maintainer reviewed and accepted this screen."),
]
SMALL_HERO = "small/small-console.png"


# The pictures. Both are computed here and sent by showcase-pictures.sh:
# a sixel picture of the Mandelbrot set in at most 256 colors, and a kitty
# picture of a lit sphere over a 24-bit gradient, sent as raw pixels
# compressed with zlib (f=32, o=z).

def mandelbrot(width, height, iterations=200):
    """Rows of (r, g, b) pixels of the Mandelbrot set seen whole, each point
    outside it colored by how many iterations it took to escape, through a
    gradient of deep blue, sky blue, white, gold and black, and the set
    itself black: at most iterations + 1 colors. The points of the main
    cardioid and the bulb left of it are known to be in the set and skip
    the iteration."""
    stops = [(0.0, (0, 7, 100)), (0.16, (32, 107, 203)), (0.42, (237, 255, 255)),
             (0.6425, (255, 170, 0)), (0.8575, (0, 2, 0)), (1.0, (0, 7, 100))]

    def gradient(t):
        for (t0, c0), (t1, c1) in zip(stops, stops[1:]):
            if t <= t1:
                f = (t - t0) / (t1 - t0)
                return tuple(int(a + (b - a) * f + 0.5) for a, b in zip(c0, c1))
        return stops[-1][1]

    palette = [gradient(math.sqrt(n / iterations) * 1.6 % 1.0) for n in range(iterations)]
    palette.append((0, 0, 0))
    scale = 2.5 / height
    rows = []
    for y in range(height):
        ci = (y - height / 2 + 0.5) * scale
        row = []
        for x in range(width):
            cr = -0.75 + (x - width / 2 + 0.5) * scale
            q = (cr - 0.25) ** 2 + ci * ci
            if q * (q + cr - 0.25) <= 0.25 * ci * ci or (cr + 1) ** 2 + ci * ci <= 0.0625:
                row.append(palette[iterations])
                continue
            zr = zi = 0.0
            n = 0
            while n < iterations:
                zr2, zi2 = zr * zr, zi * zi
                if zr2 + zi2 > 4.0:
                    break
                zi = 2 * zr * zi + ci
                zr = zr2 - zi2 + cr
                n += 1
            row.append(palette[n])
        rows.append(row)
    return rows


def sixel(rows):
    """`rows` of (r, g, b) pixels as a sixel string, DCS 0;1 q ... ST, its
    size in raster attributes and each color its own register, in sixel's
    percentages. At most 256 colors."""
    pct = [[tuple((c * 100 + 127) // 255 for c in p) for p in row] for row in rows]
    colors = sorted({p for row in pct for p in row})
    if len(colors) > 256:
        raise ValueError("a sixel picture of %d colors; at most 256" % len(colors))
    index = {c: n for n, c in enumerate(colors)}
    height, width = len(pct), len(pct[0])
    out = ["\x1bP0;1q\"1;1;%d;%d" % (width, height)]
    out += ["#%d;2;%d;%d;%d" % ((n,) + c) for n, c in enumerate(colors)]
    for top in range(0, height, 6):
        bits = {}
        for dy in range(min(6, height - top)):
            for x, p in enumerate(pct[top + dy]):
                bits.setdefault(index[p], [0] * width)[x] |= 1 << dy
        band = []
        for n in sorted(bits):
            chars = "".join(chr(63 + b) for b in bits[n]).rstrip("?")
            band.append("#%d%s" % (n, runs(chars)))
        out.append("$".join(band) + "-")
    return ("".join(out) + "\x1b\\").encode()


def runs(chars):
    """`chars` with each run of 4 or more of one character written `!N` and
    the character, sixel's repeat introducer."""
    return re.sub(r"(.)\1{3,}", lambda m: "!%d%s" % (len(m.group(0)), m.group(1)), chars)


def sphere(width, height):
    """Raw RGBA pixels, row by row, of a sphere lit from the upper left over
    a background that fades from violet at the top to teal at the bottom."""
    out = bytearray()
    cx, cy, radius = width / 2, height / 2, min(width, height) * 0.42
    light = (-0.5, -0.6, 0.62)
    norm = math.sqrt(sum(c * c for c in light))
    light = tuple(c / norm for c in light)
    for y in range(height):
        t = y / (height - 1)
        bg = (int(70 * (1 - t) + 10 * t), int(30 * (1 - t) + 110 * t),
              int(120 * (1 - t) + 120 * t))
        for x in range(width):
            dx, dy = (x + 0.5 - cx) / radius, (y + 0.5 - cy) / radius
            d2 = dx * dx + dy * dy
            if d2 > 1:
                out += bytes(bg) + b"\xff"
                continue
            dz = math.sqrt(1 - d2)
            diffuse = max(0.0, dx * light[0] + dy * light[1] + dz * light[2])
            spec = max(0.0, 2 * diffuse * dz - light[2]) ** 24
            base = (240, 140, 40)
            px = [min(255, int(c * (0.15 + 0.85 * diffuse) + 255 * spec)) for c in base]
            out += bytes(px) + b"\xff"
    return bytes(out)


def pictures(directory, sixel_size=(800, 600), kitty_size=(800, 600)):
    """Writes the pictures scene's pictures into `directory`: mandelbrot.six
    and sphere.rgba.z with its size in sphere.size. Returns their names."""
    os.makedirs(directory, exist_ok=True)
    with open(os.path.join(directory, "mandelbrot.six"), "wb") as f:
        f.write(sixel(mandelbrot(*sixel_size)))
    with open(os.path.join(directory, "sphere.rgba.z"), "wb") as f:
        f.write(zlib.compress(sphere(*kitty_size), 9))
    with open(os.path.join(directory, "sphere.size"), "w") as f:
        f.write("%d %d\n" % kitty_size)
    return ["mandelbrot.six", "sphere.rgba.z", "sphere.size"]


def palettes(path=PALETTE_RS):
    """vtium's named palettes from vtium-term's table, as (name, [16 colors],
    foreground, background), each color (r, g, b)."""
    with open(path) as f:
        text = f.read()
    out = []
    for block in re.findall(r"Named \{(.*?)\n    \}", text, re.S):
        name = re.search(r'name: "([^"]+)"', block).group(1)
        num = r"\s*(0x[0-9a-fA-F]+|\d+)\s*"
        rgb = [tuple(int(v, 0) for v in m) for m in
               re.findall(r"Rgb::new\(%s,%s,%s\)" % (num, num, num), block)]
        if len(rgb) != 18:
            raise ValueError("the palette %s has %d colors, not 16 and the default two"
                             % (name, len(rgb)))
        out.append((name, rgb[:16], rgb[16], rgb[17]))
    if not out:
        raise ValueError("%s holds no named palette" % rel(path))
    return out


# The run views: a scene of test cases calls `run_view GRID ID...`
# (screens/showcase.inc) on a line of its own, GRID written COLSxROWS, and
# the IDs the test cases of vtium's test repository, tools/testcases/.
RUN_VIEW = re.compile(r"^run_view (\d+)x(\d+)((?: \S+)+)$", re.M)
TESTCASES = os.path.join(ROOT, "tools", "testcases", "cases")


def run_views(screens=SCREENS_DIR):
    """{scene: (cols, rows, [id])} for each scene in `screens` that draws a
    run view, from its `run_view` line. The scene names the test cases and
    the grid; nothing here lists them.

    References:
    - ADR-1503 D11: a run view holds as many test cases side by side as the
      terminal's columns hold."""
    out = {}
    for script in sorted(os.listdir(screens)):
        if not (script.startswith("showcase-") and script.endswith(".sh")):
            continue
        with open(os.path.join(screens, script)) as f:
            m = RUN_VIEW.search(f.read())
        if m:
            out[script[:-len(".sh")]] = (int(m.group(1)), int(m.group(2)), m.group(3).split())
    return out


def testcase(id, cases=TESTCASES):
    """{field: value} of the test case `id`: the lines of its file above
    `fixture:`, each `NAME: VALUE`. tools/testcases/README.md describes the
    fields; the requirements are the field `covers`."""
    out = {}
    with open(os.path.join(cases, id + ".testcase")) as f:
        for line in f:
            if line.strip() == "fixture:":
                break
            name, sep, value = line.partition(": ")
            if sep and not line.startswith("#"):
                out[name] = value.strip()
    return out


def run_view_links(screens=SCREENS_DIR):
    """{scene: link} for each scene that draws a run view: the requirements
    its test cases' `covers` fields name, each once, in the form of a
    screen's `# covers:` line (t3_requirements). The scene carries no link
    of its own, since its test cases carry theirs. `none`, an orphan test
    case's word, adds nothing."""
    out = {}
    for scene, (_, _, ids) in run_views(screens).items():
        named = []
        for id in ids:
            for part in testcase(id).get("covers", "").split(","):
                part = part.strip()
                if part and part != "none" and part not in named:
                    named.append(part)
        out[scene] = ", ".join(named)
    return out


def specimens_run_view(cols, rows, ids):
    """The bytes of the run view of the test cases `ids` on a grid `cols`
    by `rows`, as the specimens tool lays it out and checks it
    (tools/specimens, `specimens run-view`). It raises when the tool
    refuses them, saying why."""
    r = subprocess.run(["cargo", "run", "--release", "--quiet", "-p", "vtium-specimens",
                        "--bin", "specimens", "--", "run-view", str(cols), str(rows)] + ids,
                       cwd=ROOT, capture_output=True)
    if r.returncode != 0:
        raise RuntimeError("specimens run-view %dx%d %s: %s"
                           % (cols, rows, " ".join(ids), r.stderr.decode(errors="replace").strip()))
    return r.stdout


def disc_screens(screens, run_view=specimens_run_view):
    """What the scenes read beside the screen scripts on the disc, in
    `screens`/showcase: the pictures, the gallery's pictures in pictures/
    and the gallery tool in bin/, palettes.txt, one named palette a line,
    its name then its 16 colors as r;g;b, and in run-views/ the bytes of
    each scene's run view, under the scene's name, from `run_view(cols,
    rows, ids)`."""
    out = os.path.join(screens, "showcase")
    pictures(out)
    gallery.disc(out)
    with open(os.path.join(out, "palettes.txt"), "w") as f:
        for name, colors, _, _ in palettes():
            f.write("%s %s\n" % (name, " ".join("%d;%d;%d" % c for c in colors)))
    views = os.path.join(out, "run-views")
    os.makedirs(views, exist_ok=True)
    for scene, (cols, rows, ids) in run_views(screens).items():
        with open(os.path.join(views, scene), "wb") as f:
            f.write(run_view(cols, rows, ids))


def faults(events, name):
    """What showcase screen `name` reported wrong on the event port, after
    the screen before it ended and before it ended itself: a font switch
    vtium did not take (T3-FONT-REFUSED FRIT NAMED, showcase.inc), pictures
    missing from the disc (T3-NO-PICTURES), a gallery the gallery tool did
    not draw (T3-NO-GALLERY, showcase-shell.sh), and a pointer the scene
    could not aim (T3-NO-POINT, showcase.inc), and a run view drawn on a
    terminal of another grid than the one it was laid out for
    (T3-RUN-VIEW-GRID LAID DRAWN) or missing from the disc (T3-NO-RUN-VIEW,
    showcase.inc). The scenario fails the case on any of them."""
    seen = []
    for e in events:
        if e == "T3-DONE %s" % name:
            return seen
        if e.startswith("T3-DONE "):
            seen = []
        elif e.startswith("T3-FONT-REFUSED "):
            frit, named = (e.split()[1:] + ["none"])[:2]
            seen.append("vtium did not switch to the font %s: OSC 50 named %s" % (frit, named))
        elif e == "T3-NO-PICTURES":
            seen.append("the showcase's pictures are not on the disc")
        elif e == "T3-NO-GALLERY":
            seen.append("the gallery tool drew no gallery")
        elif e == "T3-NO-POINT":
            seen.append("the scene asked for the pointer, and the terminal did not report "
                        "its cell size, so the pointer was not moved")
        elif e.startswith("T3-RUN-VIEW-GRID "):
            laid, drawn = (e.split()[1:] + ["?", "?"])[:2]
            seen.append("the run view is laid out for a grid of %s, and the terminal is %s"
                        % (laid, drawn))
        elif e == "T3-NO-RUN-VIEW":
            seen.append("the scene's run view is not on the disc")
    return []


# The page: the scenes' captures, the fonts scene's bands stacked, the
# small-machine baselines, and docs/showcase/README.md.

def bands(events):
    """{frit: (rows, cell height)} from the event port's lines `T3-BAND FRIT
    rows=N cell=WxH`, which each band of the fonts scene reports."""
    out = {}
    for line in events:
        m = re.match(r"T3-BAND (\S+) rows=(\d+) cell=(\d+)x(\d+)$", line.strip())
        if m:
            out[m.group(1)] = (int(m.group(2)), int(m.group(4)))
    return out


def top(img, height):
    """The top `height` pixel rows of `img`."""
    if not 0 < height <= img.height:
        raise ValueError("a band of %d rows in a capture of %d" % (height, img.height))
    return t3img.Image(img.width, height, img.data[:img.width * 3 * height])


def stack(images):
    """`images` one above the other, each at its own size, unscaled; all are
    as wide as the display."""
    if len({img.width for img in images}) != 1:
        raise ValueError("bands of different widths: %s" % [img.width for img in images])
    return t3img.Image(images[0].width, sum(img.height for img in images),
                       b"".join(img.data for img in images))


# The grid, docs/showcase/grid.png: nine panes in three rows of three, each a
# part of one showcase screen cut out at its own size, so every pixel is
# vtium's own. One line of GRID_LINE parts two panes.
GRID = "grid.png"
GRID_PANE = (640, 360)
GRID_LINE = (0x3a, 0x3a, 0x3a)
# Each pane as (image in docs/showcase, x, y): the pane's top left corner
# in that screen, row by row. Text rows are 40 pixels tall (38 in the hero),
# so each pane's top and bottom edges fall where no text is drawn.
GRID_PANES = [
    # The title "DECDWL, DECDHL and DECSWL: ESC # 3 to 6" and the lines
    # under it, in letters and digits of double width and double height
    # beside the same text at single size.
    ("double-size.png", 0, 0),
    # The heading "Emoji: skin tones, ZWJ, flags, keycaps" and its rows of
    # emoji, keycaps and emoji in cells between bars.
    ("emoji.png", 304, 400),
    # The Mandelbrot set that the scene draws with sixel. Neither picture of
    # the scene fits a pane, so the pane holds the set's main body, the bulb
    # left of it and the spike.
    ("pictures.png", 150, 280),
    # The cells each Tamil, Hindi and Kannada syllable takes, and the
    # syllables that span several clusters.
    ("syllables.png", 16, 104),
    # The hero's prompt, `ls crates` and the gallery of six pictures with
    # their names, under the last lines of the git graph.
    ("hero.png", 0, 483),
    # The first three cubes of the 256 colors, with their heading and the
    # gray ramp under them.
    ("color.png", 16, 100),
    # Lines 1 to 9 of the code drawn with programming ligatures.
    ("ligatures.png", 32, 117),
    # The heading "Box drawing", its four boxes in light, heavy, double and
    # round lines, the lines and dashes under them, and the first row of
    # blocks under their heading.
    ("boxes.png", 304, 0),
    # Chinese, Japanese, Korean, Thai, Vietnamese, Hindi and Bengali.
    ("scripts.png", 16, 81),
]
# The grid's alt text, which names what GRID_PANES frames, and its caption
# on the showcase page. The README at the repository's root shows the grid
# with the same alt text.
GRID_ALT = ("Nine parts of vtium's showcase screens, in three rows of three. The first "
            "row shows lines of letters and digits in double width and double height, rows "
            "of color emoji with skin tones, flags and keycaps, and the Mandelbrot set drawn "
            "in sixel. The second row shows Tamil, Hindi and Kannada syllables, a shell prompt "
            "above a gallery of pictures, and three cubes of the 256 colors. The third row "
            "shows Rust code with programming ligatures and four boxes drawn in light, heavy, "
            "double and round lines. Last comes one sentence in Chinese, Japanese, Korean, "
            "Thai, Vietnamese, Hindi and Bengali.")
GRID_CAPTION = ("Nine parts of the screens on this page, each cropped at full size with no "
                "scaling.")


def crop(img, x, y, width, height):
    """The `width` by `height` pixels of `img` whose top left corner is at
    (`x`, `y`), unscaled."""
    if x < 0 or y < 0 or x + width > img.width or y + height > img.height:
        raise ValueError("a crop of %dx%d at %d,%d from an image of %dx%d"
                         % (width, height, x, y, img.width, img.height))
    stride, start = img.width * 3, x * 3
    return t3img.Image(width, height, b"".join(
        img.data[row * stride + start:row * stride + start + width * 3]
        for row in range(y, y + height)))


def grid(directory=OUT, panes=GRID_PANES, size=GRID_PANE):
    """The grid of `panes` from the screens in `directory`: three panes to
    a row, each `size` in pixels and cut out of its screen unscaled, with a
    line of GRID_LINE between two panes and none around the edge."""
    width, height = size
    columns = 3
    rows = -(-len(panes) // columns)
    total_w = columns * width + columns - 1
    total_h = rows * height + rows - 1
    out = bytearray(bytes(GRID_LINE) * (total_w * total_h))
    for i, (name, x, y) in enumerate(panes):
        pane = crop(t3img.read(os.path.join(directory, name)), x, y, width, height)
        left = (i % columns) * (width + 1)
        top = (i // columns) * (height + 1)
        for row in range(height):
            at = ((top + row) * total_w + left) * 3
            out[at:at + width * 3] = pane.row(row)
    return t3img.Image(total_w, total_h, bytes(out))


def write_grid(directory=OUT, panes=GRID_PANES, size=GRID_PANE):
    """Writes the grid of the screens in `directory` to GRID there, unless
    the file there already holds the same pixels. Returns the path when it
    wrote and None when it did not."""
    path = os.path.join(directory, GRID)
    return path if write_if_changed(path, grid(directory, panes, size)) else None


def write_if_changed(path, img):
    """Writes `img` to `path` as PNG unless the file there already holds the
    same pixels; True when it wrote."""
    if os.path.exists(path):
        old = t3img.read(path)
        if (old.width, old.height, old.data) == (img.width, img.height, img.data):
            return False
    os.makedirs(os.path.dirname(path), exist_ok=True)
    t3img.write_png(path, img)
    return True


def copy_if_changed(src, dst):
    """Copies the file `src` to `dst` unless `dst` holds the same bytes;
    True when it copied."""
    if os.path.exists(dst) and sha256_file(dst) == sha256_file(src):
        return False
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    shutil.copyfile(src, dst)
    return True


def caption(script, screens=SCREENS_DIR):
    """(caption, alt text) from the header comment of `script` in
    `screens`, the header lines that sort it left out
    (t3_evaluate.header)."""
    head = fields(os.path.join(screens, script))
    return " ".join(head[""]), " ".join(head["alt"])


def image_of(name, cases, run, events):
    """The image `name` of a scene, made of the captures of `cases` in the run
    directory `run`: a scene's capture as it is, or, for the fonts scene,
    each band's capture cropped to the rows its band reported and the bands
    stacked."""
    captures = [t3img.read(os.path.join(run, case + ".png")) for case in cases]
    if len(cases) == 1:
        return captures[0]
    reported = bands(events)
    cropped = []
    for case, img in zip(cases, captures):
        frit = "showcase-" + case[len("showcase-fonts-"):]
        if frit not in reported:
            raise RuntimeError("%s: the band in %s reported no height on the event port"
                               % (name, frit))
        rows, height = reported[frit]
        cropped.append(top(img, rows * height))
    return stack(cropped)


def font_rows():
    """The page's font table rows: name, version, license, use, source and
    the file's SHA-256, the pinned fonts and the built-in one."""
    rows = [(f.name, f.version, f.license, f.used, "[%s](%s)" % (f.source, f.url),
             "`%s`" % f.file_sha256) for f in FONTS]
    rows.insert(2, (BUILTIN["name"], BUILTIN["version"], BUILTIN["license"], BUILTIN["used"],
                    BUILTIN["source"], "built into vtium"))
    return rows


def photo_rows():
    """The page's photograph table rows: the gallery's file, what it shows,
    its author, its license, the original with its SHA-256, how the file was
    made from it, and the file's SHA-256."""
    return [("`%s`" % p.file, p.title, p.author, p.license,
             "[the original](%s) ([its page](%s)), SHA-256 `%s`" % (p.url, p.page, p.sha256),
             p.made, "`%s`" % p.file_sha256) for p in gallery.PHOTOS]


# The first line of each page compose writes. compose knows a page an
# earlier run wrote by its start, GENERATED_START.
GENERATED_START = "<!-- tools/tier3/showcase.sh writes this page"
GENERATED = (GENERATED_START + " from tier 3's showcase run. "
             "Change the scenes in tools/tier3/guest/screens/ or the figures in docs/figures/ "
             "and run it again; an edit here is lost. -->")


def slug(category):
    """The name of `category`'s page in docs/showcase, without .md: the
    category in lower case, each space a hyphen."""
    return category.lower().replace(" ", "-")


def title(category):
    """`category` as a heading: its first letter a capital."""
    return category[:1].upper() + category[1:]


def entry(alt, image, text):
    """The lines that show one image on a page: the image with its alt
    text, then its caption."""
    return ["![%s](%s)" % (alt, image), "", text, ""]


def shown(screens, figure_dir):
    """{category: ([(alt, image, caption)], [Figure])}: what each category
    of CATEGORIES shows, its hero first and its other scenes in the order of
    their names, then its figures in the order `figures` gives them. The
    small machines show their baselines, the hero first. A category that
    shows nothing is left out."""
    out = {}
    for scene in scenes(screens):
        if scene.category in CATEGORIES:
            text, alt = caption(scene.script, screens)
            out.setdefault(scene.category, ([], []))[0].append((alt, scene.image, text))
    small = out.setdefault(SMALL_MACHINES, ([], []))[0]
    for _, name, alt, text in sorted(SMALL, key=lambda s: s[1] != SMALL_HERO):
        small.append((alt, name, text))
    for fig in figures(figure_dir):
        if fig.category in CATEGORIES:
            out.setdefault(fig.category, ([], []))[1].append(fig)
    return {c: out[c] for c in CATEGORIES if c in out and (out[c][0] or out[c][1])}


def figure_entry(fig):
    """The lines that show figure `fig` on a page in docs/showcase."""
    return entry(fig.alt, "../figures/%s" % fig.file, fig.caption)


def kinds(images, figs):
    """The kinds of picture a category's page holds, for the link to it and
    its opening line: ["screen"], ["figure"] or both."""
    return [kind for kind, has in (("screen", images), ("figure", figs)) if has]


def made(report, date):
    """The section "How these screens are made": the build's commit, the
    date, the machine, each font, each photograph and each copied baseline."""
    v = report["variants"][VARIANT]
    commit = report["tools"]["vtium"]
    console = v.get("console") or {}
    lines = ["## How these screens are made", "",
             "`tools/tier3/showcase.sh` built vtium at commit `%s`, whose console logged "
             "itself as vtium %s. It ran tier 3's variant `%s` on %s and wrote these pages. "
             "The variant's machine has %d virtual CPUs, %d MB of memory, a virtio-vga "
             "display at 1920×1080 and Linux %s. It runs vtium built with the `images` and "
             "`bidi` features, drawing on its CPU renderer. The console starts in a "
             "character cell of %s pixels. The shell scene, the hero, switches to a font "
             "set of its own, `showcase-shell`, with a cell of %s pixels, so the hero holds "
             "28 rows. [tools/tier3/README.md](https://github.com/vtium/vtium/blob/main/"
             "tools/tier3/README.md#the-showcase) describes the variant."
             % (commit, console.get("revision", "of no revision"), VARIANT, date,
                v["cpus"], v["memory_mb"], v["kernel"],
                "×".join(str(n) for n in v["cell"] or ()) or "unknown",
                "×".join(str(n) for n in gallery.CELL)), "",
             "`t3_showcase.py grid` cuts the grid at the top of this page out of nine of "
             "these screens. It lays the nine panes out in three rows, with a gray line of "
             "one pixel between them.", "",
             "Each figure under \"How it behaves\" is an SVG drawn by hand and kept in "
             "`docs/figures/`. Where a claim file lies beside a figure, it names the code "
             "that each step rests on, and `docs/scripts/claims` checks that the code is "
             "still there.",
             "",
             "Every font may be redistributed. vtium carries no font file but GNU Unifont. "
             "`t3_showcase.py` pins each other font by its address and SHA-256 and fetches "
             "it into a cache, and the run carries it into the guest.", "",
             "| Font | Version | License | Used for | Source | SHA-256 of the file |",
             "|---|---|---|---|---|---|"]
    lines += ["| %s |" % " | ".join(row) for row in font_rows()]
    computed = [name for name, _, _ in gallery.COMPUTED]
    lines += ["", "In the hero, vtium's gallery tool, `tools/gallery/gallery`, shows six "
              "pictures. `t3_showcase_gallery.py` computes "
              "%s from a few lines of arithmetic. The other two are photographs in the "
              "public domain, shrunk once to %dx%d pixels and committed in "
              "`tools/tier3/showcase-photos/`:"
              % (", ".join("`%s`" % n for n in computed[:-1]) + " and `%s`" % computed[-1],
                 *gallery.GALLERY_SIZE), "",
              "| File | What it shows | Author | License | Source | Made by | "
              "SHA-256 of the file |", "|---|---|---|---|---|---|---|"]
    lines += ["| %s |" % " | ".join(row) for row in photo_rows()]
    lines += ["", "The small-machine screens are copies of these baselines:", "",
              "| Image | Copied from | SHA-256 |", "|---|---|---|"]
    for src, name, _, _ in SMALL:
        lines.append("| `%s` | [`%s`](https://github.com/vtium/vtium/blob/main/%s) | `%s` |"
                     % (name, src, src, sha256_file(os.path.join(ROOT, src))))
    return lines


def page(report, date, screens=SCREENS_DIR, figure_dir=FIGURES):
    """docs/showcase/README.md: the front page's hero with its caption, then
    a section for each category that shows something, in the order of
    CATEGORIES, with the category's hero and caption, or its first figure
    when it has no scenes, and a link to the category's own page; and last,
    how the screens are made.

    References:
    - ADR-1502 D6, "The page": what the showcase page shows."""
    lines = [GENERATED, "", "# Showcase", "",
             "These screens are vtium's own drawing on a Linux VT at 1920×1080. Tier 3, "
             "vtium's test harness in a virtual machine, ran vtium on a VT of its guest and "
             "captured each screen from the guest's display. Nothing in them is mocked up "
             "or edited. Each scene is a shell script that writes fixed bytes, so every "
             "run draws the same screen. Some categories also show how vtium behaves over "
             "time, in figures drawn by hand. The screens are made again once per wave of "
             "work and before each release. They judge nothing, and "
             "[How vtium is judged](../concepts/how-vtium-is-judged.md) explains how "
             "vtium's output is judged.", ""]
    front = [s for s in scenes(screens) if s.category == FRONT_PAGE]
    for scene in front:
        text, alt = caption(scene.script, screens)
        lines += entry(alt, scene.image, text)
    lines += entry(GRID_ALT, GRID, GRID_CAPTION)
    for category, (images, figs) in shown(screens, figure_dir).items():
        lines += ["## %s" % title(category), ""]
        if category == SMALL_MACHINES:
            lines += [SMALL_INTRO, ""]
        lines += list(entry(*images[0])) if images else figure_entry(figs[0])
        lines += ["[Every %s of %s](%s.md)" % (" and ".join(kinds(images, figs)), category,
                                              slug(category)),
                  ""]
    lines += made(report, date)
    return "\n".join(lines) + "\n"


def category_page(category, images, figs):
    """docs/showcase/SLUG.md: every scene of `category`, the hero first, each
    with its alt text and caption, then its figures under the heading "How
    it behaves". It opens with a line that links the showcase page and
    names what the page holds: screens, figures or both."""
    lines = [GENERATED, "", "# %s" % title(category), ""]
    part = "part of [vtium's showcase](README.md), which says how they are made."
    if category == SMALL_MACHINES:
        lines += [SMALL_INTRO + " They are " + part, ""]
    else:
        lines += ["These %s are %s" % (" and ".join(k + "s" for k in kinds(images, figs)),
                                        part), ""]
    for image in images:
        lines += entry(*image)
    if figs:
        lines += ["## How it behaves", ""]
        for fig in figs:
            lines += figure_entry(fig)
    return "\n".join(lines) + "\n"


def compose(run=None, report=REPORT, out=OUT, screens=SCREENS_DIR, figure_dir=FIGURES,
            panes=GRID_PANES, size=GRID_PANE):
    """Writes the showcase into `out` from the last run of the variant: each
    scene's image, the small-machine baselines in small/, the grid of `panes`
    cut from those images (write_grid), README.md and a page for each
    category that shows something. Refuses while a scene's or a
    figure's header lines are wrong (header_faults), and refuses a run in
    which a case of the variant is not a capture. Returns (wrote, removed):
    the files it wrote, where an image whose pixels did not change is left
    as it is, and the pages it removed. It removes each page in `out` that
    an earlier run wrote, as its GENERATED line shows, and that this run
    does not write, such as the page of a category that no longer shows
    anything, so that no stale page stays published."""
    faults = header_faults(screens, figure_dir)
    if faults:
        raise RuntimeError("the showcase's header lines are wrong: %s" % "; ".join(faults))
    run = run or os.path.join(RUNDIR, VARIANT)
    with open(report) as f:
        rep = json.load(f)
    cases = {c["name"].split("/", 1)[1]: c for c in rep["cases"]
             if c["name"].startswith(VARIANT + "/")}
    wrong = ["%s is %s%s" % (case, c["status"], ": " + c["error"] if c.get("error") else "")
             for case, c in sorted(cases.items()) if c["status"] != "capture"]
    found = scenes(screens)
    missing = sorted({case for s in found for case in s.cases} - set(cases))
    if wrong or missing or VARIANT not in rep.get("variants", {}):
        raise RuntimeError("the last tier 3 run did not capture the showcase: %s"
                           % "; ".join(wrong + ["%s did not run" % m for m in missing]))
    with open(os.path.join(run, "events.log"), errors="replace") as f:
        events = f.read().splitlines()
    wrote = []
    for scene in found:
        path = os.path.join(out, scene.image)
        if write_if_changed(path, image_of(scene.image, scene.cases, run, events)):
            wrote.append(path)
    for src, name, _, _ in SMALL:
        path = os.path.join(out, name)
        if copy_if_changed(os.path.join(ROOT, src), path):
            wrote.append(path)
    path = write_grid(out, panes, size)
    if path:
        wrote.append(path)
    date = datetime.datetime.fromtimestamp(os.path.getmtime(report),
                                           datetime.timezone.utc).date().isoformat()
    pages = {"README.md": page(rep, date, screens, figure_dir)}
    for category, (images, figs) in shown(screens, figure_dir).items():
        pages[slug(category) + ".md"] = category_page(category, images, figs)
    for name, text in pages.items():
        path = os.path.join(out, name)
        with open(path, "w") as f:
            f.write(text)
        wrote.append(path)
    removed = []
    for name in sorted(os.listdir(out)):
        path = os.path.join(out, name)
        if name.endswith(".md") and name not in pages and os.path.isfile(path):
            with open(path, errors="replace") as f:
                if f.readline().startswith(GENERATED_START):
                    os.unlink(path)
                    removed.append(path)
    return wrote, removed


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("fetch-fonts", help="fetch the pinned fonts into the cache")
    comp = sub.add_parser("compose", help="write the showcase from the last tier 3 run")
    comp.add_argument("--out", default=OUT, help="the directory to write (docs/showcase)")
    grd = sub.add_parser("grid", help="write %s from the screens already in the directory" % GRID)
    grd.add_argument("--out", default=OUT, help="the directory to read and write (docs/showcase)")
    args = parser.parse_args(argv)
    if args.command == "fetch-fonts":
        print("the showcase's fonts are in %s" % fetch())
    elif args.command == "grid":
        path = write_grid(args.out)
        print("wrote %s" % rel(path) if path else
              "%s is current" % rel(os.path.join(args.out, GRID)))
    else:
        wrote, removed = compose(out=args.out)
        for path in wrote:
            print("wrote %s" % rel(path))
        for path in removed:
            print("removed %s, a page of no category that shows anything now" % rel(path))
    return 0


if __name__ == "__main__":
    sys.exit(main())
