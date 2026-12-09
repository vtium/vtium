//! The social card: the Open Graph and Twitter meta tags in each built
//! page's `<head>`, checked in the site that `make docs` builds.
//!
//! When someone shares a link to the site, a chat program or a social
//! network reads these tags and shows the page's title, its description and
//! a preview image. The image is the home page's hero, the capture of vtium
//! drawing a shell session that `make showcase` makes. The theme override in
//! `tools/site/theme/main.html` writes the tags from `zensical.toml`'s
//! `[project.extra.social_image]`.
//!
//! [`site_faults`] checks a built site: the home page names an image by its
//! full address under `site_url`, the image is in the built site, its width
//! and height are the PNG's own, and its alt text is the hero's alt text in
//! `docs/index.md`. Every other page names the same image, a title, and its
//! own address, and a site with no other page to check is a fault. The
//! check needs a built site, so the test that runs it on `target/site` is
//! ignored by default. `make site-social` runs it by its exact name and
//! fails unless it ran, and `make docs` runs `make site-social` after the
//! build.
//!
//! References:
//! - ADR-1502 D6: the shell session is the front page's hero, the image the
//!   home page shows and the social card reuses.

use std::path::{Path, PathBuf};

use crate::Site;

/// The `content` of each `<meta>` tag in `html`, keyed by its `property` or
/// its `name`, in the order the page gives them.
fn meta_tags(html: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find("<meta ") {
        let tail = &rest[start..];
        let Some(end) = tail.find('>') else { break };
        let tag = &tail[..end];
        let key = attr(tag, "property").or_else(|| attr(tag, "name"));
        if let (Some(key), Some(content)) = (key, attr(tag, "content")) {
            out.push((key, content));
        }
        rest = &tail[end..];
    }
    out
}

/// The value of the attribute `name` in one tag, with its HTML escapes
/// undone. The theme quotes every value with `"`.
fn attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!(" {name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let len = tag[start..].find('"')?;
    Some(unescape(&tag[start..start + len]))
}

/// Undoes the escapes the theme's `e` filter writes.
fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&#x2f;", "/")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// The `href` of the page's `<link rel="canonical">`, the page's own address.
fn canonical(html: &str) -> Option<String> {
    let start = html.find("<link rel=\"canonical\"")?;
    let tag = &html[start..start + html[start..].find('>')?];
    attr(tag, "href")
}

/// The width and height a PNG's header gives, or `None` for a file that is
/// not a PNG.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < 24 || &bytes[..8] != SIGNATURE || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let word =
        |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    Some((word(16), word(20)))
}

/// The alt text of the image `![ALT](target)` in a markdown page.
fn image_alt(markdown: &str, target: &str) -> Option<String> {
    let close = format!("]({target})");
    let end = markdown.find(&close)?;
    let start = markdown[..end].rfind("![")? + 2;
    Some(markdown[start..end].to_owned())
}

/// The content of the first tag named `key`.
fn get<'a>(tags: &'a [(String, String)], key: &str) -> Option<&'a str> {
    tags.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// Each fault of the home page's card, one sentence each. `home_md` is the
/// text of `docs/index.md`, whose hero the card must show.
fn home_faults(site_dir: &Path, site_url: &str, home_html: &str, home_md: &str) -> Vec<String> {
    let tags = meta_tags(home_html);
    let mut out = Vec::new();
    let Some(image) = get(&tags, "og:image") else {
        return vec!["the home page has no og:image".to_owned()];
    };
    let Some(path) = image.strip_prefix(site_url) else {
        return vec![format!(
            "the home page's og:image, {image}, is not a full address under {site_url}"
        )];
    };
    if get(&tags, "twitter:image") != Some(image) {
        out.push(format!(
            "the home page's twitter:image is not its og:image, {image}"
        ));
    }
    if get(&tags, "twitter:card") != Some("summary_large_image") {
        out.push("the home page's twitter:card is not summary_large_image".to_owned());
    }
    match std::fs::read(site_dir.join(path)) {
        Err(e) => out.push(format!(
            "the home page's og:image, {image}, is not in the built site: {e}"
        )),
        Ok(bytes) => match png_size(&bytes) {
            None => out.push(format!("the home page's og:image, {image}, is not a PNG")),
            Some((w, h)) => {
                for (key, want) in [("og:image:width", w), ("og:image:height", h)] {
                    let have = get(&tags, key).unwrap_or("missing");
                    if have != want.to_string() {
                        out.push(format!(
                            "the home page's {key} is {have}, and the image's is {want}"
                        ));
                    }
                }
            }
        },
    }
    // docs/index.md links the hero relative to itself, as the site does.
    match image_alt(home_md, path) {
        None => out.push(format!(
            "docs/index.md shows no image {path}, so the card is not the home page's hero"
        )),
        Some(alt) => {
            for key in ["og:image:alt", "twitter:image:alt"] {
                if get(&tags, key) != Some(alt.as_str()) {
                    out.push(format!(
                        "the home page's {key} is not the hero's alt text in docs/index.md"
                    ));
                }
            }
        }
    }
    out
}

/// Each fault of one page's card: `image` is the home page's og:image,
/// which every page shares.
fn page_faults(name: &str, html: &str, image: &str) -> Vec<String> {
    let tags = meta_tags(html);
    let mut out = Vec::new();
    for key in ["og:image", "twitter:image"] {
        if get(&tags, key) != Some(image) {
            out.push(format!(
                "{name}: {key} is not the home page's image, {image}"
            ));
        }
    }
    for key in [
        "og:title",
        "twitter:title",
        "og:description",
        "twitter:description",
    ] {
        if get(&tags, key).is_none_or(str::is_empty) {
            out.push(format!("{name}: no {key}"));
        }
    }
    if let Some(url) = canonical(html)
        && get(&tags, "og:url") != Some(url.as_str())
    {
        out.push(format!(
            "{name}: og:url is not the page's own address, {url}"
        ));
    }
    out
}

/// The pages Zensical built under `dir`, as paths relative to it: each
/// HTML file whose generator is Zensical. The crates' interfaces under
/// `api/` are rustdoc's pages, which `make site-api` copies in after the
/// build, and the walk leaves them out.
fn built_pages(dir: &Path, prefix: &str, out: &mut Vec<(String, String)>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        let path = entry.path();
        if path.is_dir() {
            built_pages(&path, &format!("{name}/"), out)?;
        } else if name.ends_with(".html") {
            let html =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if get(&meta_tags(&html), "generator").is_some_and(|g| g.starts_with("zensical")) {
                out.push((name, html));
            }
        }
    }
    Ok(())
}

/// Each fault of the social card across the built site in `site_dir`.
fn site_faults(site_dir: &Path, site_url: &str, home_md: &str) -> Result<Vec<String>, String> {
    let home_path = site_dir.join("index.html");
    let home = std::fs::read_to_string(&home_path)
        .map_err(|e| format!("{}: {e} (run make docs first)", home_path.display()))?;
    let mut out = home_faults(site_dir, site_url, &home, home_md);
    let Some(image) = get(&meta_tags(&home), "og:image").map(str::to_owned) else {
        return Ok(out);
    };
    let mut pages = Vec::new();
    built_pages(site_dir, "", &mut pages)?;
    // The walk finds pages by Zensical's generator tag, so a site whose tag
    // reads otherwise leaves it nothing to check.
    if pages.iter().all(|(page, _)| page == "index.html") {
        out.push(
            "no page besides the home page carries Zensical's generator tag, so no inner \
             page's card was checked"
                .to_owned(),
        );
    }
    pages.sort();
    for (page, html) in pages {
        out.extend(page_faults(&page, &html, &image));
    }
    Ok(out)
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The site `make docs` built in `target/site`. `make docs` runs this test
/// after the build.
#[test]
#[ignore = "needs the site that make docs builds, and make docs runs it"]
fn the_built_site_carries_the_social_card_on_every_page() {
    let text = std::fs::read_to_string(root().join("zensical.toml")).unwrap();
    let site_url = Site::parse(&text).unwrap().site_url.unwrap();
    let site_dir = root().join("target/site");
    let home_md = std::fs::read_to_string(root().join("docs/index.md")).unwrap();
    let found = site_faults(&site_dir, &site_url, &home_md).unwrap();
    assert!(found.is_empty(), "the social card:\n{}", found.join("\n"));
}

const URL: &str = "https://example.org/site/";
const GENERATOR: &str = r#"<meta name="generator" content="zensical-0.0.74">"#;

/// A built site of its own: a hero of 3×2 pixels, a home page whose head
/// is `home_head`, and one inner page, `keys/`, whose head is `inner_head`.
fn fixture(name: &str, home_head: &str, inner_head: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vtium-site-social-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("showcase")).unwrap();
    std::fs::create_dir_all(dir.join("keys")).unwrap();
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend(3u32.to_be_bytes());
    png.extend(2u32.to_be_bytes());
    std::fs::write(dir.join("showcase/hero.png"), png).unwrap();
    std::fs::write(
        dir.join("index.html"),
        format!("<html><head>{GENERATOR}{home_head}</head></html>"),
    )
    .unwrap();
    std::fs::write(
        dir.join("keys/index.html"),
        format!("<html><head>{GENERATOR}{inner_head}</head></html>"),
    )
    .unwrap();
    dir
}

/// The head the theme writes for a page at `url` titled `title`.
fn card(url: &str, title: &str, width: u32, alt: &str) -> String {
    let image = format!("{URL}showcase/hero.png");
    format!(
        r#"<link rel="canonical" href="{url}">
<meta property="og:title" content="{title}"><meta property="og:description" content="A terminal">
<meta property="og:url" content="{url}"><meta property="og:image" content="{image}">
<meta property="og:image:width" content="{width}"><meta property="og:image:height" content="2">
<meta property="og:image:alt" content="{alt}">
<meta name="twitter:card" content="summary_large_image"><meta name="twitter:title" content="{title}">
<meta name="twitter:description" content="A terminal"><meta name="twitter:image" content="{image}">
<meta name="twitter:image:alt" content="{alt}">"#
    )
}

/// The home page's markdown, whose hero's alt text the theme escapes.
const HOME_MD: &str = "# VTium\n\n![A shell & its prompt](showcase/hero.png)\n";
const ALT: &str = "A shell &amp; its prompt";

#[test]
fn a_site_whose_pages_carry_the_hero_has_no_faults() {
    let alt = ALT;
    let dir = fixture(
        "good",
        &card(URL, "VTium", 3, alt),
        &card(&format!("{URL}keys/"), "Keys", 3, alt),
    );
    let found = site_faults(&dir, URL, HOME_MD).unwrap();
    assert!(found.is_empty(), "{found:?}");
}

/// Each planted fault is found: a home page with no card, a width that is
/// not the image's, alt text that is not the hero's, an inner page whose
/// og:url is the home page's address, and an image missing from the site.
#[test]
fn each_planted_fault_is_found() {
    let alt = ALT;
    let inner = card(&format!("{URL}keys/"), "Keys", 3, alt);
    let dir = fixture("none", "<title>VTium</title>", &inner);
    assert_eq!(
        site_faults(&dir, URL, HOME_MD).unwrap(),
        ["the home page has no og:image"]
    );

    let dir = fixture("width", &card(URL, "VTium", 1200, alt), &inner);
    let found = site_faults(&dir, URL, HOME_MD).unwrap();
    assert!(
        found.len() == 1 && found[0].contains("og:image:width"),
        "{found:?}"
    );

    let dir = fixture("alt", &card(URL, "VTium", 3, "Some other picture"), &inner);
    let found = site_faults(&dir, URL, HOME_MD).unwrap();
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|f| f.contains("alt text")), "{found:?}");

    let home_url = inner.replace(
        &format!(r#"og:url" content="{URL}keys/"#),
        &format!(r#"og:url" content="{URL}"#),
    );
    let dir = fixture("url", &card(URL, "VTium", 3, alt), &home_url);
    let found = site_faults(&dir, URL, HOME_MD).unwrap();
    assert!(
        found.len() == 1 && found[0].starts_with("keys/index.html: og:url"),
        "{found:?}"
    );

    let dir = fixture("missing", &card(URL, "VTium", 3, alt), &inner);
    std::fs::remove_file(dir.join("showcase/hero.png")).unwrap();
    let found = site_faults(&dir, URL, HOME_MD).unwrap();
    assert!(
        found.len() == 1 && found[0].contains("is not in the built site"),
        "{found:?}"
    );
}

/// A site whose inner pages lack Zensical's generator tag leaves the walk
/// no page to check, and that is a fault, not a pass.
#[test]
fn a_site_with_no_inner_page_to_check_is_a_fault() {
    let alt = ALT;
    let dir = fixture(
        "generator",
        &card(URL, "VTium", 3, alt),
        &card(&format!("{URL}keys/"), "Keys", 3, alt),
    );
    let inner = dir.join("keys/index.html");
    let html = std::fs::read_to_string(&inner).unwrap();
    std::fs::write(&inner, html.replace(GENERATOR, "")).unwrap();
    let found = site_faults(&dir, URL, HOME_MD).unwrap();
    assert!(
        found.len() == 1 && found[0].contains("no page besides the home page"),
        "{found:?}"
    );
}
