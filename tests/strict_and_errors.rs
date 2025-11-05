use assert_cmd::prelude::*;
use std::fs;
use std::process::Command;

#[test]
fn non_strict_unknown_type_is_ignored() {
    // Prepare a tiny CSV with an unknown type row
    let input_path = "tests/fixtures/non_strict_unknown_type.csv";
    let csv = "type, client, tx, amount\nunknown, 1, 1, 1.0\ndeposit, 2, 2, 1.0000\n";
    fs::create_dir_all("tests/fixtures").unwrap();
    fs::write(input_path, csv).unwrap();

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("payment_engine"));
    let assert = cmd
        .arg(input_path)
        .assert()
        .success();

    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(out.starts_with("client,available,held,total,locked"));
    assert!(out.contains("2,1.0000,0.0000,1.0000,false"));
}

#[test]
fn strict_missing_amount_fails() {
    let input_path = "tests/fixtures/strict_missing_amount.csv";
    let csv = "type, client, tx, amount\ndeposit, 1, 1, \n"; // missing amount
    fs::create_dir_all("tests/fixtures").unwrap();
    fs::write(input_path, csv).unwrap();

    let mut cmd = Command::new(assert_cmd::cargo::cargo_bin!("payment_engine"));
    cmd.arg("--strict")
        .arg(input_path)
        .assert()
        .failure();
}


