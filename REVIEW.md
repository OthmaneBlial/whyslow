# Reviews

Every two hours the project gets read by two imaginary people: a maintainer who does not trust it, and someone who just arrived from Hacker News. What they found, what was done about it, and what is still open.

Severity: **high** means it must not ship like this, **medium** means it would cost trust, **low** means polish.

## Open

| Severity | Finding |
| --- | --- |
| low | Windows always gets the colours for a dark terminal. |
| low | Nobody has run whyslow on a physical Linux or Windows computer yet. CI runs it on virtual machines, makes them slow, and lets it fix them. |

## Review 4, 2026-12-26 19:45

The question this time: does it also work with the real thing? Until now, programs called "chrome" played the part of Chrome in the tests. Now CI opens ten heavy tabs in a real Chrome and a real Firefox, and Safari on a Mac, and lets whyslow quit them.

| Severity | Finding | Status |
| --- | --- | --- |
| high | On Linux, whyslow found no tabs in a real Chrome. Its processes replace their arguments with one long string, which the stand-ins didn't. Apps that are secretly browsers were missed for the same reason. | Fixed, and tested with real browsers from now on. |
| high | On a Mac, whyslow found no tabs in Chrome 159, which renamed its helpers. | Fixed. |
| high | On Linux, a network drive that stopped answering made whyslow wait forever, although that is one of the problems it should explain. | Fixed. Network drives are asked in the background, and the silent one is reported by name. CI freezes one to check. |
| medium | On Linux, starting a big app looked like "something starts 133 programs per second", because the kernel counts threads too. | Fixed. Only what starts and ends counts. |
| medium | On Linux, programs that read from a slow disk were called frozen. | Fixed. Frozen means no progress at all between two looks. |
| medium | On a Mac, Chrome quit as asked, but whyslow said it was still running and offered force, because Google's updater and crash reporter needed longer. | Fixed. Only the processes with windows decide. |
| medium | On a Mac, whyslow never offered to quit Safari, because it lives in a system folder. While macOS looked for updates, it also counted the web pages of the update service as Safari. | Fixed, and tested with the real Safari. The second half comes after v0.1.3. |
| medium | On a Mac, web pages inside other apps were counted as Safari, even when Safari wasn't running. | Fixed. macOS knows which app they belong to. |
| medium | The file cache of ZFS and of containers counted as used memory. | Fixed. |
| medium | Tabs of Firefox were only counted on Linux. | Fixed. |
| medium | A cause that whyslow may not fix, like a system program that uses too much, ended without advice. | Fixed. It says what you can do. |
| medium | The advice for a dead network drive contains a command to paste, and a path with a quote in it could have added a second command. | Fixed before it was released, with a test. |
| low | Odd sentences in rare cases: "Launchd uses 20 MB and you're swapping 0 KB", "Restart launchd", "1 programs want to run on 8 cores". | Fixed, after reading the text of all 42 rules on all three systems. |

Every way to install v0.1.3 was tried again on fresh machines: the scripts on macOS, Linux (x86_64 and arm64) and Windows, Homebrew on macOS and Linux, Scoop, the Arch package and Cargo, and the installer also on Alpine, Fedora, Debian, Rocky Linux 8 and openSUSE.

Lighthouse on the live website at 18:20: 100 for performance, accessibility, best practices and SEO, on desktop and on a phone. The largest element appears after 0.4 s and 1.1 s.

## Review 3, 2026-12-26 17:45

This time with a Windows machine that really quits programs, and a script that makes computers slow on purpose.

| Severity | Finding | Status |
| --- | --- | --- |
| high | The answer to `--ai` was printed as it came. A dishonest server could have used terminal codes in it to fake a "Fix it?" question. | Fixed. Control characters are removed. |
| medium | On Windows, a program without a window was asked to quit, then whyslow waited ten seconds for something that could not happen. | Fixed. It says so at once and asks whether to use force. |
| medium | On Windows, `disk-busy`, `swap-thrash` and `cpu-capped` could hardly ever speak up, because nothing measured them. | Fixed, with performance counters that need no admin rights. |
| medium | On Linux, every QEMU virtual machine was called "Android emulator". | Fixed. |
| medium | "Your disk is 92% full, only 300 GB left" was possible on a big drive. | Fixed. Above 100 GB free, a disk isn't full. |
| medium | "Chrome can only use one core" appeared when a page was busy for one second. It is also not true. | Fixed. Browsers are left out, and other programs need to be busy for longer. |
| low | `whyslow doctor \| head -1` ended with an error message from Rust. | Fixed. |
| low | On Windows, the list of biggest apps started with "svchost". | It is called "Windows itself" now. |
| low | On the website, the video showed the same picture as the top of the page. | It shows another scene now. |

Every way to install v0.1.0 was tried on fresh machines: the scripts on macOS, Linux (x86_64 and arm64) and Windows, Homebrew on macOS and Linux, Scoop, the Arch package, and Cargo. All of them work.

## Review 2, 2026-12-26 16:10

This time whyslow had to fix things for real, on computers where that doesn't matter, and once while this Mac rendered a video on all cores.

| Severity | Finding | Status |
| --- | --- | --- |
| high | On a Mac, memory in use was far too low, and quitting a big app ended with "Nothing noticeable changed". | Fixed. It is the number from Activity Monitor now, and the test in CI checks that the memory comes back. |
| high | The name of a program could contain terminal codes. On a shared computer, somebody could have used that to fake a "Fix it?" question. | Fixed. All names are cleaned, also those in snapshot files. macOS already does this itself. |
| medium | `--fix` promised to go through every cause, but skipped the small ones. Startup items could hardly be reached. | Fixed. |
| medium | On Linux only the first copy of a program got the stop signal when it ran several times. | Fixed. The others follow after three seconds. |
| medium | A Python script on a Mac "can ask you to save first". It can't. | Fixed. |
| medium | The rules for a full disk ignored a lower `disk_percent` when looking for caches to clear. | Fixed. |
| medium | On Linux the memory of an app did not include what it has in swap, so the biggest app could be missed on a computer that is swapping. | Fixed. |
| low | Scripts in a folder with a version number were called "1.0.169 (node)". | Fixed. They get the name of the folder above. |
| low | `whyslow doctor --plain` was an error. | Fixed. |
| low | The snail at the bottom of the website covered text on phones. | It is half the size there. |

Under full load (load average 33 on 8 cores) a diagnosis took 1.5 s.

## Review 1, 2026-12-26 15:30

### As a skeptical maintainer

| Severity | Finding | Status |
| --- | --- | --- |
| high | "27 programs start with your computer" was wrong. 17 of them were only registered with the system and run when something asks for them. On Linux, parts of the desktop itself were counted. | Fixed. Only jobs that start by themselves count. The same Mac now shows 10. |
| high | On a light terminal most of the text was invisible. | Fixed. whyslow asks the terminal for its background colour, and falls back to the 16 basic colours. |
| high | whyslow could offer to quit "zsh" or a terminal it was not started from, for example inside tmux. That would close every shell at once. | Fixed. Terminals and shells are never offered. |
| high | On Linux with zram, compressed memory was reported as swapping to the disk. | Fixed, with a test. |
| medium | "It can ask you to save first" was promised on Linux too, where a stop signal gives no such guarantee. | Fixed in the program, the README and the website. |
| medium | `--watch` used 16% of a processor core. A tool that complains about others should do better. | Fixed: 7%. Each look now starts where the last one ended, and the screen is only drawn when something changed. |
| medium | Turning off a startup item also stopped the running program without saying so. | Fixed. It only stops it from starting next time. |
| medium | "Done" was printed even when the system refused to lower a program's priority. | Fixed. |
| medium | Quitting a program that runs several times, like `node`, did not say that all copies stop. | Fixed. The description says how many. |
| low | A key pressed the moment the question appeared was printed twice. | Fixed. |
| low | Code for a feature nobody can reach (`Options.caches`). | Removed. |

### As a Hacker News visitor

| Severity | Finding | Status |
| --- | --- | --- |
| medium | The badge said "CI failing", because every push cancelled the run before it. | Fixed. Runs on `main` finish now. |
| medium | The snail in the README was almost white on white. | Fixed, with a dark body for light pages. |
| low | The live view picture showed one severity in two colours. | Fixed. It was the script that draws the picture. |
| low | Long headlines in the live view stopped in the middle of a word. | Fixed. |
| medium | On a healthy computer whyslow had almost nothing to say, and most first runs happen on healthy computers. | Fixed. It now shows the biggest apps, with all their processes added up. |
| low | Startup items were listed by their technical name on macOS (`com.microsoft.update.agent`). | Fixed. They have the name of their app. |
| low | "One 3 MB file" is only true on macOS. | Reworded. It is 3 to 4 MB. |

### Lighthouse

Lighthouse on the live website, https://othmaneblial.github.io/whyslow/, on 2026-12-26:

| | Performance | Accessibility | Best practices | SEO | Largest paint | Layout shift | Downloaded |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Mobile | 100 | 100 | 100 | 100 | 1.2 s | 0 | 123 KB |
| Desktop | 100 | 100 | 100 | 100 | 0.3 s | 0 | 120 KB |
