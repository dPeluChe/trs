//! `ls -l` listings: what a long row keeps, and what is said only once.

use assert_cmd::Command;

fn parse_ls(input: &str) -> String {
    let mut cmd = Command::cargo_bin("trs").unwrap();
    let out = cmd.args(["parse", "ls"]).write_stdin(input).output();
    String::from_utf8(out.unwrap().stdout).unwrap()
}

#[test]
fn a_long_listing_keeps_permissions_date_and_size() {
    let out = parse_ls(
        "total 8\n\
         drwxr-xr-x   3 u g 4096 Jan 15 10:30 .\n\
         -rw-------@  1 u g    2 Jan 15 10:31 secret\n\
         -rwxr-xr-x   1 u g 1.2K Jan 15 10:32 run.sh\n",
    );
    assert!(
        out.contains("secret  2B  -rw-------@  Jan 15 10:31\n"),
        "{out}"
    );
    assert!(
        out.contains("run.sh  1.2K  -rwxr-xr-x  Jan 15 10:32\n"),
        "{out}"
    );
    assert!(
        out.contains("[2 files; links, owner, group omitted]"),
        "{out}"
    );
}

#[test]
fn a_long_iso_listing_loses_no_entry() {
    let out = parse_ls("-rw-r--r-- 1 u g 12 2026-12-29 10:00 a b.txt\n");
    assert!(
        out.contains("a b.txt  12B  -rw-r--r--  2026-12-29 10:00\n"),
        "{out}"
    );
}

#[test]
fn a_short_listing_says_nothing_about_long_columns() {
    assert!(!parse_ls("src\nCargo.toml\n").contains("omitted"));
}

#[test]
fn what_most_rows_share_prints_once() {
    let out = parse_ls(
        "drwxr-xr-x 3 u g   96 Jan 15 10:30 sub\n\
         -rw-r--r-- 1 u g   10 Jan 15 10:30 a.rs\n\
         -rw-r--r-- 1 u g   10 Jan 15 10:30 b.rs\n\
         -rw-r--r-- 1 u g   10 Jan 15 10:30 c.rs\n\
         -rw------- 1 u g   10 Jan 15 10:30 key\n\
         -rw-r--r-- 1 u g   10 Jan 16 09:00 new.rs\n",
    );
    let expected = "unless shown: files -rw-r--r--, Jan 15 10:30\n\
         sub/  drwxr-xr-x\n\
         a.rs  10B\nb.rs  10B\nc.rs  10B\n\
         key  10B  -rw-------\n\
         new.rs  10B  Jan 16 09:00\n";
    assert!(out.starts_with(expected), "{out}");
}

#[test]
fn each_folder_keeps_its_own_files() {
    let out = parse_ls(
        "one:\ntotal 8\n-rw-r--r-- 1 u g 10 Jan 15 10:30 README.md\n\n\
         docs/empty:\ntotal 0\n\n\
         docs/two:\ntotal 8\n-rw-r--r-- 1 u g 20 Jan 15 10:31 README.md\n\n\
         last:\ntotal 0\n",
    );
    let expected = "one:\nREADME.md  10B  -rw-r--r--  Jan 15 10:30\n\
         docs/empty:\n\
         docs/two:\nREADME.md  20B  -rw-r--r--  Jan 15 10:31\n\
         last:\n[2 files;";
    assert!(out.starts_with(expected), "{out}");
}

#[test]
fn a_file_whose_name_ends_in_a_colon_is_not_a_folder() {
    let out =
        parse_ls("-rw-r--r-- 1 u g 10 Jan 15 10:30 a\n-rw-r--r-- 1 u g 10 Jan 15 10:30 odd:\n");
    assert!(out.contains("odd:  10B"), "{out}");
    assert!(out.contains("[2 files"), "{out}");
}

#[test]
fn a_device_keeps_its_numbers_and_its_date() {
    let out = parse_ls("crw-rw-rw- 1 root wheel 3, 2 Jan 15 10:30 null\n");
    assert!(
        out.contains("null  3, 2  crw-rw-rw-  Jan 15 10:30\n"),
        "{out}"
    );
    let out = parse_ls("crw-rw-rw- 1 root wheel 3, 2 2026-12-29 10:00 null\n");
    assert!(
        out.contains("null  3, 2  crw-rw-rw-  2026-12-29 10:00\n"),
        "{out}"
    );
}

#[test]
fn a_month_in_a_name_is_not_the_date() {
    let out = parse_ls("-rw-r--r-- 1 u g 12 2026-12-29 10:00 notes Jan 5 x.txt\n");
    assert!(out.contains("notes Jan 5 x.txt  12B"), "{out}");
}

/// A newline in a file name leaves a piece of it alone on a line.
#[test]
fn a_row_without_a_mode_does_not_pass_for_the_shared_one() {
    let row = |name| format!("-rw-r--r-- 1 u g 10 Jan 15 10:30 {name}\n");
    let same = ["a", "b", "c"].map(row).concat();
    let out = parse_ls(&format!(
        "{same}-rw------- 1 u g 10 Jan 15 10:30 key\nrest\n-rw-r--r--\n"
    ));
    assert!(out.contains("rest  ?  ?\n"), "{out}");
    assert!(out.contains("-rw-r--r--  ?  ?\n"), "{out}");
    assert!(out.contains("key  10B  -rw-------\n"), "{out}");
}
