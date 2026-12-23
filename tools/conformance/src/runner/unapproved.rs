//! Tier 1's unapproved list, `unapproved.tsv` at the tool's root: the test
//! cases whose baselines the maintainer has not reviewed yet (ADR-1503
//! D10, D11). A name on it is a case of `corpus/cases.list`, whose view
//! baselines wait, or a behaviour scenario of `scenarios/`, whose
//! transcript waits. An unapproved baseline is compared and reported, and
//! fails no run. Every other baseline judges. vtium-unapproved reads the
//! list, and [`check`] holds each name to the test cases it may name.

use vtium_unapproved::{FILE, List};

/// Checks each name of `list` against the test cases it may name: a case
/// of `cases.list` (`is_case`) or a behaviour scenario (`is_scenario`). A
/// name that is neither, or both, stops the run, since the list could not
/// say which baseline waits.
pub fn check(
    list: &List,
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
    fn each_listed_name_is_one_case_or_one_behaviour_scenario() {
        let list = List::parse(FILE, "six-a\tnew\nkey-b\tnew\n").unwrap_or_else(|e| panic!("{e}"));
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
