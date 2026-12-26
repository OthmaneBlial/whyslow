//! Runs fixes. Nothing here happens without a "y" typed for that exact change.

use crate::fix::{self, Action, Fix, Target};
use crate::fmt;
use crate::snapshot::{Cache, StartupItem, StartupKind};
use crate::style::{Color, Style, wrap};
use anyhow::Result;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// How long an app gets to save its work and leave.
const PATIENCE: Duration = Duration::from_secs(10);

/// Asks a yes or no question. Anything but y or yes means no, including Enter and end of input.
pub fn confirm(question: &str, st: &Style) -> bool {
    print!("{} ", st.fit(&format!("  {} {}", st.bold(Color::Cream, question), st.dim("[y/N]"))));
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).is_ok() && matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

pub fn announce(fix: &Fix, st: &Style) {
    println!("\n{}", st.fit(&format!("  {}", st.bold(Color::Mint, format!("{} {}: {}", st.arrow(), fix.label, fix.effect)))));
}

/// Shows one fix, asks, and does it. Returns whether measuring again can show a difference.
pub fn offer(fix: &Fix, st: &Style) -> Result<bool> {
    announce(fix, st);
    for step in &fix.steps {
        for (i, l) in wrap(step, st.width - 6).into_iter().enumerate() {
            println!("    {} {l}", st.dim(if i == 0 { st.bullet() } else { " " }));
        }
    }
    match &fix.action {
        Action::Guide => {
            println!("    {}", st.dim("whyslow leaves this one to you."));
            Ok(false)
        }
        Action::Quit { app, main, all } => quit(app, main, all, st),
        Action::LowerPriority { all, .. } => {
            if confirm("Fix it?", st) {
                lower_priority(all, st);
            }
            Ok(false)
        }
        Action::ClearCaches { caches } => clear_caches(caches, st),
        Action::DisableStartup { items } => disable_startup(items, st),
        Action::Command { run, undo } => {
            println!("    {}", st.dim(format!("Runs: {}", run.join(" "))));
            if !confirm("Fix it?", st) {
                return Ok(false);
            }
            let done = succeeds(&run[0], &run[1..]);
            if done {
                good(st, format!("Done. Undo with: {undo}"));
            } else {
                bad(st, format!("That didn't work. Try it yourself: {}", run.join(" ")));
            }
            Ok(done)
        }
    }
}

pub fn good(st: &Style, text: impl AsRef<str>) {
    println!("{}", st.fit(&format!("  {}", st.paint(Color::Mint, text))));
}

fn bad(st: &Style, text: impl AsRef<str>) {
    println!("{}", st.fit(&format!("  {}", st.paint(Color::Honey, text))));
}

fn succeeds(program: &str, args: &[impl AsRef<std::ffi::OsStr>]) -> bool {
    Command::new(program).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// The targets that still are the process we measured: same pid, same start time.
fn still_running(targets: &[Target]) -> Vec<&Target> {
    let Ok(mut sys) = System::new() else { return vec![] };
    let pids: Vec<Pid> = targets.iter().map(|t| Pid::from_u32(t.pid)).collect();
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&pids), true, ProcessRefreshKind::nothing().without_tasks());
    let alive = |t: &&Target| {
        sys.process(Pid::from_u32(t.pid))
            .is_some_and(|p| p.start_time().abs_diff(t.started) <= 3 && p.status() != sysinfo::ProcessStatus::Zombie)
    };
    targets.iter().filter(alive).collect()
}

fn quit(app: &str, main: &Target, all: &[Target], st: &Style) -> Result<bool> {
    if !confirm("Fix it?", st) {
        return Ok(false);
    }
    let running = still_running(all);
    if running.is_empty() {
        good(st, format!("{} already quit by itself.", fmt::capital(app)));
        return Ok(true);
    }
    let main_alive = running.iter().any(|t| t.pid == main.pid);
    let mut asked: Vec<u32> = running.iter().map(|t| t.pid).collect();
    match if main_alive { ask_to_quit(main, &running) } else { Asked::NoWindow } {
        Asked::All => {}
        Asked::Only(pids) => asked = pids,
        // Windows has no polite way to stop a program without a window.
        Asked::NoWindow if cfg!(windows) => {
            bad(st, format!("{} has no window to close, so it can only be stopped by force.", fmt::capital(app)));
            return force(app, all, st);
        }
        // Command-line programs have no quit menu. A stop signal is their normal way to end.
        Asked::NoWindow => still_running(all).into_iter().for_each(|t| {
            signal(t, false);
        }),
        // Sending a signal now would skip the "save changes?" question, so don't.
        Asked::Refused => {
            bad(st, format!("Your system didn't let whyslow ask {app} to quit. Please quit it from its own menu."));
            return Ok(false);
        }
    }
    print!("  {}", st.dim(format!("Waiting for {app} to finish...")));
    let _ = std::io::stdout().flush();
    let start = Instant::now();
    // Linux asks the main process first, so that it can close its helpers in order. Then the rest gets the signal too.
    let mut rest_asked = !cfg!(target_os = "linux");
    while start.elapsed() < PATIENCE && !still_running(all).is_empty() {
        std::thread::sleep(Duration::from_millis(200));
        if !rest_asked && start.elapsed() > Duration::from_secs(3) {
            rest_asked = true;
            for t in still_running(all) {
                signal(t, false);
            }
        }
    }
    println!();
    let left = still_running(all);
    if left.is_empty() {
        good(st, format!("{} quit.", fmt::capital(app)));
        return Ok(true);
    }
    if !left.iter().any(|t| asked.contains(&t.pid)) {
        // Crash reporters and updaters take their time. They have nothing to save, and need no force.
        good(st, format!("{} quit. Some of its helpers are still finishing.", fmt::capital(app)));
        return Ok(true);
    }
    bad(st, format!("{} is still running. It may be asking you to save something, so look at its window first.", fmt::capital(app)));
    force(app, all, st)
}

fn force(app: &str, all: &[Target], st: &Style) -> Result<bool> {
    if !confirm(&format!("Force it to stop? Unsaved work in {app} is lost."), st) {
        return Ok(false);
    }
    // Look again: it may have finished while the question was open.
    for t in still_running(all) {
        signal(t, true);
    }
    std::thread::sleep(Duration::from_millis(500));
    let left = still_running(all).len();
    if left == 0 {
        good(st, format!("{} stopped.", fmt::capital(app)));
    } else {
        bad(st, format!("{left} of its processes refused to stop. They may need admin rights."));
    }
    Ok(left == 0)
}

/// How the polite request went.
#[allow(dead_code)] // Not every platform can refuse.
enum Asked {
    All,
    /// Those with a window. The others leave together with them.
    Only(Vec<u32>),
    NoWindow,
    Refused,
}

/// The same thing as choosing Quit from the menu, so the app can still ask "save changes?".
/// Goes by pid and needs no Automation permission, unlike `tell application ... to quit`.
#[cfg(target_os = "macos")]
fn ask_to_quit(_: &Target, all: &[&Target]) -> Asked {
    // Policy 2 means "no user interface": helpers, which leave together with their app.
    const SCRIPT: &str = "ObjC.import('AppKit'); function run(pids) { let seen = 0, asked = []; for (const pid of pids) { \
        const app = $.NSRunningApplication.runningApplicationWithProcessIdentifier(+pid); \
        if (app.isNil() || app.activationPolicy === 2) continue; seen++; if (app.terminate) asked.push(pid); } \
        return seen === 0 ? 'none' : asked.join(' '); }";
    let pids: Vec<String> = all.iter().map(|t| t.pid.to_string()).collect();
    let mut args = vec!["-l", "JavaScript", "-e", SCRIPT];
    args.extend(pids.iter().map(String::as_str));
    match crate::collect::run("/usr/bin/osascript", &args).unwrap_or_default().trim() {
        "none" => Asked::NoWindow,
        "" => Asked::Refused,
        pids => Asked::Only(pids.split(' ').filter_map(|p| p.parse().ok()).collect()),
    }
}

/// Without /F, taskkill sends the same message as clicking the X.
#[cfg(windows)]
fn ask_to_quit(_: &Target, all: &[&Target]) -> Asked {
    // It fails for the processes without a window.
    let asked: Vec<u32> = all.iter().filter(|t| signal(t, false)).map(|t| t.pid).collect();
    if asked.is_empty() { Asked::NoWindow } else { Asked::Only(asked) }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn ask_to_quit(main: &Target, _: &[&Target]) -> Asked {
    if signal(main, false) { Asked::All } else { Asked::NoWindow }
}

#[cfg(unix)]
fn signal(t: &Target, force: bool) -> bool {
    let Some(pid) = i32::try_from(t.pid).ok().filter(|p| *p > 1) else { return false };
    // SAFETY: kill has no memory effects, and pid is a positive number that is not init.
    unsafe { libc::kill(pid, if force { libc::SIGKILL } else { libc::SIGTERM }) == 0 }
}

#[cfg(not(unix))]
fn signal(t: &Target, force: bool) -> bool {
    let pid = t.pid.to_string();
    if force { succeeds("taskkill", &["/F", "/PID", &pid]) } else { succeeds("taskkill", &["/PID", &pid]) }
}

fn lower_priority(all: &[Target], st: &Style) {
    let pids: Vec<String> = still_running(all).iter().map(|t| t.pid.to_string()).collect();
    if pids.is_empty() {
        return good(st, "It already finished.");
    }
    // One by one, because a helper that just ended would fail the whole call.
    if !pids.iter().any(|pid| succeeds("renice", &["-n", "10", "-p", pid])) {
        return bad(st, "Your system didn't allow that. Nothing was changed.");
    }
    good(st, "Done. Everything else goes first now.");
}

fn clear_caches(caches: &[Cache], st: &Style) -> Result<bool> {
    let mut changed = false;
    for c in caches {
        // The folder is looked up in the allowlist again. The path in the snapshot is only for display.
        let Some(dir) = fix::cache_dir(&c.id) else { continue };
        let at_least = if c.partial { "at least " } else { "" };
        println!(
            "\n    {}  {}",
            st.bold(Color::Cream, format!("{}, {at_least}{}", fix::cache_label(&c.id), fmt::disk(c.bytes))),
            st.dim(dir.display().to_string())
        );
        if !confirm("Clear it?", st) {
            continue;
        }
        let before = crate::collect::free_space(&dir);
        let failed = empty_folder(&dir);
        let freed = crate::collect::free_space(&dir).saturating_sub(before);
        changed = true;
        let amount = if freed > 0 { format!("Freed {}.", fmt::disk(freed)) } else { "Cleared.".into() };
        good(st, amount);
        if failed > 0 {
            bad(st, format!("{failed} files were in use and stayed."));
        }
    }
    Ok(changed)
}

/// Deletes what is inside `dir`, but not `dir` itself. Returns how many entries could not be deleted.
fn empty_folder(dir: &Path) -> usize {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .filter(|e| {
            // file_type does not follow links, and remove_dir_all never deletes through one.
            let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
            let result = if is_dir { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) };
            result.is_err()
        })
        .count()
}

fn disable_startup(items: &[StartupItem], st: &Style) -> Result<bool> {
    println!();
    for (i, item) in items.iter().enumerate() {
        let detail = if item.source == item.name { "" } else { &item.source };
        println!("    {}  {}  {}", st.bold(Color::Marmalade, format!("{:>2}", i + 1)), item.name, st.dim(detail));
    }
    print!("\n  {} ", st.bold(Color::Cream, "Numbers to turn off, like 1 4 7 (Enter for none):"));
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    let picked: Vec<&StartupItem> = parse_numbers(&answer, items.len()).into_iter().map(|i| &items[i]).collect();
    if picked.is_empty() {
        return Ok(false);
    }
    let names: Vec<String> = picked.iter().map(|i| i.name.clone()).collect();
    if !confirm(&format!("Turn off {}?", fmt::list(&names)), st) {
        return Ok(false);
    }
    let mut worked = false;
    for item in picked {
        match turn_off(item) {
            Some(undo) => {
                worked = true;
                good(st, format!("{} won't start by itself anymore. Undo with: {undo}", item.name));
            }
            None => bad(st, format!("Could not turn off {}.", item.name)),
        }
    }
    if worked {
        println!("  {}", st.dim("You will notice it the next time you log in."));
    }
    Ok(false)
}

/// Turns 1-based numbers into unique indexes and ignores everything else.
fn parse_numbers(text: &str, len: usize) -> Vec<usize> {
    let mut picked: Vec<usize> = vec![];
    for n in text.split(|c: char| !c.is_ascii_digit()).filter_map(|w| w.parse::<usize>().ok()) {
        if (1..=len).contains(&n) && !picked.contains(&(n - 1)) {
            picked.push(n - 1);
        }
    }
    picked
}

/// Disables one startup item without deleting anything. Returns the command that brings it back.
fn turn_off(item: &StartupItem) -> Option<String> {
    match item.kind {
        #[cfg(unix)]
        StartupKind::LaunchAgent => {
            // SAFETY: getuid cannot fail.
            let service = format!("gui/{}/{}", unsafe { libc::getuid() }, item.source);
            succeeds("/bin/launchctl", &["disable", &service]).then(|| format!("launchctl enable {service}"))
        }
        StartupKind::SystemdUser => {
            succeeds("systemctl", &["--user", "disable", &item.source]).then(|| format!("systemctl --user enable {}", item.source))
        }
        StartupKind::Autostart => {
            // The desktop standard: Hidden=true means "as if this file did not exist".
            let text = std::fs::read_to_string(&item.source).ok()?;
            std::fs::write(&item.source, hide_entry(&text)?).ok()?;
            Some(format!("remove the line Hidden=true from {}", item.source))
        }
        #[cfg(windows)]
        StartupKind::Registry | StartupKind::StartupFolder => {
            // The same switch as in Task Manager, so it can be turned on again there.
            let folder = item.kind == StartupKind::StartupFolder;
            let key = format!(r"HKCU\{}\{}", crate::collect::STARTUP_APPROVED, if folder { "StartupFolder" } else { "Run" });
            let name = if folder { Path::new(&item.source).file_name()?.to_str()? } else { &item.name };
            succeeds("reg", &["add", &key, "/v", name, "/t", "REG_BINARY", "/d", "030000000000000000000000", "/f"])
                .then(|| "Task Manager > Startup apps".into())
        }
        _ => None,
    }
}

fn hide_entry(text: &str) -> Option<String> {
    let (head, rest) = text.split_once("[Desktop Entry]")?;
    let rest: Vec<&str> = rest.lines().filter(|l| !l.trim_start().starts_with("Hidden=")).collect();
    Some(format!("{head}[Desktop Entry]\nHidden=true{}\n", rest.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_forgiving() {
        assert_eq!(parse_numbers("1, 3 3 99 0 x", 4), [0, 2]);
        assert!(parse_numbers("\n", 4).is_empty());
    }

    #[test]
    fn hiding_an_entry_keeps_the_rest() {
        let hidden = hide_entry("# hi\n[Desktop Entry]\nName=A\nHidden=false\n[Desktop Action x]\nName=B\n").unwrap();
        assert_eq!(hidden, "# hi\n[Desktop Entry]\nHidden=true\nName=A\n[Desktop Action x]\nName=B\n");
    }

    #[test]
    fn emptying_a_folder_never_follows_links() {
        let root = std::env::temp_dir().join(format!("whyslow-test-{}", std::process::id()));
        let (cache, precious) = (root.join("cache"), root.join("precious"));
        std::fs::create_dir_all(cache.join("deep/er")).unwrap();
        std::fs::create_dir_all(&precious).unwrap();
        std::fs::write(precious.join("thesis.txt"), "42").unwrap();
        std::fs::write(cache.join("deep/er/file"), "x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&precious, cache.join("link")).unwrap();
        assert_eq!(empty_folder(&cache), 0);
        assert!(cache.is_dir() && std::fs::read_dir(&cache).unwrap().next().is_none());
        assert_eq!(std::fs::read_to_string(precious.join("thesis.txt")).unwrap(), "42");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Uses an entry of its own that starts nothing, and removes every trace of it.
    #[cfg(windows)]
    #[test]
    fn startup_apps_can_be_turned_off() {
        let run = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        let approved = format!(r"HKCU\{}\Run", crate::collect::STARTUP_APPROVED);
        let name = format!("whyslow test {}", std::process::id());
        assert!(succeeds("reg", &["add", run, "/v", &name, "/d", "whyslow-test", "/f"]));
        let find = || crate::collect::startup().into_iter().find(|i| i.name == name);
        let undo = find().as_ref().and_then(turn_off);
        let left = find();
        for key in [run, &approved] {
            assert!(succeeds("reg", &["delete", key, "/v", &name, "/f"]));
        }
        assert!(undo.is_some() && left.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn a_recycled_pid_is_left_alone() {
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        let started = crate::collect::now();
        let real = Target { pid: child.id(), name: "sleep".into(), started };
        let recycled = Target { started: started - 500, ..real.clone() };
        assert_eq!(still_running(std::slice::from_ref(&real)).len(), 1);
        assert!(still_running(&[recycled]).is_empty());
        assert!(signal(&real, false));
        child.wait().unwrap();
        assert!(still_running(&[real]).is_empty());
        assert!(!signal(&Target { pid: 1, name: "init".into(), started: 0 }, true));
    }
}
