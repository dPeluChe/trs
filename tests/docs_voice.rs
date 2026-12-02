//! The site is public copy and follows the brand voice (docs/brand/README.md):
//! no em dashes. 26 had crept into usetrs.dev prose before this check.

#[test]
fn the_site_has_no_em_dash_outside_an_empty_table_cell() {
    let html = std::fs::read_to_string("docs/index.html").expect("docs/index.html");
    let offending: Vec<(usize, &str)> = html
        .lines()
        .enumerate()
        .filter(|(_, l)| {
            // A lone dash in a table cell means "not supported", not punctuation.
            let rest = l.to_ascii_lowercase().replace(">&mdash;</td>", "");
            ["—", "&mdash;", "&#8212;", "&#x2014;"]
                .iter()
                .any(|d| rest.contains(d))
        })
        .map(|(i, l)| (i + 1, l.trim()))
        .collect();
    assert!(
        offending.is_empty(),
        "em dashes in docs/index.html prose: {offending:#?}"
    );
}
