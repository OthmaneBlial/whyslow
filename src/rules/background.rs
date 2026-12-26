//! Services that work behind your back. They share one check and differ only in wording.

use super::{Ctx, Hit, Rule, Severity::*};
use crate::apps::Kind;
use crate::fix::Fix;
use crate::fmt;
use crate::snapshot::*;

pub const RULES: &[Rule] = &[
    Rule {
        id: "indexer-running",
        title: "The system is indexing your files",
        meaning: "Your computer is reading files to make search fast later. It happens after updates, after copying many files, or on a new computer, and it stops by itself.",
        detects: "Spotlight, Windows Search, GNOME Tracker, KDE Baloo or updatedb above thresholds.background_cpu_percent (default 40% of a core) or 30 MB/s of disk traffic.",
        advice: "Leave it plugged in and let it finish. Exclude folders with many small files, such as code projects, from search.",
        roast: "It's alphabetising your mess so you can search for it later.",
        hides: &["cpu-saturated"],
        check: |c| background(c, Kind::Indexer, "is indexing your files", exclude_from_search),
    },
    Rule {
        id: "antivirus-scan",
        title: "A security scan is running",
        meaning: "Security software checks files as they are read. During a full scan, or when you build code or unpack archives, it can cost more than the work itself.",
        detects: "Microsoft Defender, XProtect, ClamAV, CrowdStrike, SentinelOne and other scanners above thresholds.background_cpu_percent or 30 MB/s of disk traffic.",
        advice: "Let the scan finish and schedule it for the night. Never turn protection off to gain speed.",
        roast: "Every file is getting a pat-down. Even the memes.",
        hides: &["cpu-saturated"],
        check: |c| {
            background(c, Kind::Antivirus, "is scanning your files", |_| {
                Fix::guide(
                    "Move the scan to a better time",
                    "keeps you protected without the wait",
                    &[
                        "Let the current scan finish. Don't switch protection off.",
                        "Schedule full scans for a time you're away.",
                        "On a work computer, ask IT about exclusions for build folders.",
                    ],
                )
            })
        },
    },
    Rule {
        id: "backup-running",
        title: "A backup is running",
        meaning: "Your computer is copying files to a backup, which keeps the disk and processor busy. Annoying now, wonderful on the day you need it.",
        detects: "Time Machine, Backblaze, Arq, restic, borg, rsync and others above thresholds.background_cpu_percent or 30 MB/s of disk traffic.",
        advice: "Let it finish. If it always hits you at work, change its schedule.",
        roast: "It's copying everything, including all nine files called final_v2.",
        hides: &["cpu-saturated", "disk-busy"],
        check: |c| {
            background(c, Kind::Backup, "is backing up your files", |c| {
                Fix::guide(
                    "Let it finish, then change the schedule",
                    "backups run while you sleep",
                    &[
                        "Don't cancel it halfway unless you must; it starts over next time.",
                        match c.snap.os {
                            Os::Macos => "System Settings > General > Time Machine > Options: set the frequency to daily.",
                            _ => "Pick a nightly time in the backup app's settings.",
                        },
                    ],
                )
            })
        },
    },
    Rule {
        id: "log-flood",
        title: "Something floods the system log",
        meaning: "A program writes so many messages to the system log that writing them down has become work of its own. That usually means the program fails, tries again, and fails again, all day.",
        detects: "syslogd, logd, journald or rsyslogd above thresholds.background_cpu_percent or 30 MB/s of disk traffic.",
        advice: "Watch the log for a few seconds. The program that repeats itself is the one to update, restart or remove.",
        roast: "One of your programs is keeping a diary, and it's having a very bad day.",
        hides: &[],
        check: |c| {
            background(c, Kind::Logger, "is being flooded with messages", |c| {
                let step = match c.snap.os {
                    Os::Macos => "Open the Console app, press Start, and look for a program that repeats itself.",
                    _ => "Run `journalctl -f` and look for a program that repeats itself.",
                };
                Fix::guide(
                    "Find out who is complaining",
                    "stops the flood at its source",
                    &[step, "Then update, restart or remove that program."],
                )
            })
        },
    },
    Rule {
        id: "cloud-sync",
        title: "Cloud storage is syncing",
        meaning: "A cloud drive is comparing, uploading or downloading files. Thousands of small files, like a code project inside a synced folder, keep it busy for hours.",
        detects: "iCloud, Dropbox, OneDrive, Google Drive, Nextcloud, Syncthing or MEGA above thresholds.background_cpu_percent or 30 MB/s of disk traffic.",
        advice: "Pause syncing from its menu bar or tray icon while you work, and keep code projects out of synced folders.",
        roast: "Your files are flying to another continent so you can open them on this same desk.",
        hides: &["cpu-saturated", "network-hog"],
        check: |c| {
            background(c, Kind::Sync, "is syncing your files", |_| {
                Fix::guide(
                    "Pause syncing for now",
                    "gives the processor and disk back to you",
                    &[
                        "Click its menu bar or tray icon and choose Pause.",
                        "Move code projects and other folders with thousands of files out of the synced folder.",
                    ],
                )
            })
        },
    },
    Rule {
        id: "photo-analysis",
        title: "Your photos are being analysed",
        meaning: "The Photos app is looking for faces, places and objects in your pictures. It happens after importing photos or updating the system, and only takes this long once.",
        detects: "The macOS photo and media analysis services above thresholds.background_cpu_percent.",
        advice: "Leave the computer plugged in overnight and it will be done.",
        roast: "It's going through all your photos. Yes, all of them.",
        hides: &["cpu-saturated"],
        check: |c| {
            background(c, Kind::Photos, "is studying your pictures", |_| {
                Fix::guide(
                    "Let it finish overnight",
                    "it won't come back until you import more photos",
                    &["Leave the computer on, plugged in, with Photos closed."],
                )
            })
        },
    },
    Rule {
        id: "software-update",
        title: "An update is being installed",
        meaning: "The system or a package manager is downloading, unpacking or installing updates in the background.",
        detects: "Windows Update, macOS software update, apt, dnf, pacman, snapd, PackageKit and similar above thresholds.background_cpu_percent or 30 MB/s of disk traffic.",
        advice: "Let it finish and restart when it asks. Interrupting an update can leave the system broken.",
        roast: "An update is installing. It will take 5 minutes for the next 40 minutes.",
        hides: &["cpu-saturated"],
        check: |c| {
            background(c, Kind::Updater, "is installing updates", |_| {
                Fix::guide(
                    "Let the update finish",
                    "then restart once",
                    &["Don't force it to stop: half-installed updates cause real trouble."],
                )
            })
        },
    },
];

fn background(c: &Ctx, kind: Kind, verb: &str, fix: fn(&Ctx) -> Fix) -> Option<Hit> {
    let limit = c.cfg.thresholds.background_cpu_percent;
    let app = c.kind(kind).max_by(|a, b| (a.cpu as f64 + a.disk / 1e6).total_cmp(&(b.cpu as f64 + b.disk / 1e6)))?;
    let busy_disk = app.disk >= 30e6;
    if (app.cpu as f64) < limit && !busy_disk {
        return None;
    }
    let severity = if app.cpu >= 200.0 || app.disk >= 150e6 {
        High
    } else if app.cpu >= 90.0 || busy_disk {
        Medium
    } else {
        Low
    };
    let mut uses = vec![];
    if app.cpu >= 10.0 {
        uses.push(fmt::cores(app.cpu));
    }
    if busy_disk {
        uses.push(format!("{} of disk traffic", fmt::rate(app.disk)));
    }
    let top = app.procs.iter().max_by(|a, b| a.cpu.total_cmp(&b.cpu))?;
    Some(
        Hit::new(severity, 90, format!("{} {verb}, using {}", fmt::capital(app.name), fmt::list(&uses)))
            .app(app)
            .proof(format!("Busiest process: {} (pid {})", top.name, top.pid))
            .proof_if((kind != Kind::Logger).then(|| "It works in the background and stops by itself".into()))
            .fix(fix(c)),
    )
}

fn exclude_from_search(c: &Ctx) -> Fix {
    let place = match c.snap.os {
        Os::Macos => "System Settings > Spotlight > Search Privacy: add folders with lots of small files.",
        Os::Windows => "Settings > Privacy & security > Searching Windows: exclude folders with lots of small files.",
        Os::Linux => "Search settings: remove folders with lots of small files.",
    };
    Fix::guide(
        "Let it finish, and give it less to read",
        "search still works, with less background noise",
        &["Leave the computer plugged in for an hour.", place],
    )
}
