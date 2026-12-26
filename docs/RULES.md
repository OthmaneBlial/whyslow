# All 42 causes

Generated from the program by `scripts/build-site.mjs`. The same texts are in `whyslow --explain <id>`.
Switch a rule off with `ignore.rules` in the config file, or change its threshold there (`whyslow config`).

## Out of memory, using the disk instead

`swap-thrash`

Your apps want more memory than the computer has, so it keeps moving pieces of them to the disk and back. Even a fast SSD takes hundreds of times longer to answer than memory, so everything stutters.

**What to do.** Quit the biggest app you are not using. If this happens every day with your normal apps, more RAM is the only real cure.

**How whyslow can tell.** Swap traffic above thresholds.swap_mb_per_s (default 5 MB/s) during the measuring window, or on Linux tasks stalled on memory for 10% of the time. Compressed swap in memory (zram) does not count. On systems that do not report swap traffic: more than a quarter of RAM swapped out while RAM is over 90% full.

## Memory is almost full

`memory-full`

There is hardly any free memory left. The computer still copes by squeezing and reshuffling it, which costs time, and one more big app will push it over the edge.

**What to do.** Quit an app you are not using, starting with the biggest one in the evidence.

**How whyslow can tell.** RAM use above thresholds.ram_percent (default 90%), or, on Linux with compressed swap (zram), programs waiting for memory 10% of the time while at least 70% of it is in use. On macOS, which fills RAM on purpose, only the system's own memory pressure warning counts.

## An app keeps eating more memory

`leak-suspect`

This program's memory keeps growing and never shrinks. That is often a bug called a memory leak: the longer it runs, the slower everything gets.

**What to do.** Restart the app. If it grows again, look for an update and report it to its developers.

**How whyslow can tell.** One process growing faster than thresholds.leak_mb_per_min (default 120 MB/min) across a sample of 4 seconds or more (`whyslow --deep` or `--watch`), or by more than 1 GB, doubling its size, since your last run.

## Too many browser tabs

`browser-bloat`

Every open tab and extension is a small program of its own, and many keep working in the background even when you do not look at them.

**What to do.** Close tabs you will never read (you know the ones), bookmark the rest, and switch on your browser's memory saver.

**How whyslow can tell.** A browser with more than thresholds.browser_pages page processes (default 40) and at least 15% of RAM, or any browser above 30% of RAM. Page processes are roughly tabs plus extensions; browsers may share one between tabs of the same site.

## Several apps are secretly browsers

`electron-pile`

Many desktop apps are web pages wrapped in their own private copy of Chrome. Each copy needs its own memory, so four chat apps cost as much as four browsers.

**What to do.** Quit the ones you are not using, or open them as tabs in the browser you already have running.

**How whyslow can tell.** At least thresholds.electron_apps (default 4) running apps with their own Chromium page processes, together using 12% of RAM or more. Browsers do not count.

## Your editor's helpers are heavy

`code-intelligence`

Code editors run helper programs that read your whole project to offer completions and spot errors. On big projects, or with many projects open, they can use more memory than the editor itself.

**What to do.** Close editor windows for projects you are not working on, exclude build folders from analysis, or run your editor's "restart language server" command.

**How whyslow can tell.** Language servers (rust-analyzer, tsserver, clangd, gopls, Pyright, SourceKit...) using 15% of RAM or a full CPU core.

## Containers or virtual machines are running

`vm-overhead`

Docker and virtual machines run a second computer inside yours. It keeps its share of memory and processor even when you are not using it.

**What to do.** Stop containers you do not need, quit Docker when you are done, or lower its memory and CPU limits in its settings.

**How whyslow can tell.** Docker, Podman, WSL, or any virtual machine using more than thresholds.vm_ram_percent of RAM (default 25%) or at least one full CPU core.

## One app uses most of the memory

`memory-hog`

A single app holds a big share of your memory, which leaves less for everything else.

**What to do.** Close documents or windows in that app, or restart it.

**How whyslow can tell.** One app, with all its helper processes, above thresholds.app_ram_percent of RAM (default 35%).

## Sleeping apps were moved to the disk

`swap-parked`

Earlier the computer ran short of memory and parked idle apps on the disk. Nothing is wrong right now, but those apps will hesitate for a moment when you go back to them.

**What to do.** Quit apps you have not touched today. Restarting the computer clears it completely.

**How whyslow can tell.** Swap in use worth more than 40% of RAM, without heavy swap traffic at the moment.

## Too hot to run at full speed

`thermal-throttle`

Your computer is so hot that it slows its own processor down to protect itself. Until it cools off, everything takes longer, however little you run.

**What to do.** Lift it off the bed or sofa, clear the vents, quit what keeps the processor busy, and unplug the charger for a few minutes if it is hot.

**How whyslow can tell.** macOS thermal pressure "serious" or higher, Linux reporting throttled time during the measurement, or a sensor above thresholds.temperature_c (default 95 °C, low confidence).

## Your container is hitting its limits

`container-limits`

This shell runs inside a container that may only use part of the machine, and it is using all of that part. The machine itself may be fine.

**What to do.** Raise the container's CPU or memory limit, or give it less to do.

**How whyslow can tell.** Linux only: our cgroup was throttled in 10% or more of the scheduler periods, or uses 90% or more of its memory limit.

## The processor isn't allowed to go fast

`cpu-capped`

Something tells your processor to stay far below its real speed. Common reasons are a weak or unofficial charger, a power profile, or firmware that got stuck after sleep.

**What to do.** Use the original charger, check the power profile, then shut down completely (not restart) and start again.

**How whyslow can tell.** Linux and Windows: the highest clock speed allowed is 70% or less of what the chip can do, while no power saver is active.

## Power saving is on

`power-saver`

Your computer is deliberately running slower to save energy. Good on a train, not so good when you wonder why it is slow.

**What to do.** Turn it off when you are plugged in.

**How whyslow can tell.** Low Power Mode (macOS), Battery saver or the Power saver plan (Windows), or a power-saver profile, governor or CPU preference (Linux).

## The charger is too weak

`weak-charger`

The charger delivers less power than your computer needs, so the battery empties although it is plugged in. Many laptops then slow the processor down to make up for it.

**What to do.** Use the charger that came with the computer. Phone chargers, monitors and hubs often deliver too little.

**How whyslow can tell.** macOS and Linux: a charger is connected, but the battery reports that it is discharging.

## The battery is almost empty

`low-battery`

With this little battery left, many laptops slow themselves down so they last until you find a plug.

**What to do.** Plug it in.

**How whyslow can tell.** Running on battery with 10% or less remaining.

## The disk is almost full

`disk-full`

SSDs need free space to write quickly, and the system needs room for swap, updates and temporary files. A nearly full disk gets slower, and a completely full one breaks things.

**What to do.** Empty the trash, delete old downloads and disk images, and clear developer caches. Aim for 15% free.

**How whyslow can tell.** The system disk above thresholds.disk_percent (default 90%) with less than 100 GB free, or with less than thresholds.disk_free_gb free (default 10 GB).

## The disk can't keep up

`disk-busy`

So much is being read and written that other programs have to wait their turn for the disk. Opening files and starting apps feels slow, even if the processor is idle.

**What to do.** Pause big copies, downloads or backups, or let them finish.

**How whyslow can tell.** The system disk busy at least 80% of the time (Linux and Windows), 15% of processor time lost waiting for it (Linux), or traffic above thresholds.disk_mb_per_s (default 200 MB/s, or 40 MB/s on a spinning drive).

## Your system runs from a hard drive

`spinning-disk`

Your computer starts apps from a disk with moving parts. It is up to a hundred times slower than an SSD at opening many small files, which is most of what a computer does.

**What to do.** Replacing it with an SSD is the cheapest way to make an old computer feel new.

**How whyslow can tell.** The disk holding your home folder reports that it is rotational. Some virtual machines report this by mistake.

## The disk is out of file slots

`inodes-full`

This disk has space left, but it can only hold a fixed number of files and that number is almost used up. Programs fail with "no space left" although there seems to be plenty.

**What to do.** Find the folder with millions of tiny files, usually a cache, a mail queue or old sessions: `sudo du --inodes -xS / | sort -n | tail`.

**How whyslow can tell.** More than 95% of the inodes of a disk in use (Linux file systems with a fixed inode table).

## A drive stopped answering

`stuck-io`

A disk or network drive does not answer. Programs that need it freeze, and cannot even be killed until it comes back.

**What to do.** Check for an unplugged drive, a network share that went away, or disk errors in `journalctl -k`.

**How whyslow can tell.** Linux only: a network drive that does not answer during the measurement, or three or more processes in uninterruptible sleep (state D) at the start and the end of the measurement, without any progress in between.

## The system is indexing your files

`indexer-running`

Your computer is reading files to make search fast later. It happens after updates, after copying many files, or on a new computer, and it stops by itself.

**What to do.** Leave it plugged in and let it finish. Exclude folders with many small files, such as code projects, from search.

**How whyslow can tell.** Spotlight, Windows Search, GNOME Tracker, KDE Baloo or updatedb above thresholds.background_cpu_percent (default 40% of a core) or 30 MB/s of disk traffic.

## A security scan is running

`antivirus-scan`

Security software checks files as they are read. During a full scan, or when you build code or unpack archives, it can cost more than the work itself.

**What to do.** Let the scan finish and schedule it for the night. Never turn protection off to gain speed.

**How whyslow can tell.** Microsoft Defender, XProtect, ClamAV, CrowdStrike, SentinelOne and other scanners above thresholds.background_cpu_percent or 30 MB/s of disk traffic.

## A backup is running

`backup-running`

Your computer is copying files to a backup, which keeps the disk and processor busy. Annoying now, wonderful on the day you need it.

**What to do.** Let it finish. If it always hits you at work, change its schedule.

**How whyslow can tell.** Time Machine, Backblaze, Arq, restic, borg, rsync and others above thresholds.background_cpu_percent or 30 MB/s of disk traffic.

## Something floods the system log

`log-flood`

A program writes so many messages to the system log that writing them down has become work of its own. That usually means the program fails, tries again, and fails again, all day.

**What to do.** Watch the log for a few seconds. The program that repeats itself is the one to update, restart or remove.

**How whyslow can tell.** syslogd, logd, journald or rsyslogd above thresholds.background_cpu_percent or 30 MB/s of disk traffic.

## Cloud storage is syncing

`cloud-sync`

A cloud drive is comparing, uploading or downloading files. Thousands of small files, like a code project inside a synced folder, keep it busy for hours.

**What to do.** Pause syncing from its menu bar or tray icon while you work, and keep code projects out of synced folders.

**How whyslow can tell.** iCloud, Dropbox, OneDrive, Google Drive, Nextcloud, Syncthing or MEGA above thresholds.background_cpu_percent or 30 MB/s of disk traffic.

## Your photos are being analysed

`photo-analysis`

The Photos app is looking for faces, places and objects in your pictures. It happens after importing photos or updating the system, and only takes this long once.

**What to do.** Leave the computer plugged in overnight and it will be done.

**How whyslow can tell.** The macOS photo and media analysis services above thresholds.background_cpu_percent.

## An update is being installed

`software-update`

The system or a package manager is downloading, unpacking or installing updates in the background.

**What to do.** Let it finish and restart when it asks. Interrupting an update can leave the system broken.

**How whyslow can tell.** Windows Update, macOS software update, apt, dnf, pacman, snapd, PackageKit and similar above thresholds.background_cpu_percent or 30 MB/s of disk traffic.

## Your computer is compiling

`build-running`

A code build is running. Compilers use every processor core they can get, which is good for the build and bad for everything else. This ends by itself.

**What to do.** Wait, get a coffee, or give the build fewer cores (for example `cargo build -j 4`).

**How whyslow can tell.** Compilers and build tools (cargo, rustc, clang, make, gradle, tsc, webpack...) together using 1.5 CPU cores or more.

## A program is stuck at full speed

`runaway-process`

This program has kept a processor core fully busy for most of its life. Programs that work normally take breaks. This one is probably stuck in a loop, wasting power and making heat.

**What to do.** Restart the program. If you do not recognise it, look up its name before you quit it.

**How whyslow can tell.** A single process above 90% of a core now, that also averaged more than 60% of a core over at least 10 minutes of life. Builds, virtual machines and system services have their own rules.

## One app takes most of the processor

`cpu-hog`

A single app is doing so much work that others have to queue for their turn.

**What to do.** If you asked for that work (an export, a game, a video call), let it finish. Otherwise quit the app.

**How whyslow can tell.** One app, with all its helpers, using at least 40% of the whole processor.

## The processor is maxed out

`cpu-saturated`

Many programs want the processor at the same moment and there is not enough to go around. Every click has to wait in line.

**What to do.** Quit a few of the busiest apps in the evidence.

**How whyslow can tell.** The whole processor above thresholds.cpu_percent (default 85%) with no single app responsible for most of it.

## One app is waiting for one core

`single-core-limit`

Most of your processor is idle, but this program can only use one core at a time and that core is full. A task manager says "12% busy" while the app cannot go any faster.

**What to do.** Nothing is broken. Check whether the app has a setting for threads or workers, or a lighter mode.

**How whyslow can tell.** One process between 90% and 115% of a core, now and at least half of the time since it started, while the whole processor is under half busy. Needs 4 or more cores.

## Programs are queueing up

`load-high`

Far more programs want to run than your processor has cores, although the processor itself is not that busy. They are usually waiting for a slow disk or network drive.

**What to do.** Look for a failing disk, a full disk, or a network share that went away.

**How whyslow can tell.** Linux only: a 1 minute load average of at least twice the number of cores while the processor is under 70% busy.

## Drawing the screen is hard work

`compositor-busy`

The part of the system that draws windows is busy. Many open windows, high-resolution external screens, animated wallpapers and one constantly redrawing app can all cause it.

**What to do.** Close or minimise windows, turn on "Reduce transparency" and "Reduce motion", and try unplugging an external screen.

**How whyslow can tell.** The window manager (WindowServer, GNOME Shell, KWin, Xorg, dwm.exe...) above 60% of a core.

## The graphics chip is maxed out

`gpu-busy`

The graphics chip draws everything you see. When an app keeps it busy, windows, scrolling and video stutter, even if the processor has nothing to do.

**What to do.** Close games, 3D tools, local AI models, or browser tabs with heavy animations.

**How whyslow can tell.** The graphics chip is busy more than thresholds.gpu_percent (default 85%) of the time. macOS also says which app does it. On Linux this needs an AMD or Nvidia chip.

## Something keeps starting programs

`process-storm`

A script or tool starts new programs all the time. Each one is gone in a blink, so no task manager shows it, but starting them costs more than running them.

**What to do.** Look for a script without a pause in its loop, or a status bar or prompt that runs many small commands.

**How whyslow can tell.** macOS and Linux: more than thresholds.new_processes_per_s (default 100) new programs per second, while nothing is being compiled.

## An app is made for another processor

`intel-app`

This app was built for Intel Macs. Yours has an Apple chip, so its code gets translated before it can run. It works, but it costs speed and battery.

**What to do.** Install the Apple silicon or Universal version of the app.

**How whyslow can tell.** macOS on Apple silicon: an app running through Rosetta uses 20% of a core or more.

## Something is using your internet connection

`network-hog`

One program moves a lot of data right now. If websites feel slow while the computer itself is fine, this is why.

**What to do.** Pause the download or upload, or limit its speed in the app's settings.

**How whyslow can tell.** Network traffic above thresholds.network_mb_per_s (default 5 MB/s). macOS and Linux also name the program; Linux only sees your own programs.

## The Wi-Fi signal is weak

`weak-wifi`

Your computer can barely hear the router, so everything that comes from the internet takes longer. Pages that load slowly are easy to mistake for a slow computer.

**What to do.** Move closer to the router, or use a cable.

**How whyslow can tell.** Linux only: a signal of thresholds.wifi_dbm (default -75 dBm) or lower. macOS and Windows take too long to answer this question.

## Too many things start with the computer

`startup-bloat`

Every one of these programs starts when you log in and stays in the background. Each costs a little; together they slow down every start and every day.

**What to do.** Turn off updaters and helpers of apps you rarely use. The apps still work when you open them.

**How whyslow can tell.** More than thresholds.startup_items (default 15) third-party programs that start by themselves: launch agents, login items and daemons (macOS), autostart entries and the services you switched on (Linux), Run keys and the Startup folder (Windows).

## Dead processes are piling up

`zombies`

These programs have finished, but the program that started them never cleaned up. They use no memory or processor, but thousands of them can stop new programs from starting.

**What to do.** Restart the parent program named in the evidence. Zombies cannot be killed; they are already dead.

**How whyslow can tell.** More than thresholds.zombies (default 20) processes in the zombie state.

## It hasn't been restarted in weeks

`long-uptime`

Programs slowly collect leftovers the longer they run, and updates wait for a restart. Turning it off and on again really does help.

**What to do.** Restart when it suits you.

**How whyslow can tell.** More than thresholds.uptime_days (default 21) since the last start.
