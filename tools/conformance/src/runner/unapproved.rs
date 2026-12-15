//! Tier 1's unapproved list, `unapproved.tsv` at the tool's root: the test
//! cases whose baselines the maintainer has not reviewed yet (ADR-1503
//! D10, D11). A name on it is a case of `corpus/cases.list`, whose view
//! baselines wait, or a behaviour scenario of `scenarios/`, whose
//! transcript waits. An unapproved baseline is compared and reported, and
//! fails no run. Every other baseline judges.

use std::collections::BTreeMap;

/// The list's file, from the tool's root.
pub const FILE: &str = "unapproved.tsv";

/// The names `unapproved.tsv` lists, `NAME REASON` a line, with the reason
/// each waits for review.
pub fn parse(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let line_no = n.saturating_add(1);
        let Some((name, reason)) = line.split_once('\t') else {
            return Err(format!("{FILE}:{line_no}: want NAME<TAB>REASON"));
        };
        if name.is_empty() || reason.trim().is_empty() {
            return Err(format!("{FILE}:{line_no}: want NAME<TAB>REASON"));
        }
        if out.insert(name.to_owned(), reason.to_owned()).is_some() {
            return Err(format!("{FILE}:{line_no}: {name} listed twice"));
        }
    }
    Ok(out)
}

/// Checks each name of `list` against the test cases it may name: a case
/// of `cases.list` (`is_case`) or a behaviour scenario (`is_scenario`). A
/// name that is neither, or both, stops the run, since the list could not
/// say which baseline waits.
pub fn check(
    list: &BTreeMap<String, String>,
    is_case: impl Fn(&str) -> bool,
    is_scenario: impl Fn(&str) -> bool,
) -> Result<(), String> {
    for name in list.keys() {
        match (is_case(name), is_scenario(name)) {
            (true, false) | (false, true) => {}
            (false, false) => {
                return Err(format!(
                    "{FILE} names {name}, which is no case of corpus/cases.list and no behaviour scenario in scenarios/."
                ));
            }
            (true, true) => {
                return Err(format!(
                    "{FILE} names {name}, which is both a case of corpus/cases.list and a behaviour scenario in scenarios/. Rename one of them, so the list names one test case."
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unapproved_list_reads_each_name_once_with_its_reason() {
        let list = parse("# NAME\tREASON\nsix-a\tnot reviewed\n\nsix-b\tnew\n");
        assert_eq!(list.map(|l| l.len()), Ok(2));
        assert!(parse("six-a\n").is_err());
        assert!(parse("six-a\t \n").is_err());
        assert!(parse("six-a\tx\nsix-a\ty\n").is_err());
    }

    #[test]
    fn each_listed_name_is_one_case_or_one_behaviour_scenario() {
        let list = parse("six-a\tnew\nkey-b\tnew\n").unwrap_or_default();
        let case = |n: &str| n == "six-a";
        let scenario = |n: &str| n == "key-b";
        assert_eq!(check(&list, case, scenario), Ok(()));
        let neither = check(&list, |_| false, scenario);
        assert!(
            matches!(&neither, Err(e) if e.contains("six-a") && e.contains("no case")),
            "{neither:?}"
        );
        let both = check(&list, |n| n == "six-a" || n == "key-b", scenario);
        assert!(
            matches!(&both, Err(e) if e.contains("key-b") && e.contains("both")),
            "{both:?}"
        );
    }
}
