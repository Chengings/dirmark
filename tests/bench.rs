//! Tests of `bench/bench.sh --compare`, run in a throwaway repo root with
//! stubbed tools, so nothing is really built or timed.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn write_script(path: &Path, body: &str) {
    fs::write(path, format!("#!/usr/bin/env bash\n{body}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A fake repo root holding the real bench.sh, or `None` without jq.
fn fake_repo(name: &str) -> Option<PathBuf> {
    if Command::new("jq").arg("--version").output().is_err() {
        eprintln!("jq not found; skipped");
        return None;
    }
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    for dir in ["bench", "bin", "target/release"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    fs::copy(
        concat!(env!("CARGO_MANIFEST_DIR"), "/bench/bench.sh"),
        root.join("bench/bench.sh"),
    )
    .unwrap();

    // Every command works except the one named in $BROKEN
    write_script(
        &root.join("target/release/dirmark"),
        "[[ $1 != \"${BROKEN-}\" ]] && echo ok\n",
    );
    write_script(&root.join("bin/cargo"), "exit 0\n");
    // One commit, with uncommitted changes
    write_script(
        &root.join("bin/git"),
        "[[ $1 == rev-parse ]] && echo abc1234\n",
    );
    // Reports $MEDIAN seconds for each `-n NAME`
    write_script(
        &root.join("bin/hyperfine"),
        r#"[[ $1 == --version ]] && { echo "hyperfine stub"; exit; }
names=()
while (($#)); do
    case $1 in
        -n) names+=("$2"); shift 2 ;;
        --export-json) out=$2; shift 2 ;;
        *) shift ;;
    esac
done
printf '%s\n' "${names[@]}" | jq -R --argjson m "$MEDIAN" \
    '{command: ., median: $m, mean: $m, stddev: 0, min: $m, max: $m, times: [$m]}' |
    jq -s '{results: .}' >"$out"
"#,
    );
    Some(root)
}

fn bench(root: &Path, args: &[&str], median: &str, broken: &str) -> Output {
    let path = format!(
        "{}:{}",
        root.join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    Command::new("bash")
        .arg(root.join("bench/bench.sh"))
        .args(args)
        .env("PATH", path)
        .env("MEDIAN", median)
        .env("BROKEN", broken)
        .output()
        .unwrap()
}

/// Run a baseline and return its results file.
fn baseline(root: &Path) -> String {
    let out = bench(root, &[], "0.001", "");
    assert!(out.status.success(), "{out:?}");
    let mut found: Vec<_> = fs::read_dir(root.join("bench/results"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    assert_eq!(found.len(), 1);
    found.remove(0).to_str().unwrap().to_string()
}

#[test]
fn compare_never_overwrites_its_baseline() {
    let Some(root) = fake_repo("bench-overwrite") else {
        return;
    };
    let base = baseline(&root);
    let before = fs::read_to_string(&base).unwrap();

    // Same day, commit and label, but ten times slower
    let out = bench(&root, &["--compare", &base], "0.010", "");

    assert_eq!(fs::read_to_string(&base).unwrap(), before);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
}

#[test]
fn compare_fails_when_a_baseline_command_is_missing() {
    let Some(root) = fake_repo("bench-missing") else {
        return;
    };
    let base = baseline(&root);

    let out = bench(&root, &["--compare", &base], "0.001", "");
    assert_eq!(out.status.code(), Some(0), "{out:?}");

    let out = bench(&root, &["--compare", &base], "0.001", "list");
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let report = String::from_utf8_lossy(&out.stdout);
    for fixture in ["small", "large"] {
        assert!(
            report.lines().any(|l| l.starts_with(fixture)
                && l.contains(" list ")
                && l.contains("missing")
                && l.ends_with("BREACH")),
            "{report}"
        );
    }
}
