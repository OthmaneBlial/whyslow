//! What a fix is, and what whyslow refuses to touch.
//!
//! Building a `Fix` never changes anything. Running one lives in `act.rs` and always asks first.

use crate::apps::{self, App, Kind};
use crate::fmt;
use crate::snapshot::*;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
pub struct Fix {
    /// Button text: "Quit Chrome".
    pub label: String,
    /// What the person gets out of it: "frees about 6.2 GB".
    pub effect: String,
    #[serde(flatten)]
    pub action: Action,
    /// How to do it by hand, or what else helps.
    pub steps: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum Action {
    /// Ask the app to quit. Forcing it needs a second confirmation.
    Quit {
        app: String,
        main: Target,
        all: Vec<Target>,
    },
    /// Let everything else go first.
    LowerPriority {
        app: String,
        all: Vec<Target>,
    },
    ClearCaches {
        caches: Vec<Cache>,
    },
    DisableStartup {
        items: Vec<StartupItem>,
    },
    /// One fixed, reversible system command that needs no admin rights.
    Command {
        run: Vec<String>,
        undo: String,
    },
    /// Only instructions: whyslow will not do this one for you.
    Guide,
}

/// A process identified well enough to never hit a recycled pid.
#[derive(Debug, Clone, Serialize)]
pub struct Target {
    pub pid: u32,
    pub name: String,
    /// Unix seconds, give or take a couple.
    pub started: u64,
}

impl Fix {
    pub fn guide(label: impl Into<String>, effect: impl Into<String>, steps: &[&str]) -> Fix {
        Fix { label: label.into(), effect: effect.into(), action: Action::Guide, steps: steps.iter().map(|s| s.to_string()).collect() }
    }
    pub fn is_automatic(&self) -> bool {
        !matches!(self.action, Action::Guide)
    }
}

/// Never quit, kill or slow these down, whatever the numbers say.
const PROTECTED: &[&str] = &[
    "launchd",
    "loginwindow",
    "windowserver",
    "finder",
    "dock",
    "systemuiserver",
    "controlcenter",
    "coreaudiod",
    "cfprefsd",
    "init",
    "systemd",
    "systemd-journald",
    "systemd-logind",
    "systemd-udevd",
    "systemd-resolved",
    "dbus-daemon",
    "dbus-broker",
    "networkmanager",
    "wpa_supplicant",
    "pipewire",
    "wireplumber",
    "pulseaudio",
    "polkitd",
    "login",
    "gdm",
    "gdm3",
    "sddm",
    "lightdm",
    "gnome-session-binary",
    "gnome-session-service",
    "ksmserver",
    "cinnamon-session",
    "mate-session",
    "marco",
    "xfce4-session",
    "xfwm4",
    "xfce4-panel",
    "lxqt-session",
    "startplasma-wayland",
    "startplasma-x11",
    "plasma_session",
    "kded5",
    "kded6",
    "cosmic-session",
    "cosmic-comp",
    "i3",
    "bspwm",
    "openbox",
    "fluxbox",
    "awesome",
    "qtile",
    "xmonad",
    "labwc",
    "niri",
    "river",
    "weston",
    "seatd",
    "gnome-keyring-daemon",
    "xdg-desktop-portal",
    "ibus-daemon",
    "fcitx5",
    "ssh-agent",
    "gpg-agent",
    "sshd",
    "system",
    "registry",
    "smss",
    "csrss",
    "wininit",
    "winlogon",
    "services",
    "lsass",
    "svchost",
    "fontdrvhost",
    "explorer",
    "sihost",
    "taskhostw",
    "ctfmon",
    "audiodg",
    "runtimebroker",
];

/// Terminals and shells. `host_apps` finds the one we run in, but not through tmux, and quitting
/// "zsh" would end every shell at once.
const TERMINALS: &[&str] = &[
    "terminal",
    "iterm2",
    "ghostty",
    "kitty",
    "alacritty",
    "wezterm-gui",
    "warp",
    "warp-terminal",
    "windowsterminal",
    "openconsole",
    "conhost",
    "gnome-terminal-server",
    "kgx",
    "ptyxis",
    "ptyxis-agent",
    "konsole",
    "xfce4-terminal",
    "tilix",
    "terminator",
    "foot",
    "xterm",
    "tmux",
    "tmux: server",
    "screen",
    "zellij",
    "mosh-server",
    "sh",
    "bash",
    "dash",
    "zsh",
    "fish",
    "nu",
    "pwsh",
    "powershell",
    "cmd",
];

/// True when quitting this app could hurt the system, the session, or the terminal we run in.
pub fn is_protected(app: &App, host_apps: &[String]) -> bool {
    let system_path = |p: &Proc| {
        let e = &p.exe;
        (e.starts_with("/System/") && !e.starts_with("/System/Applications/"))
            || ["/usr/libexec/", "/usr/sbin/", "/sbin/"].iter().any(|d| e.starts_with(d))
            || e.to_lowercase().contains(r":\windows\")
    };
    !app.mine
        || matches!(app.kind, Kind::Compositor | Kind::Indexer | Kind::Antivirus | Kind::Updater | Kind::Photos)
        || host_apps.iter().any(|h| h == app.name)
        || app.procs.iter().any(|p| {
            let n = p.name.to_lowercase();
            let n = n.strip_suffix(".exe").unwrap_or(&n);
            let listed = PROTECTED.iter().chain(TERMINALS).any(|known| *known == n || crate::apps::cut_off(known, n));
            // Safari lives in a system folder, and is still an app like any other.
            p.pid <= 1 || listed || (app.kind != Kind::Browser && system_path(p))
        })
}

pub fn target(p: &Proc, taken_at: u64) -> Target {
    Target { pid: p.pid, name: p.name.clone(), started: taken_at.saturating_sub(p.age_s) }
}

/// Quit the app, or `None` when that would not be safe.
pub fn quit(app: &App, snap: &Snapshot) -> Option<Fix> {
    if is_protected(app, &snap.host_apps) {
        return None;
    }
    let gains = [(app.mem >= 200 * MB).then(|| fmt::mem(app.mem)), (app.cpu >= 50.0).then(|| fmt::cores(app.cpu))];
    let gains: Vec<String> = gains.into_iter().flatten().collect();
    let name = fmt::capital(app.name);
    // Command-line programs, and everything on Linux, can only be told to stop.
    let has_window = match snap.os {
        // Python itself lives in an app, but its scripts have no windows.
        Os::Macos => app.procs.iter().any(|p| p.exe.contains(".app/") && !apps::is_interpreter(&p.name)),
        Os::Windows => true,
        Os::Linux => false,
    };
    let mut steps = vec![match has_window {
        _ if snap.os == Os::Windows => format!("{name} is asked to close its windows, so it can ask you to save first."),
        false => format!("{name} gets a normal stop signal. Save your work in it first."),
        true => format!("{name} gets a normal quit request, so it can ask you to save first."),
    }];
    let roots = app.procs.iter().filter(|p| !app.procs.iter().any(|q| q.pid == p.ppid)).count();
    if !has_window && roots > 1 {
        steps.push(format!("It is running {roots} times. This stops all of them."));
    }
    match app.kind {
        Kind::Browser => steps.push("Your tabs come back with \"Reopen Closed Tabs\" or \"Restore previous session\".".into()),
        Kind::Vm => steps.push("Running containers or virtual machines stop too.".into()),
        _ => {}
    }
    Some(Fix {
        label: format!("Quit {}", app.name),
        effect: if gains.is_empty() { "gives its resources back".into() } else { format!("frees about {}", fmt::list(&gains)) },
        action: Action::Quit {
            app: app.name.to_string(),
            main: target(app.main(), snap.taken_at),
            all: app.procs.iter().map(|p| target(p, snap.taken_at)).collect(),
        },
        steps,
    })
}

pub fn lower_priority(app: &App, snap: &Snapshot) -> Option<Fix> {
    if !app.mine || snap.os == Os::Windows {
        return None;
    }
    Some(Fix {
        label: format!("Lower the priority of {}", app.name),
        effect: "it finishes a little later, everything else feels normal".into(),
        action: Action::LowerPriority { app: app.name.to_string(), all: app.procs.iter().map(|p| target(p, snap.taken_at)).collect() },
        steps: vec!["Uses `renice`. Raising it again needs admin rights, but it only lasts until the program ends.".into()],
    })
}

/// Folders that programs rebuild or download again by themselves. Nothing else is ever deleted.
struct CacheSpec {
    id: &'static str,
    label: &'static str,
    /// Relative to the home folder.
    path: &'static str,
    os: &'static [Os],
}

const MAC: &[Os] = &[Os::Macos];
const LINUX: &[Os] = &[Os::Linux];
const WIN: &[Os] = &[Os::Windows];
const UNIX: &[Os] = &[Os::Macos, Os::Linux];
const ALL: &[Os] = &[Os::Macos, Os::Linux, Os::Windows];

const CACHES: &[CacheSpec] = &[
    CacheSpec { id: "xcode-derived-data", label: "Xcode build files", path: "Library/Developer/Xcode/DerivedData", os: MAC },
    CacheSpec { id: "homebrew-mac", label: "Homebrew downloads", path: "Library/Caches/Homebrew", os: MAC },
    CacheSpec { id: "homebrew-linux", label: "Homebrew downloads", path: ".cache/Homebrew", os: LINUX },
    CacheSpec { id: "npm", label: "npm downloads", path: ".npm/_cacache", os: UNIX },
    CacheSpec { id: "npm-windows", label: "npm downloads", path: "AppData/Local/npm-cache/_cacache", os: WIN },
    CacheSpec { id: "yarn-mac", label: "Yarn downloads", path: "Library/Caches/Yarn", os: MAC },
    CacheSpec { id: "yarn-linux", label: "Yarn downloads", path: ".cache/yarn", os: LINUX },
    CacheSpec { id: "yarn-windows", label: "Yarn downloads", path: "AppData/Local/Yarn/Cache", os: WIN },
    CacheSpec { id: "pip-mac", label: "pip downloads", path: "Library/Caches/pip", os: MAC },
    CacheSpec { id: "pip-linux", label: "pip downloads", path: ".cache/pip", os: LINUX },
    CacheSpec { id: "pip-windows", label: "pip downloads", path: "AppData/Local/pip/Cache", os: WIN },
    CacheSpec { id: "go-build-mac", label: "Go build cache", path: "Library/Caches/go-build", os: MAC },
    CacheSpec { id: "go-build-linux", label: "Go build cache", path: ".cache/go-build", os: LINUX },
    CacheSpec { id: "go-build-windows", label: "Go build cache", path: "AppData/Local/go-build", os: WIN },
    CacheSpec { id: "cocoapods", label: "CocoaPods downloads", path: "Library/Caches/CocoaPods", os: MAC },
    CacheSpec { id: "cargo-registry", label: "Cargo crate downloads", path: ".cargo/registry/cache", os: ALL },
    CacheSpec { id: "thumbnails", label: "image thumbnails", path: ".cache/thumbnails", os: LINUX },
];

pub fn cache_label(id: &str) -> &'static str {
    CACHES.iter().find(|c| c.id == id).map_or("a cache", |c| c.label)
}

/// Where an allowlisted cache lives on this computer. Always computed here, never read from a snapshot.
pub fn cache_dir(id: &str) -> Option<PathBuf> {
    let spec = CACHES.iter().find(|c| c.id == id && c.os.contains(&Os::current()))?;
    let home = crate::collect::home_dir()?;
    let mut dir = home.clone();
    for part in spec.path.split('/') {
        dir.push(part);
        // A link could point at anything, so a cache that is one, or sits behind one, is left alone.
        if dir.symlink_metadata().ok()?.file_type().is_symlink() {
            return None;
        }
    }
    dir.is_dir().then_some(dir)
}

/// Sizes the allowlisted caches in parallel, giving up at the deadline with what it counted so far.
pub fn measure_caches(budget: Duration) -> Vec<Cache> {
    let deadline = Instant::now() + budget;
    let mut caches: Vec<Cache> = std::thread::scope(|s| {
        let jobs: Vec<_> = CACHES
            .iter()
            .filter_map(|c| Some((c.id, cache_dir(c.id)?)))
            .map(|(id, dir)| {
                s.spawn(move || {
                    let (bytes, complete) = folder_size(&dir, deadline);
                    Cache { id: id.into(), path: dir.display().to_string(), bytes, partial: !complete }
                })
            })
            .collect();
        jobs.into_iter().filter_map(|j| j.join().ok()).collect()
    });
    caches.retain(|c| c.bytes > 50_000_000);
    caches.sort_by_key(|c| std::cmp::Reverse(c.bytes));
    caches
}

/// Bytes on disk below `dir`, without following links. The flag is false when time ran out.
pub fn folder_size(dir: &Path, deadline: Instant) -> (u64, bool) {
    let mut todo = vec![dir.to_path_buf()];
    let mut total = 0;
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            // DirEntry::metadata does not follow links.
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                todo.push(entry.path());
            } else {
                total += on_disk(&meta);
            }
        }
        if Instant::now() > deadline {
            return (total, todo.is_empty());
        }
    }
    (total, true)
}

#[cfg(unix)]
fn on_disk(meta: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::blocks(meta) * 512
}
#[cfg(not(unix))]
fn on_disk(meta: &std::fs::Metadata) -> u64 {
    meta.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_ids_are_unique_and_paths_stay_inside_home() {
        for (i, c) in CACHES.iter().enumerate() {
            assert!(CACHES[i + 1..].iter().all(|d| d.id != c.id), "duplicate {}", c.id);
            assert!(!c.path.starts_with('/') && !c.path.contains("..") && c.path.contains('/'), "{}", c.path);
        }
        assert!(cache_dir("../../etc").is_none());
    }
}
