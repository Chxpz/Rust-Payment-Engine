use assert_cmd::prelude::*;
use std::fs;
use std::process::Command;

fn sort_csv_rows(csv: &str) -> String {
    let lines: Vec<&str> = csv.lines().collect();
    if lines.is_empty() {
        return String::new();
    }
    let header = lines[0];
    let mut body: Vec<&str> = lines
        .into_iter()
        .skip(1)
        .filter(|l| !l.is_empty())
        .collect();
    body.sort_unstable();
    let mut out = String::new();
    out.push_str(header);
    out.push('\n');
    for line in body {
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[test]
fn golden_small() {
    let input = "examples/sample_input.csv";
    let expected = fs::read_to_string("examples/sample_output.csv").expect("read expected");

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("payment_engine"));
    let assert = cmd
        .arg(input)
        .assert()
        .success();

    let output = String::from_utf8(assert.get_output().stdout.clone()).expect("utf8 stdout");

    let norm_out = sort_csv_rows(&output);
    let norm_exp = sort_csv_rows(&expected);

    assert_eq!(norm_out, norm_exp);
}
