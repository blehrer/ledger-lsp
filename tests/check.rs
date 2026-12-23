//! `ledger-lsp check` exit codes, run as a process the way CI runs it.

use std::path::{Path, PathBuf};
use std::process::Command;

fn workspace(name: &str, plan: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("ledger-lsp-check-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let f = root.join("specs/001-a");
    std::fs::create_dir_all(&f).unwrap();
    std::fs::write(f.join("spec.md"), "# Spec\n\n- **FR-001**: Does a thing.\n").unwrap();
    std::fs::write(f.join("plan.md"), plan).unwrap();
    root
}

fn check(root: &Path, flags: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ledger-lsp"))
        .arg("check")
        .args(flags)
        .arg(root.join("specs"))
        .output()
        .unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned())
}

#[test]
fn warnings_pass_by_default_and_fail_with_strict() {
    let root = workspace("warn", "Implements FR-999.\n");
    let (code, out) = check(&root, &[]);
    assert!(out.contains("undefined FR-999"), "{out}");
    assert_eq!(code, Some(0), "a warning alone passes by default");
    let (code, _) = check(&root, &["--strict"]);
    assert_eq!(code, Some(1), "--strict fails on a warning");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn clean_specs_pass_with_strict() {
    let root = workspace("clean", "Implements FR-001.\n");
    let (code, out) = check(&root, &["--strict"]);
    assert_eq!((code, out.as_str()), (Some(0), ""));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn errors_fail_with_or_without_strict() {
    let root = workspace("err", "Implements 099:FR-001.\n");
    assert_eq!(check(&root, &[]).0, Some(1));
    assert_eq!(check(&root, &["--strict"]).0, Some(1));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn code_in_a_subdirectory_is_checked_against_the_specs_above_it() {
    let root = workspace("code", "Implements FR-999.\n");
    std::fs::create_dir_all(root.join("web")).unwrap();
    std::fs::write(root.join("web/a.ts"), "// 001:FR-001\nconst s = '001:FR-002';\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ledger-lsp"))
        .args(["check", "--strict", "web"])
        .current_dir(&root)
        .output()
        .unwrap();
    // The specs resolve the citations, and their own diagnostics stay out.
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "a.ts:2:12: undefined FR-002 is not defined in 001-a\n"
    );
    assert_eq!(out.status.code(), Some(1));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ambiguous_bare_ids_in_code_are_printed_and_pass_with_strict() {
    let root = workspace("hint", "Implements FR-001.\n");
    std::fs::create_dir_all(root.join("specs/002-b")).unwrap();
    std::fs::write(root.join("specs/002-b/spec.md"), "- **FR-001**: Another thing.\n").unwrap();
    std::fs::write(root.join("a.ts"), "// FR-001\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ledger-lsp"))
        .args(["check", "--strict"])
        .arg(&root)
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        printed.starts_with("a.ts:1:4: ambiguous FR-001 has 2 definitions"),
        "{printed}"
    );
    assert_eq!(out.status.code(), Some(0), "a hint never fails the check");
    let _ = std::fs::remove_dir_all(&root);
}
