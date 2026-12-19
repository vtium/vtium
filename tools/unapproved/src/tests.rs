use super::*;

fn parse(text: &str) -> Result<List, Error> {
    List::parse("x/unapproved.tsv", text)
}

fn refusal(text: &str) -> String {
    match parse(text) {
        Ok(list) => panic!("read {:?} from {text:?}", list.rows()),
        Err(e) => e.to_string(),
    }
}

#[test]
fn a_list_reads_its_rows_in_order_and_skips_comments_and_blank_lines() {
    let list = parse("# KEY\tREASON\n\nb\tnew\n  \n#c\tnot a row\na/x\twaits, still\n")
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(list.keys().collect::<Vec<_>>(), ["b", "a/x"]);
    assert_eq!(list.get("a/x"), Some("waits, still"));
    assert_eq!(list.get("#c"), None);
    assert!(list.contains("b"));
    assert!(!list.contains("c"));
    assert_eq!(list.rows()[0].reason, "new");
    assert_eq!(list.file(), Path::new("x/unapproved.tsv"));
}

#[test]
fn a_row_with_no_tab_is_refused_with_its_file_and_line() {
    let e = refusal("# head\nok\tfine\nlonely\n");
    assert_eq!(
        e,
        "x/unapproved.tsv:3: this row has no tab. A row is the key, a tab and the reason."
    );
}

#[test]
fn a_row_with_a_second_tab_is_refused() {
    let e = refusal("a\tone\ttwo\n");
    assert!(
        e.starts_with("x/unapproved.tsv:1: this row has a second tab."),
        "{e}"
    );
}

#[test]
fn a_row_with_no_key_is_refused() {
    let e = refusal("\tonly a reason\n");
    assert_eq!(e, "x/unapproved.tsv:1: this row has no key before its tab.");
}

#[test]
fn a_row_with_a_blank_reason_is_refused() {
    for text in ["a\t\n", "a\t  \n"] {
        let e = refusal(text);
        assert_eq!(
            e, "x/unapproved.tsv:1: a has no reason after its tab.",
            "{text:?}"
        );
    }
}

#[test]
fn a_key_listed_twice_is_refused_with_both_lines() {
    let e = refusal("a\tone\n# between\na\ttwo\n");
    assert_eq!(
        e,
        "x/unapproved.tsv:3: a is listed twice. It is listed first on line 1."
    );
}

#[test]
fn adding_a_row_keeps_every_line_and_appends_the_row() {
    let text = "# head\n\nb\tnew\n# tail";
    let mut list = parse(text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(list.add("a", "written today"), Ok(true));
    assert_eq!(list.add("b", "again"), Ok(false));
    assert_eq!(list.text(), "# head\n\nb\tnew\n# tail\na\twritten today\n");
    assert_eq!(list.get("b"), Some("new"));
    let back = parse(&list.text()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(back.keys().collect::<Vec<_>>(), ["b", "a"]);
}

#[test]
fn a_row_that_would_not_read_back_is_not_added() {
    let mut list = parse("").unwrap_or_else(|e| panic!("{e}"));
    for (key, reason) in [
        ("", "why"),
        ("#a", "why"),
        ("a\tb", "why"),
        ("a\nb", "why"),
        ("a", ""),
        ("a", " "),
        ("a", "one\ttwo"),
        ("a", "one\ntwo"),
    ] {
        assert!(list.add(key, reason).is_err(), "{key:?} {reason:?}");
    }
    assert_eq!(list.text(), "");
}

#[test]
fn removing_a_row_keeps_every_other_line_as_it_was() {
    let text = "# head\r\na\tone\n\nb\ttwo\nc\tthree";
    let mut list = parse(text).unwrap_or_else(|e| panic!("{e}"));
    assert!(list.remove("b"));
    assert!(!list.remove("b"));
    assert!(list.remove("c"));
    assert_eq!(list.text(), "# head\r\na\tone\n\n");
    assert_eq!(list.keys().collect::<Vec<_>>(), ["a"]);
    assert_eq!(list.add("b", "back"), Ok(true));
    assert_eq!(list.text(), "# head\r\na\tone\n\nb\tback\n");
}

#[test]
fn an_error_is_its_message_as_a_string() {
    let e = parse("a\n").unwrap_err();
    assert_eq!(String::from(e.clone()), e.to_string());
}
