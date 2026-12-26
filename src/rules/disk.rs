use super::{Ctx, Hit, Rule, Severity::*};
use crate::fix::{self, Action, Fix};
use crate::fmt;
use crate::snapshot::*;

pub const RULES: &[Rule] = &[
    Rule {
        id: "disk-full",
        title: "The disk is almost full",
        meaning: "SSDs need free space to write quickly, and the system needs room for swap, updates and temporary files. A nearly full disk gets slower, and a completely full one breaks things.",
        detects: "The system disk above thresholds.disk_percent (default 90%) with less than 100 GB free, or with less than thresholds.disk_free_gb free (default 10 GB).",
        advice: "Empty the trash, delete old downloads and disk images, and clear developer caches. Aim for 15% free.",
        roast: "Your disk is so full it has started judging your Downloads folder.",
        hides: &[],
        check: disk_full,
    },
    Rule {
        id: "disk-busy",
        title: "The disk can't keep up",
        meaning: "So much is being read and written that other programs have to wait their turn for the disk. Opening files and starting apps feels slow, even if the processor is idle.",
        detects: "The system disk busy at least 80% of the time (Linux and Windows), 15% of processor time lost waiting for it (Linux), or traffic above thresholds.disk_mb_per_s (default 200 MB/s, or 40 MB/s on a spinning drive).",
        advice: "Pause big copies, downloads or backups, or let them finish.",
        roast: "Your disk is working harder than anyone on your last video call.",
        hides: &["load-high"],
        check: disk_busy,
    },
    Rule {
        id: "spinning-disk",
        title: "Your system runs from a hard drive",
        meaning: "Your computer starts apps from a disk with moving parts. It is up to a hundred times slower than an SSD at opening many small files, which is most of what a computer does.",
        detects: "The disk holding your home folder reports that it is rotational. Some virtual machines report this by mistake.",
        advice: "Replacing it with an SSD is the cheapest way to make an old computer feel new.",
        roast: "You have a disk with moving parts. Like a washing machine.",
        hides: &[],
        check: spinning,
    },
    Rule {
        id: "inodes-full",
        title: "The disk is out of file slots",
        meaning: "This disk has space left, but it can only hold a fixed number of files and that number is almost used up. Programs fail with \"no space left\" although there seems to be plenty.",
        detects: "More than 95% of the inodes of a disk in use (Linux file systems with a fixed inode table).",
        advice: "Find the folder with millions of tiny files, usually a cache, a mail queue or old sessions: `sudo du --inodes -xS / | sort -n | tail`.",
        roast: "Plenty of space, no file slots. It's a car park full of shopping trolleys.",
        hides: &[],
        check: inodes,
    },
    Rule {
        id: "stuck-io",
        title: "A drive stopped answering",
        meaning: "A disk or network drive does not answer. Programs that need it freeze, and cannot even be killed until it comes back.",
        detects: "Linux only: a network drive that does not answer during the measurement, or three or more processes in uninterruptible sleep (state D) at the start and the end of the measurement, without any progress in between.",
        advice: "Check for an unplugged drive, a network share that went away, or disk errors in `journalctl -k`.",
        roast: "These programs have waited for a disk so long they qualify for a pension.",
        hides: &["load-high"],
        check: stuck,
    },
];

fn disk_full(c: &Ctx) -> Option<Hit> {
    let d = c.snap.system_disk()?;
    let used = d.used_pct();
    let small = (c.cfg.thresholds.disk_free_gb * 1e9) as u64;
    if !d.crowded(c.cfg.thresholds.disk_percent) && d.free >= small {
        return None;
    }
    let severity = if used >= 98.0 || d.free < 3_000_000_000 {
        Critical
    } else if used >= 94.0 || d.free < small {
        High
    } else {
        Medium
    };
    let hit = Hit::new(severity, 90, format!("Your disk is {used:.0}% full, only {} left", fmt::disk(d.free))).proof(format!(
        "{} of {} used on {}",
        fmt::disk(d.total.saturating_sub(d.free)),
        fmt::disk(d.total),
        d.mount
    ));
    let total: u64 = c.snap.caches.iter().map(|k| k.bytes).sum();
    if total < 300_000_000 {
        return Some(hit.fix(clean_up_by_hand(c.snap.os)));
    }
    let at_least = if c.snap.caches.iter().any(|k| k.partial) { "at least " } else { "" };
    let list: Vec<String> = c.snap.caches.iter().take(3).map(|k| format!("{} {}", fix::cache_label(&k.id), fmt::disk(k.bytes))).collect();
    Some(hit.proof(format!("Safe to clear: {}", list.join(", "))).fix(Fix {
        label: "Clear developer caches".into(),
        effect: format!("frees {at_least}{}", fmt::disk(total)),
        action: Action::ClearCaches { caches: c.snap.caches.clone() },
        steps: vec![
            "Only caches that rebuild or download themselves again are cleared. Your files are never touched.".into(),
            "You are asked about each one.".into(),
        ],
    }))
}

fn clean_up_by_hand(os: Os) -> Fix {
    let tool = match os {
        Os::Macos => "System Settings > General > Storage shows what takes the space.",
        Os::Windows => "Settings > System > Storage: run Cleanup recommendations.",
        Os::Linux => "Look for the big folders with Disk Usage Analyzer, or `du -xh --max-depth=2 ~ | sort -h | tail`.",
    };
    Fix::guide("Make some room", "the disk gets its speed back", &["Empty the trash and look through your Downloads folder.", tool])
}

fn disk_busy(c: &Ctx) -> Option<Hit> {
    let rate = c.disk_total();
    let spinning = c.snap.system_disk().and_then(|d| d.spinning) == Some(true);
    let limit = c.cfg.thresholds.disk_mb_per_s * 1e6 * if spinning { 0.2 } else { 1.0 };
    let busiest = c.snap.disks.iter().filter_map(|d| d.busy).max_by(f32::total_cmp);
    let busy = busiest.unwrap_or(0.0);
    // Idle processors make this number look worse than it is, so a disk that is not busy overrules it.
    let iowait = c.snap.cpu.iowait.filter(|_| busiest.is_none_or(|b| b >= 40.0)).unwrap_or(0.0);
    if busy < 80.0 && iowait < 15.0 && rate < limit {
        return None;
    }
    // NVMe drives serve many requests at once, so "always busy" alone does not prove they are at their limit.
    let certain = iowait >= 15.0 || (busy >= 80.0 && rate >= limit);
    let severity = if iowait >= 30.0 || rate >= limit * 4.0 { High } else { Medium };
    let app = c.apps.iter().max_by(|a, b| a.disk.total_cmp(&b.disk)).filter(|a| a.disk >= rate * 0.3 && a.disk >= 1e6);
    let headline = match app {
        Some(a) => format!("{} keeps the disk busy with {}", fmt::capital(a.name), fmt::rate(a.disk)),
        None if rate >= 1e6 => format!("The disk is moving {} right now", fmt::rate(rate)),
        None => "The disk is struggling to keep up".into(),
    };
    let hit = Hit::new(severity, if certain { 85 } else { 65 }, headline)
        .proof_if((rate >= 1e5).then(|| format!("Disk traffic: {}", fmt::rate(rate))))
        .proof_if((busy > 0.0).then(|| format!("The disk was busy {busy:.0}% of the time")))
        .proof_if((iowait >= 1.0).then(|| format!("The processor spent {iowait:.0}% of its time waiting for the disk")));
    Some(match app {
        Some(a) => hit.app(a).fix(c.quit(a)),
        None => hit,
    })
}

fn spinning(c: &Ctx) -> Option<Hit> {
    c.snap.system_disk().filter(|d| d.spinning == Some(true))?;
    Some(
        Hit::new(Medium, 70, "Your system runs from a spinning hard drive")
            .proof("The disk with your home folder reports moving parts")
            .fix(Fix::guide(
                "Switch to an SSD",
                "the biggest upgrade an old computer can get",
                &["Clone the disk to an SSD of the same size or bigger, then swap them.", "Until then, keep fewer apps open at startup."],
            )),
    )
}

fn inodes(c: &Ctx) -> Option<Hit> {
    let (d, used) =
        c.snap.disks.iter().filter_map(|d| Some((d, d.inodes_used?))).max_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, u)| *u >= 95.0)?;
    Some(
        Hit::new(
            if used >= 99.0 { Critical } else { High },
            95,
            format!("{} can't hold many more files, {used:.0}% of its file slots are used", d.mount),
        )
        .proof(format!("{} of space is still free, but that doesn't help", fmt::disk(d.free)))
        .fix(Fix::guide(
            "Find the folder with too many tiny files",
            "programs can create files again",
            &["sudo du --inodes -xS / | sort -n | tail"],
        )),
    )
}

fn stuck(c: &Ctx) -> Option<Hit> {
    let stuck: Vec<&Proc> = c.snap.processes.iter().filter(|p| p.state == State::Blocked).collect();
    let names: Vec<String> = stuck.iter().take(4).map(|p| p.name.clone()).collect();
    if let Some(d) = c.snap.disks.iter().find(|d| d.silent) {
        // People paste this into a shell, and other users can choose the path.
        let path = d.mount.replace('\'', r"'\''");
        let steps = ["Check the network, the VPN, and the computer that shares it.", &format!("Or let go of it: sudo umount -l '{path}'")];
        return Some(
            Hit::new(High, 90, format!("The drive at {} doesn't answer", d.mount))
                .proof(format!("Type {}, no answer in {:.0} s to a question that takes milliseconds", d.fs, c.snap.window_s.max(1.0)))
                .proof("File managers, terminals and searches freeze when they look at it")
                .proof_if((!stuck.is_empty()).then(|| format!("Frozen already: {}", names.join(", "))))
                .fix(Fix::guide("Bring the drive back, or let go of it", "the frozen programs continue", &steps)),
        );
    }
    if c.snap.os != Os::Linux || stuck.len() < 3 {
        return None;
    }
    Some(
        Hit::new(if stuck.len() >= 8 { High } else { Medium }, 65, format!("{} programs are frozen, waiting for a disk", stuck.len()))
            .proof(format!("Waiting: {}", names.join(", ")))
            .fix(Fix::guide(
                "Find the drive that stopped answering",
                "the frozen programs continue",
                &["Check external drives and network shares.", "Look for disk errors: journalctl -k | grep -i -E \"error|reset|timeout\""],
            )),
    )
}
