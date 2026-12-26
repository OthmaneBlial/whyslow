# Launch kit

Everything for launch day in the order you need it. Nothing here has been posted.

## Read this first: AI and the rules of each place

whyslow was built with Claude Code, and the commit history says so openly. In 2026 this decides where you can post:

| Place | What its rules say | What that means |
| --- | --- | --- |
| Hacker News | "Please don't put generated text in HN posts. Write your text yourself." Show HN also asks for something you worked on personally and are around to discuss. ([guidelines](https://news.ycombinator.com/newsguidelines.html#genai), [Show HN](https://news.ycombinator.com/showhn.html)) | Use the draft below as a list of facts and **write the post and every reply in your own words**. |
| r/rust | Project posts reportedly have to certify that they contain no significant AI-generated content ([report from July 2026](https://dev.to/madsendev/i-built-something-good-with-ai-now-some-developer-communities-dont-want-to-see-it-20mo)). | Read the current rules. If they still say this, **don't post there**. Never certify something that isn't true. |
| r/opensource | Bans projects made with AI ([Help Net Security, October 2026](https://helpnetsecurity.com/2026/10/26/reddit-r-opensource-ai-ban)). | Don't post there. |
| r/programming | Changed its AI rules more than once in 2026. Has never liked "look what I made" posts. | Post the article, not the project, and only if the current rules allow it. |
| r/commandline | Not checked. | Read the sidebar and use the AI label if there is one. |

If somebody asks, say it straight away and say what you did yourself. "Built with Claude Code, I decided X and tested Y on Z" ends the discussion. Being found out starts one.

## Before you post

- [ ] Run whyslow on your own computers and on somebody else's. You will be asked what it found.
- [ ] Read `src/rules/` and `src/act.rs` once, so that you can defend what it does.
- [ ] Install it the way the README says, on a machine that has never seen it.
- [ ] Set up the repository:

```sh
gh repo edit OthmaneBlial/whyslow \
  --description "Your computer is slow. One command tells you why, in plain English, and fixes it if you say yes." \
  --homepage "https://othmaneblial.github.io/whyslow/" \
  --add-topic rust,cli,performance,system-monitor,terminal,devtools,tui,diagnostics,macos,linux,windows \
  --enable-discussions
gh api -X PUT repos/OthmaneBlial/whyslow/private-vulnerability-reporting
python3 scripts/post-issues.py
```

- [ ] Upload `docs/media/social.png` under Settings → General → Social preview. There is no command for this.
- [ ] Pin the repository on your profile.

## When

| When (Central European Time) | What |
| --- | --- |
| Tuesday 12 January 2027, 15:00 | Show HN. Tuesday to Thursday, 14:00 to 17:00 UTC, is when most stories that make it are posted, says [an analysis from March 2026](https://blog.alcazarsec.com/tech/posts/best-time-to-post-on-hacker-news). The same article calls weekends fine for side projects. The hour matters less than being there to answer for the next six. |
| the same day, 18:00 | X thread |
| Wednesday 13 January, 9:00 | LinkedIn, r/commandline |
| Thursday 14 January, 9:01 | Product Hunt. Every launch [goes live at 12:01 AM Pacific](http://help.producthunt.com/en/articles/17734355-3-set-your-goals-and-pick-your-launch-date), which is 9:01 here, and runs for 24 hours. |
| Friday 15 January, 15:00 | Dev.to article, then r/programming if the rules allow it |

Don't launch between Christmas and New Year: few people are at a computer that annoys them.

Never ask anybody for upvotes. [Hacker News](https://news.ycombinator.com/newsguidelines.html) and [Product Hunt](http://help.producthunt.com/en/articles/17734384-5-how-to-promote-your-launch-and-what-to-avoid) both forbid it. Ask for feedback instead.

## Show HN

**Title** (78 of 80 characters)

> Show HN: Whyslow – a CLI that explains in plain English why a computer is slow

**Link:** `https://github.com/OthmaneBlial/whyslow`

**First comment, as facts to retell in your own words:**

> top and htop show me hundreds of processes, but I still have to work out what they mean. whyslow watches the computer for one second and prints sentences: "Chrome uses 6.2 GB and you're swapping 3.1 GB", with the evidence, how sure it is, and a fix that only runs after a y.
>
> It adds helper processes up into apps, because 48 rows of "Google Chrome Helper (Renderer)" don't tell you anything. Then 42 plain rules look at a snapshot. There is no model involved. A snapshot is a JSON file, so every rule has a test with a fake sick computer, and a bug report from somebody else's machine can be replayed on mine.
>
> Things that turned out harder than expected:
>
> - Free memory says nothing. macOS fills RAM on purpose, so whyslow uses the system's own memory pressure there and stall information on Linux.
> - 7 GB of swap can be harmless. What matters is whether it moves.
> - On Fedora, swap is compressed memory (zram) and never touches the disk. The first version got that wrong.
> - On cloud machines the root disk is called /dev/root, which no kernel statistic knows.
> - A script that starts 400 programs per second is invisible in top, because each one is gone before top looks. macOS hands out process numbers in order, so the numbers of whyslow's own two child processes tell how many were started in between.
> - On macOS, the memory number the sysinfo library calls "available" doesn't move when you quit a program that holds 1.7 GB. It counts memory that is in use but could be compressed. A test that really quits a program found that.
>
> One Rust binary, 3 to 4 MB. No root, no telemetry, no networking code. macOS, Linux and Windows. `whyslow --demo` shows an invented laptop if yours is fine.
>
> [How you built it, including the AI part. What you would like feedback on.]
>
> I'd most like to hear about slow computers it misjudges. `whyslow --snapshot --share` writes a file without personal details that I can turn into a test.

## r/commandline

**Title:** whyslow: tells you in plain English why your computer is slow, then asks if it should fix it

> `top` shows you what is running. This tells you which of it is the problem, in sentences, with evidence and a fix you can accept or refuse.
>
> - `whyslow` takes about a second
> - `--watch` is a live view with graphs and a log of what happened
> - `--dry-run` shows what every fix would do
> - `--json` for scripts, `--compare` for before and after
> - `--roast` for the same diagnosis with less respect
>
> One 3 to 4 MB binary for macOS, Linux and Windows. No root, no telemetry. It works without colours, over SSH, and on light and dark terminals.
>
> Built with Claude Code. Which cause of slowness is it missing?
>
> https://github.com/OthmaneBlial/whyslow

Attach `docs/media/whyslow-demo.gif`.

## r/rust

Only if the current rules allow it, see above.

**Title:** whyslow: a CLI that explains why a computer is slow, with rules as data and snapshots as tests

> The design may be more interesting than the tool. A collector turns the machine into a plain `Snapshot` (serde). 42 rules are entries in a table, `fn(&Ctx) -> Option<Hit>`, that never touch the system. So the tests run every rule against a healthy fake computer, break one thing, and check that the right rule comes out on top.
>
> - `sysinfo` for the basics, and `/proc`, `/sys`, `vm_stat`, `pmset` and a few Win32 calls for the rest: swap traffic, pressure stalls, throttling, startup items
> - `ratatui` for the live view and `resvg` for the picture you can share
> - about 3.3 MB, starts in 6 ms, uses 0.2 to 0.4 s of CPU for a full diagnosis
> - static musl builds, `cfg`-gated collectors, CI on three systems
>
> I'm not sure about two choices and would like opinions: static tables instead of a rule language, and running system tools like `vm_stat` instead of binding Mach calls.
>
> https://github.com/OthmaneBlial/whyslow

## r/programming

Post the Dev.to article (below) under its own title. Don't post the repository.

## X

Post 1 with the video `whyslow-launch.mp4`:

> Your computer is slow.
>
> I got tired of guessing why, so now there's a command that tells you in plain English. And fixes it, if you say yes.
>
> Free, open source, macOS + Linux + Windows.

Post 2:

> top shows 577 processes and wishes you luck.
>
> whyslow says: "Chrome uses 6.2 GB and you're swapping 3.1 GB."
>
> With evidence, how sure it is, and what you get back by fixing it.

Post 3:

> Nothing happens without a y.
>
> No telemetry. No root. No networking code in the program at all.
>
> --dry-run shows you every step before you trust it.

Post 4, with `docs/media/card.png`:

> It scores your computer from 0 to 100 and has opinions about it.
>
> whyslow --roast --card makes this picture, without anything personal in it.
>
> What's your score?

Post 5:

> One line to install, one word to run:
>
> curl -fsSL https://othmaneblial.github.io/whyslow/install.sh | sh
>
> Or play with it in your browser first: https://othmaneblial.github.io/whyslow/
>
> If it finds something, a star helps others find it: https://github.com/OthmaneBlial/whyslow

## LinkedIn

With `whyslow-launch-vertical.mp4`:

> "My laptop is slow, I need a new one."
>
> Often you don't. You need to know that one app holds 6 GB of memory, that the disk is nearly full, or that a backup will be done in ten minutes.
>
> whyslow is a small free tool that says exactly that, in plain English, in about a second. It shows its evidence, tells you how sure it is, and offers a fix that only runs if you say yes. It sends nothing anywhere.
>
> It's open source and runs on macOS, Linux and Windows. You can try it in the browser without installing anything: https://othmaneblial.github.io/whyslow/
>
> What was the strangest reason a computer of yours was ever slow?

## Product Hunt

- **Name:** whyslow
- **Tagline** (52 of 60 characters): Find out why your computer is slow, in plain English
- **Description:** One command watches your computer for a second and tells you what is slowing it down: which app, how sure it is, and what you get back by fixing it. Fixes only run if you say yes. No telemetry, no root, no account. Free and open source for macOS, Linux and Windows.
- **Topics:** Open Source, Developer Tools, Productivity
- **Gallery:** `social.png`, `whyslow-demo.gif`, `watch.webp`, `card.png`, and the video (it has to be on YouTube first)
- **First comment:**

> Hi! Activity Monitor told me that 577 processes were running. It didn't tell me that 48 of them were one browser, or that my disk was too full to swap.
>
> whyslow does. It checks 42 known causes and explains the ones that matter, in sentences, with a fix that waits for your yes.
>
> Try `whyslow --demo` if your computer is annoyingly healthy, or the terminal on the website if you don't want to install anything. And please tell me what it got wrong.

Your account has to be a personal one, and new accounts can't post right away ([rules](https://help.producthunt.com/en/articles/479557-how-to-post-a-product)). Create it at least a week before.

## Dev.to article

**Title:** Your computer has 577 processes and one problem
**Tags:** rust, cli, performance, opensource

> Ask a computer why it is slow and it shows you a table. The table is sorted by processor use, has 577 rows, and the answer isn't in it.
>
> I wanted the answer in a sentence. That turned into [whyslow](https://github.com/OthmaneBlial/whyslow), a command that watches a computer for one second and says things like "Chrome uses 6.2 GB and you're swapping 3.1 GB". Here is what I learned about slow computers on the way.
>
> ### Processes are the wrong unit
>
> A browser with 47 tabs is about 48 processes. Each uses a harmless 130 MB. No single row looks guilty, and together they are the whole problem. So before anything else, whyslow walks the process tree and adds helpers up into the app a person would recognise.
>
> Adding up is not trivial either. Processes share memory, and on Linux counting it once per process makes a browser look twice as big as it is.
>
> ### Free memory is not a measurement
>
> Every system fills spare memory with files it might need again. "95% used" can be perfectly healthy. The useful question is whether programs have to wait for memory, and modern systems answer it: macOS has a memory pressure level, Linux has pressure stall information in `/proc/pressure`. If you take one thing from this article, take `cat /proc/pressure/memory`.
>
> ### Swap is only bad when it moves
>
> A laptop with 7 GB of swap and no traffic has parked some sleeping apps. That's what swap is for. A laptop with 3 GB of swap and 60 MB per second in both directions is unusable. Same feature, opposite diagnosis, and a tool that only reports how much swap is used can't tell them apart.
>
> And sometimes it isn't even a disk. Fedora swaps to compressed memory by default. The first version of whyslow told those people that their disk was involved. It wasn't.
>
> ### Most causes are boring, temporary, or both
>
> Spotlight is indexing after an update. A backup is running. The laptop is in power saving mode since the train ride on Friday. For these, the best advice is to wait, or to flip one switch. A tool that always finds something to kill does harm.
>
> ### Say how sure you are
>
> Every diagnosis has a confidence next to it. A program at 100% processor use for two hours is probably stuck, but it might also be rendering a film. "80% sure" is an honest way to say that, and it makes the "95% sure" worth something.
>
> ### Rules beat a language model here
>
> The obvious thing in 2026 would be to send the process list to a language model. I didn't, for three reasons: the list is private, the answer has to arrive in a second, and I want to be able to write a test that fails when it is wrong. There are 42 rules, each a small function that looks at a snapshot. The tests build a healthy computer, break one thing, and check that the right rule comes out on top.
>
> [Optional: how you worked with Claude Code on this, what it did well, and what you had to correct.]
>
> ### Try it
>
> `whyslow --demo` diagnoses an invented, very tired laptop, and there's a [version you can click](https://othmaneblial.github.io/whyslow/) without installing anything.
>
> If it misjudges your computer, `whyslow --snapshot --share` writes a file without personal details. Attach it to an issue and it becomes a test.

## The first 48 hours

**Hours 0 to 6.** Stay at the computer. Answer every comment, fastest to the critical ones. Fix small bugs while people watch and reply with the commit. Release a 0.1.1 the same day if somebody can't install it.

**Hours 6 to 24.** Sort issues once: *can't install*, *wrong diagnosis*, *idea*. Install problems first, wrong diagnoses second. Thank people for every snapshot. Add a list of known problems to the README if one comes up three times.

**Hours 24 to 48.** Release what was fixed and say what changed, with the names of the people who reported it. Post one honest summary where the discussion was, for example the most common cause people found. Then sleep.

**Prepared answers.** Facts to use, not text to paste:

| They say | The facts |
| --- | --- |
| "Isn't this just top?" | top shows everything and you interpret it. This interprets it and shows little. The README recommends btop to people who like watching processes. |
| "curl \| sh? No thanks." | Fair. There are Homebrew, Scoop, cargo and plain downloads with checksums and signed build provenance. The script has 88 lines, uses no root and checks the checksum. |
| "Killing processes is dangerous." | It asks apps to quit, as if you did. System processes, other users' processes and your own terminal are never offered. Nothing runs without a y. `--dry-run` shows everything. |
| "AI slop." | Say what is true: which parts you decided, reviewed and tested. Point to the tests and to `DECISIONS.md`. Don't argue about taste. |
| "It says 0 and my computer is slow." | Ask for `whyslow --snapshot --share` while it is slow. That is the best bug report there is. |
| "The score is nonsense." | It's a summary: every cause takes away a share of the speed that is left, 70% for a critical one, 5% for a small one. The causes are the point, the number is for comparing before and after. |
| "Why does it blame Chrome?" | It blames whatever is biggest when memory runs out. `ignore.apps = ["Chrome"]` stops it. |
| "Does it phone home?" | There is no networking code. `--ai` calls your own curl after showing you the text. |
| "Why Rust 1.95?" | Only to build it yourself. The downloads need nothing. |
| "I need this for 500 servers." | `--json` works over SSH, but it is made for one person at one computer. Monitoring systems do that job better. |

**Numbers worth watching:** downloads per file (`gh release view --json assets`), wrong diagnoses per day, and whether people who had an install problem come back. Stars follow from those.
