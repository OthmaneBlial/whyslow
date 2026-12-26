//! Everything whyslow prints, frozen. Review changes with `cargo insta review`,
//! or accept them with `INSTA_UPDATE=always cargo test`.

use std::process::Command;
use whyslow::config::Config;
use whyslow::score::Diagnosis;
use whyslow::snapshot::Os;
use whyslow::style::Style;
use whyslow::{demo, history, report, rules, share};

fn tired() -> Diagnosis {
    Diagnosis::new(demo::tired(), &Config::default())
}

#[test]
fn report_for_a_tired_laptop() {
    insta::assert_snapshot!(report::render(&tired(), &Style::plain(80), false));
}

#[test]
fn report_for_a_narrow_terminal() {
    insta::assert_snapshot!(report::render(&tired(), &Style::plain(50), false));
}

#[test]
fn roast() {
    insta::assert_snapshot!(report::render(&tired(), &Style::plain(80), true));
}

#[test]
fn report_for_a_healthy_computer() {
    let mut s = demo::healthy(Os::Linux);
    demo::add_app(&mut s, "Firefox", 1400, 6, 12.0);
    demo::add_app(&mut s, "Thunderbird", 420, 0, 1.0);
    let d = Diagnosis::new(s, &Config::default());
    insta::assert_snapshot!(report::render(&d, &Style::plain(80), false));
}

#[test]
fn before_and_after() {
    let after = Diagnosis::new(demo::rested(), &Config::default());
    insta::assert_snapshot!(history::render(&tired(), &after, &Style::plain(80)));
}

#[test]
fn share_text() {
    let d = Diagnosis::new(share::anonymize(&demo::tired()), &Config::default());
    insta::assert_snapshot!(share::text(&d, false));
}

#[test]
fn explanation() {
    insta::assert_snapshot!(report::explain(rules::find("swap-thrash").unwrap(), &Style::plain(80)));
}

#[test]
fn list_of_rules() {
    insta::assert_snapshot!(report::rule_list(&Style::plain(80)));
}

/// Runs the real program. Nothing here may touch this computer, so only demo data and errors.
fn whyslow(args: &[&str]) -> (bool, String, String) {
    let empty = std::env::temp_dir().join("whyslow-no-config");
    let out = Command::new(env!("CARGO_BIN_EXE_whyslow"))
        .args(args)
        .env("XDG_CONFIG_HOME", &empty)
        .env("XDG_STATE_HOME", &empty)
        .env("LOCALAPPDATA", &empty)
        .env("COLUMNS", "80")
        .output()
        .unwrap();
    (out.status.success(), String::from_utf8(out.stdout).unwrap().replace("\r\n", "\n"), String::from_utf8(out.stderr).unwrap())
}

#[test]
fn dry_run_says_exactly_what_would_happen() {
    let (ok, out, _) = whyslow(&["--demo", "--dry-run", "--plain"]);
    assert!(ok);
    insta::assert_snapshot!(out.replace(std::path::MAIN_SEPARATOR, "/"));
}

#[test]
fn json_is_valid_and_stable() {
    let (ok, out, _) = whyslow(&["--demo", "--json"]);
    assert!(ok);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((v["schema"].as_u64(), v["score"].as_u64(), v["slow"].as_bool()), (Some(1), Some(91), Some(true)));
    let (_, rules, _) = whyslow(&["--explain", "list", "--json"]);
    assert!(serde_json::from_str::<serde_json::Value>(&rules).unwrap().as_array().unwrap().len() > 30);
    let first = &v["causes"][0];
    for key in ["id", "title", "headline", "app", "severity", "confidence", "evidence", "explanation", "fix"] {
        assert!(!first[key].is_null(), "{key}");
    }
    assert_eq!((first["fix"]["action"].as_str(), first["severity"].as_str()), (Some("quit"), Some("critical")));
}

#[test]
fn snapshots_can_be_shared_and_replayed() {
    let (ok, raw, _) = whyslow(&["--demo", "--snapshot", "--share"]);
    assert!(ok && !raw.contains("/Users/"));
    let file = std::env::temp_dir().join(format!("whyslow-replay-{}.json", std::process::id()));
    std::fs::write(&file, raw).unwrap();
    let path = file.to_str().unwrap();
    let (ok, out, _) = whyslow(&["--replay", path, "--plain"]);
    assert!(ok && out.contains("Chrome uses 6.2 GB"), "{out}");
    let (ok, out, _) = whyslow(&["--demo", "--compare", path, "--plain"]);
    assert!(ok && out.contains("Before") && out.contains("Nothing noticeable changed"), "{out}");
    std::fs::remove_file(file).unwrap();
}

#[test]
fn cards_can_be_png_or_svg_but_nothing_else() {
    let dir = std::env::temp_dir().join(format!("whyslow-card-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, start) in [("a.png", &b"\x89PNG"[..]), ("a.svg", b"<svg")] {
        let path = dir.join(name);
        assert!(whyslow(&["--demo", "--card", path.to_str().unwrap()]).0);
        assert!(std::fs::read(path).unwrap().starts_with(start), "{name}");
    }
    let (ok, _, err) = whyslow(&["--demo", "--card", dir.join("a.gif").to_str().unwrap()]);
    assert!(!ok && err.contains(".png or an .svg"), "{err}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn every_cause_ends_with_something_to_do() {
    let mut d = tired();
    d.causes.iter_mut().for_each(|c| c.fix = None);
    let out = report::render(&d, &Style::plain(80), false);
    assert!(out.contains("-> Quit the biggest app you are not using."), "{out}");
}

#[test]
fn mistakes_get_helpful_answers() {
    let (ok, _, err) = whyslow(&["--explain", "swap"]);
    assert!(!ok && err.contains("Did you mean swap-thrash or swap-parked?"), "{err}");
    let (ok, _, err) = whyslow(&["--demo", "--ai"]);
    assert!(!ok && err.contains("[ai]"), "{err}");
    let (ok, _, err) = whyslow(&["--replay", "Cargo.toml"]);
    assert!(!ok && err.contains("not a whyslow snapshot"), "{err}");
    let (ok, _, err) = whyslow(&["--demo", "--fix"]);
    assert!(!ok && err.contains("terminal"), "{err}");
    let (ok, _, err) = whyslow(&["--watch"]);
    assert!(!ok && err.contains("needs a terminal"), "{err}");
}

#[test]
fn completions_man_page_and_config_print() {
    for shell in ["bash", "zsh", "fish", "powershell"] {
        assert!(whyslow(&["completions", shell]).1.contains("explain"), "{shell}");
    }
    assert!(whyslow(&["man"]).1.contains(".TH whyslow"));
    assert!(whyslow(&["config"]).1.contains("[thresholds]"));
}

#[cfg(unix)]
#[test]
fn a_reader_that_leaves_early_is_not_an_error() {
    use std::process::{Command, Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_whyslow"))
        .args(["--demo", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    assert_eq!(String::from_utf8_lossy(&child.wait_with_output().unwrap().stderr), "");
}
