use std::process::Command;

fn run(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_dotenv-lint"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("run binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn good_file_passes_against_example() {
    let (code, out) = run(&[
        "tests/fixtures/good.env",
        "--example",
        "tests/fixtures/example.env",
        "--strict",
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("0 error(s), 0 warning(s)"));
}

#[test]
fn bad_file_fails_and_never_leaks_values() {
    let (code, out) = run(&[
        "tests/fixtures/bad.env",
        "--example",
        "tests/fixtures/example.env",
    ]);
    assert_eq!(code, 1);
    for c in [
        "space-around-equals",
        "duplicate-key",
        "lowercase-key",
        "unquoted-whitespace",
        "invalid-line",
        "missing-key",
        "extra-key",
    ] {
        assert!(out.contains(c), "missing {c} in\n{out}");
    }
    assert!(!out.contains("supersecretvalue123"));
    assert!(!out.contains("192.0.2.10"));
}

#[test]
fn json_output() {
    let (code, out) = run(&["tests/fixtures/bad.env", "--format", "json"]);
    assert_eq!(code, 1);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["errors"], 1);
    assert_eq!(v["files"][0]["keys"], 5);
    assert!(!out.contains("supersecretvalue123"));
}

#[test]
fn strict_and_ignore() {
    let (code, _) = run(&["tests/fixtures/bad.env", "--ignore", "invalid-line"]);
    assert_eq!(code, 0);
    let (code, _) = run(&[
        "tests/fixtures/bad.env",
        "--ignore",
        "invalid-line",
        "--strict",
    ]);
    assert_eq!(code, 1);
    let (code, _) = run(&["tests/fixtures/bad.env", "--ignore", "no-such-code"]);
    assert_eq!(code, 2);
}

#[test]
fn list_keys_masks_values() {
    let (code, out) = run(&["tests/fixtures/good.env", "--list-keys"]);
    assert_eq!(code, 0);
    assert!(out.contains("GREETING=****** (11 chars)"));
    assert!(!out.contains("hello"));
}

#[test]
fn missing_file_is_exit_2() {
    let (code, _) = run(&["tests/fixtures/does-not-exist.env"]);
    assert_eq!(code, 2);
}
