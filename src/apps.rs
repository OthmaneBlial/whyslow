//! Turns raw processes into the apps a person would recognise.

use crate::snapshot::{Proc, Snapshot};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Browser,
    /// Containers and virtual machines.
    Vm,
    Indexer,
    Antivirus,
    Backup,
    Sync,
    Photos,
    Updater,
    Build,
    LanguageServer,
    Compositor,
    Logger,
    Other,
}

/// Display name, kind, and lowercase executable names. A trailing `*` matches any ending.
/// The first match wins, so specific names come before broad ones.
const KNOWN: &[(&str, Kind, &[&str])] = {
    use Kind::*;
    &[
        ("Edge WebView2", Other, &["msedgewebview2"]),
        ("Chrome", Browser, &["google chrome*", "google-chrome*", "chrome", "chrome_crashpad*"]),
        ("Chromium", Browser, &["chromium*"]),
        ("Edge", Browser, &["msedge*", "microsoft edge*", "microsoft-edge*"]),
        ("Brave", Browser, &["brave*"]),
        ("Vivaldi", Browser, &["vivaldi*"]),
        ("Opera", Browser, &["opera*"]),
        ("Arc", Browser, &["arc", "arc helper*"]),
        ("Zen", Browser, &["zen", "zen-bin", "zen browser"]),
        ("LibreWolf", Browser, &["librewolf*"]),
        ("Safari", Browser, &["safari", "com.apple.webkit.*", "com.apple.safari.*"]),
        (
            "Firefox",
            Browser,
            &[
                "firefox*",
                "web content",
                "isolated web co*",
                "isolated servic*",
                "webextensions",
                "privileged cont*",
                "rdd process",
                "socket process",
            ],
        ),
        ("OrbStack", Vm, &["orbstack*"]),
        ("Podman", Vm, &["podman*", "gvproxy", "krunkit"]),
        ("Docker", Vm, &["docker*", "com.docker.*", "containerd*"]),
        ("WSL", Vm, &["vmmem*", "wslservice", "wslhost"]),
        ("Parallels", Vm, &["prl_vm_app", "prl_client_app", "parallels desktop"]),
        ("VMware", Vm, &["vmware-vmx*", "vmware fusion"]),
        ("VirtualBox", Vm, &["virtualboxvm", "vboxheadless", "virtualbox"]),
        ("Colima", Vm, &["colima", "limactl", "lima-guestagent"]),
        // How Linux cuts off qemu-system-x86_64, which would also fit the next line
        ("a virtual machine", Vm, &["qemu-system-x86"]),
        ("Android emulator", Vm, &["qemu-system-x86_64-headless", "emulator", "emulator64*"]),
        ("a virtual machine", Vm, &["com.apple.virtualization.virtualmachine", "qemu-system-*", "utm", "firecracker"]),
        ("Spotlight", Indexer, &["mds", "mds_stores", "mdworker*", "mdbulkimport", "corespotlightd", "spotlightknowledged*"]),
        ("GNOME file search", Indexer, &["tracker-miner*", "tracker-extract*", "localsearch*"]),
        ("KDE file search", Indexer, &["baloo_file*", "baloorunner"]),
        ("Windows Search", Indexer, &["searchindexer", "searchprotocolhost", "searchfilterhost"]),
        ("the locate database", Indexer, &["updatedb*", "locate.updatedb"]),
        ("Microsoft Defender", Antivirus, &["msmpeng", "mpdefendercoreservice", "mssense", "nissrv", "wdavdaemon*", "microsoft defender*"]),
        ("XProtect", Antivirus, &["xprotect*"]),
        ("macOS app checks", Antivirus, &["syspolicyd", "amfid"]),
        ("ClamAV", Antivirus, &["clamd", "clamscan", "clamdscan", "freshclam", "clamonacc"]),
        ("CrowdStrike Falcon", Antivirus, &["falcon-sensor*", "falcond", "csfalcon*", "com.crowdstrike*"]),
        ("SentinelOne", Antivirus, &["sentineld*", "sentinelagent*", "sentinelone*", "s1-agent"]),
        ("Malwarebytes", Antivirus, &["mbam*", "rtprotectiondaemon", "malwarebytes*"]),
        ("Sophos", Antivirus, &["sophos*", "savscan*", "sav-*"]),
        ("ESET", Antivirus, &["ekrn", "esets*", "eset*"]),
        ("Bitdefender", Antivirus, &["vsserv", "bdservicehost", "bdldaemon", "bitdefender*"]),
        ("Avast", Antivirus, &["avast*", "aswidsagent"]),
        ("Norton", Antivirus, &["nortonsecurity*", "norton*"]),
        ("McAfee", Antivirus, &["mcafee*", "mcshield", "masvc"]),
        ("Time Machine", Backup, &["backupd*"]),
        ("Backblaze", Backup, &["bztransmit*", "bzserv", "bzfilelist*", "backblaze*"]),
        ("Arq", Backup, &["arqagent", "arq"]),
        ("a backup tool", Backup, &["restic", "borg", "duplicity", "duplicati*", "kopia", "rdiff-backup", "timeshift*", "deja-dup*"]),
        ("rsync", Backup, &["rsync"]),
        ("iCloud", Sync, &["bird", "cloudd", "fileproviderd"]),
        ("Dropbox", Sync, &["dropbox*"]),
        ("OneDrive", Sync, &["onedrive*"]),
        ("Google Drive", Sync, &["google drive*", "googledrivefs"]),
        ("Nextcloud", Sync, &["nextcloud*"]),
        ("Syncthing", Sync, &["syncthing*"]),
        ("MEGA", Sync, &["megasync*"]),
        ("Photos analysis", Photos, &["photoanalysisd", "mediaanalysisd*", "photolibraryd"]),
        ("Windows Update", Updater, &["tiworker", "trustedinstaller", "wuauclt", "usoclient", "mousocoreworker"]),
        (
            "macOS software update",
            Updater,
            &["softwareupdated", "softwareupdate*", "com.apple.mobilesoftwareupdate*", "installd", "system_installd"],
        ),
        (
            "the package manager",
            Updater,
            &["apt", "apt-get", "aptd", "dpkg", "unattended-upgr*", "packagekitd", "dnf*", "yum", "pacman", "zypper", "snapd", "fwupd"],
        ),
        (
            "a code build",
            Build,
            &[
                "cargo",
                "rustc",
                "clang*",
                "cc1*",
                "gcc*",
                "g++*",
                "ld",
                "ld.lld",
                "ld64*",
                "lld*",
                "mold",
                "make",
                "gmake",
                "ninja",
                "cmake",
                "swift-frontend",
                "swift-build",
                "xcodebuild",
                "swbbuildservice",
                "xcbbuildservice",
                "ibtoold",
                "actool",
                "gradle*",
                "kotlinc*",
                "javac",
                "tsc",
                "esbuild",
                "webpack",
                "turbo",
                "turbopack",
                "msbuild",
                "cl",
                "bazel*",
                "buck2",
                "sccache",
                "ccache",
                "zig",
                "ghc*",
                "go",
            ],
        ),
        (
            "code intelligence",
            LanguageServer,
            &[
                "rust-analyzer*",
                "gopls",
                "clangd*",
                "sourcekit-lsp",
                "sourcekitservice*",
                "com.apple.dt.skagent",
                "pyright*",
                "pylance*",
                "omnisharp*",
                "lua-language-server",
                "zls",
                "typescript-language-server",
                "tsserver",
                "jdtls",
                "copilot-agent*",
                "copilot-language-server*",
            ],
        ),
        (
            "Windows itself",
            Other,
            &[
                "svchost",
                "system",
                "registry",
                "smss",
                "csrss",
                "wininit",
                "winlogon",
                "services",
                "lsass",
                "fontdrvhost",
                "sihost",
                "taskhostw",
                "audiodg",
                "runtimebroker",
            ],
        ),
        ("compressed memory", Other, &["memcompression", "memory compression"]),
        ("the system log", Logger, &["syslogd", "logd", "systemd-journald", "rsyslogd", "syslog-ng"]),
        (
            "the window manager",
            Compositor,
            &[
                "windowserver",
                "gnome-shell",
                "kwin_wayland",
                "kwin_x11",
                "plasmashell",
                "xorg",
                "xwayland",
                "dwm",
                "mutter*",
                "hyprland",
                "sway",
                "cinnamon",
            ],
        ),
    ]
};

/// Friendlier names for bundles and binaries that are not in `KNOWN`.
const RENAMED: &[(&str, &str)] = &[
    ("code", "VS Code"),
    ("visual studio code", "VS Code"),
    ("code - insiders", "VS Code Insiders"),
    ("microsoft teams", "Teams"),
    ("ms-teams", "Teams"),
    ("msteams", "Teams"),
    ("teams", "Teams"),
    ("slack", "Slack"),
    ("discord", "Discord"),
    ("spotify", "Spotify"),
    ("zoom.us", "Zoom"),
    ("zoom", "Zoom"),
    ("cursor", "Cursor"),
    ("notion", "Notion"),
    ("figma", "Figma"),
    ("obsidian", "Obsidian"),
    ("signal-desktop", "Signal"),
    ("explorer", "Windows Explorer"),
    ("claude", "Claude"),
];

const INTERPRETERS: &[&str] =
    &["node", "python", "python3", "ruby", "java", "deno", "bun", "php", "perl", "electron", "bash", "sh", "dash", "zsh", "fish"];

fn known(name: &str) -> Option<(&'static str, Kind)> {
    KNOWN.iter().find(|(_, _, names)| names.iter().any(|p| matches(p, name))).map(|(app, kind, _)| (*app, *kind))
}

fn matches(pattern: &str, name: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => name.starts_with(prefix) || cut_off(prefix, name),
        None => pattern == name || cut_off(pattern, name),
    }
}

/// Linux keeps only the first 15 characters of a process name.
pub fn cut_off(full: &str, name: &str) -> bool {
    name.len() == 15 && full.starts_with(name)
}

fn normal(name: &str) -> String {
    let lower = name.trim_start_matches('-').to_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

pub fn is_interpreter(name: &str) -> bool {
    let n = normal(name);
    INTERPRETERS.contains(&n.as_str()) || n.strip_prefix("python3.").is_some_and(|v| v.chars().all(|c| c.is_ascii_digit()))
}

/// The app name for one process, from its executable and, for interpreters, the script it runs.
pub fn app_name(name: &str, exe: &str, script: Option<&str>) -> String {
    // The path has the full name, if we may read it.
    let name = exe.rsplit('/').next().filter(|full| cut_off(full, name)).unwrap_or(name);
    let file = normal(name);
    if let Some((app, _)) = known(&file) {
        return app.to_string();
    }
    if exe.contains("/CoreSimulator/") {
        return "iOS Simulator".into();
    }
    if is_interpreter(&file) {
        let runtime = if file.starts_with("python") { "Python" } else { &file };
        return match script {
            Some(s) => known(&normal(s)).map_or_else(|| format!("{s} ({runtime})"), |(app, _)| app.to_string()),
            None => runtime.to_string(),
        };
    }
    if let Some(bundle) = bundle_name(exe) {
        return known(&normal(bundle)).map_or_else(|| rename(bundle), |(app, _)| app.to_string());
    }
    rename(name.trim_start_matches('-').strip_suffix(".exe").unwrap_or(name.trim_start_matches('-')))
}

/// "/Applications/Slack.app/Contents/.../Slack Helper.app/..." is part of "Slack".
pub fn bundle_name(exe: &str) -> Option<&str> {
    exe.split('/').find_map(|part| part.strip_suffix(".app"))
}

fn rename(name: &str) -> String {
    let n = normal(name);
    RENAMED.iter().find(|(from, _)| *from == n).map_or_else(|| name.to_string(), |(_, to)| to.to_string())
}

/// Name of the script an interpreter is running: `node node_modules/vite/bin/vite.js` is "vite".
pub fn script_name(args: &[String]) -> Option<String> {
    let mut args = args.iter().skip(1);
    let script = loop {
        let arg = args.next()?;
        match arg.as_str() {
            "-m" | "-jar" => break args.next()?,
            // What follows is code, like in `bash -lc "..."` or `perl -ne "..."`, and may contain anything.
            "--eval" | "-p" => return None,
            a if a.starts_with('-') && !a.starts_with("--") && (a.contains('c') || a.ends_with('e')) => return None,
            a if a.starts_with('-') => continue,
            _ => break arg,
        }
    };
    let path = script.replace('\\', "/");
    if let Some((_, package)) = path.rsplit_once("node_modules/") {
        let mut parts = package.split('/').filter(|p| !matches!(*p, ".bin" | ".."));
        let first = parts.next()?;
        let name = if first.starts_with('@') { parts.next().unwrap_or(first) } else { first };
        return Some(name.to_string());
    }
    let mut parts = path.rsplit('/').filter(|p| !matches!(*p, "" | "." | ".."));
    let file = parts.next()?;
    let stem = match file.rsplit_once('.') {
        Some((s, "js" | "mjs" | "cjs" | "ts" | "py" | "rb" | "jar" | "php" | "pl")) if !s.is_empty() => s,
        _ => file,
    };
    if matches!(stem, "index" | "main" | "cli" | "server" | "app" | "__main__" | "run" | "start" | "dev")
        && let Some(dir) = parts.find(|p| {
            let version = p.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'v'));
            !version && !matches!(*p, "dist" | "bin" | "src" | "lib" | "build" | "scripts" | "current" | "latest")
        })
    {
        return Some(dir.to_string());
    }
    Some(stem.to_string())
}

/// All processes of one app, added up.
#[derive(Debug, Clone)]
pub struct App<'a> {
    pub name: &'a str,
    pub kind: Kind,
    pub procs: Vec<&'a Proc>,
    pub mem: u64,
    pub cpu: f32,
    pub disk: f64,
    /// Processes that draw web pages, roughly one per tab, window or extension.
    pub renderers: usize,
    /// Every process belongs to the current user.
    pub mine: bool,
}

impl<'a> App<'a> {
    /// The process to ask when the app should quit: the one whose parent is outside the app.
    pub fn main(&self) -> &'a Proc {
        let inside = |pid| self.procs.iter().any(|p| p.pid == pid);
        let roots = self.procs.iter().filter(|p| !inside(p.ppid));
        roots.max_by_key(|p| (!is_renderer(p), p.age_s, p.mem)).unwrap_or(&self.procs[0])
    }
    /// Uses its own copy of Chromium without being a browser: Slack, VS Code, Discord...
    pub fn is_electron(&self) -> bool {
        // Apps that show web pages with the system's own WebKit are lighter, and no copies of anything.
        self.kind == Kind::Other && self.procs.iter().any(|p| p.name.to_lowercase().ends_with("renderer)"))
    }
}

/// The same from the arguments, for browsers that give every process the same name.
#[cfg_attr(not(any(target_os = "linux", target_os = "macos", windows)), allow(dead_code))]
pub(crate) fn is_tab(args: &[String]) -> bool {
    // On Linux, Chrome's processes replace their arguments with one long string.
    let has = |word: &str| args.iter().flat_map(|a| a.split(' ')).any(|w| w == word);
    // Chrome also draws its own toolbar and menus with a renderer. The other flag is Firefox's.
    (has("--type=renderer") && !has("--top-chrome-webui")) || has("-isForBrowser")
}

pub fn is_renderer(p: &Proc) -> bool {
    let n = p.name.to_lowercase();
    // "Google Chrome Helper (Renderer)", or "(Aperitif Renderer)" since version 159.
    n.ends_with("renderer)") || n.contains("webcontent") || n == "web content" || n.starts_with("isolated web co")
}

/// Groups processes by app, biggest memory first.
pub fn group(snap: &Snapshot) -> Vec<App<'_>> {
    let mut apps: Vec<App> = Vec::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    for p in snap.processes.iter().filter(|p| p.state != crate::snapshot::State::Zombie) {
        let i = *index.entry(p.app.as_str()).or_insert_with(|| {
            apps.push(App { name: &p.app, kind: kind_of(&p.app), procs: vec![], mem: 0, cpu: 0.0, disk: 0.0, renderers: 0, mine: true });
            apps.len() - 1
        });
        let app = &mut apps[i];
        app.mem += p.mem;
        app.cpu += p.cpu;
        app.disk += p.read + p.write;
        app.renderers += usize::from(is_renderer(p));
        app.mine &= p.mine;
        app.procs.push(p);
    }
    apps.sort_by_key(|a| std::cmp::Reverse(a.mem));
    apps
}

pub fn kind_of(app: &str) -> Kind {
    KNOWN.iter().find(|(name, ..)| *name == app).map_or(Kind::Other, |(_, kind, _)| *kind)
}

/// Public product names that say nothing about the person using the computer.
pub fn is_public_name(app: &str) -> bool {
    KNOWN.iter().any(|(name, ..)| *name == app) || RENAMED.iter().any(|(_, name)| *name == app) || app == "iOS Simulator"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_may_rename_its_helpers() {
        let named = |name: &str| is_renderer(&Proc { name: name.into(), ..Default::default() });
        assert!(named("Google Chrome Helper (Renderer)") && named("Google Chrome Helper (Aperitif Renderer)"));
        assert!(!named("Google Chrome Helper (Aperitif)") && !named("Google Chrome Helper (GPU)"));
    }

    #[test]
    fn tabs_are_recognised() {
        let tab = |args: &str| is_tab(&[args.to_string()]);
        assert!(tab("/opt/google/chrome/chrome --type=renderer --crashpad-handler-pid=2701 --lang=en-US"));
        assert!(!tab("/opt/google/chrome/chrome --type=renderer --top-chrome-webui --crashpad-handler-pid=2701"));
        assert!(!tab("/opt/google/chrome/chrome --type=gpu-process --crashpad-handler-pid=2701"));
        assert!(is_tab(&["/usr/share/code/code".into(), "--type=renderer".into()]));
        assert!(tab("/usr/lib/firefox/firefox -contentproc -isForBrowser -prefsHandle 0:36 1 tab"));
        assert!(!tab("/usr/lib/firefox/firefox -contentproc -parentBuildID 2026 2 rdd"));
    }

    #[test]
    fn helpers_join_their_app() {
        let helper = "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Helpers/Google Chrome Helper (Renderer).app/Contents/MacOS/Google Chrome Helper (Renderer)";
        assert_eq!(app_name("Google Chrome Helper (Renderer)", helper, None), "Chrome");
        let slack = "/Applications/Slack.app/Contents/Frameworks/Slack Helper.app/Contents/MacOS/Slack Helper";
        assert_eq!(app_name("Slack Helper", slack, None), "Slack");
        assert_eq!(app_name("chrome.exe", r"C:\Program Files\Google\Chrome\Application\chrome.exe", None), "Chrome");
        assert_eq!(app_name("Isolated Web Co", "/usr/lib/firefox/firefox", None), "Firefox");
        assert_eq!(app_name("msedgewebview2.exe", "", None), "Edge WebView2");
        assert_eq!(app_name("qemu-system-x86", "", None), "a virtual machine");
        let android = "/home/me/Android/Sdk/emulator/qemu/linux-x86_64/qemu-system-x86_64-headless";
        assert_eq!(app_name("qemu-system-x86", android, None), "Android emulator");
        assert_eq!(app_name("telegram-deskto", "/usr/bin/telegram-desktop", None), "telegram-desktop");
        assert_eq!(app_name("svchost.exe", r"C:\Windows\System32\svchost.exe", None), "Windows itself");
        assert_eq!(app_name("-zsh", "-zsh", None), "zsh");
    }

    #[test]
    fn compilers_inside_xcode_count_as_a_build() {
        let clang = "/Applications/Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/bin/clang";
        assert_eq!(app_name("clang", clang, None), "a code build");
        assert_eq!(kind_of("a code build"), Kind::Build);
    }

    #[test]
    fn scripts_get_a_useful_name() {
        let s = |a: &[&str]| script_name(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(s(&["node", "/x/node_modules/.bin/vite", "--port", "1"]).as_deref(), Some("vite"));
        assert_eq!(s(&["node", "--inspect", "/x/node_modules/@scope/tool/cli.js"]).as_deref(), Some("tool"));
        assert_eq!(s(&["python3", "-m", "http.server"]).as_deref(), Some("http.server"));
        assert_eq!(s(&["python3", "/home/me/bot/main.py"]).as_deref(), Some("bot"));
        assert_eq!(s(&["node", "/srv/shop/scripts/start.js"]).as_deref(), Some("shop"));
        assert_eq!(s(&["node", ".."]), None);
        assert_eq!(s(&["node", "/x/node_modules/.bin/../vite/bin/vite.js"]).as_deref(), Some("vite"));
        assert_eq!(s(&["node", "/x/cache/notes/1.0.169/start.mjs"]).as_deref(), Some("notes"));
        assert_eq!(s(&["node", "-e", "secret()"]), None);
        assert_eq!(s(&["bash", "/home/me/bin/sync.sh"]).as_deref(), Some("sync.sh"));
        for code in [["bash", "-lc", "curl secret"], ["perl", "-ne", "secret"], ["java", "-cp", "/me/secret.jar"], ["sh", "-ce", "secret"]]
        {
            assert_eq!(s(&code), None, "{code:?}");
        }
        assert_eq!(s(&["node"]), None);
        assert!(is_interpreter("python3.12") && !is_interpreter("pythonista"));
    }
}
