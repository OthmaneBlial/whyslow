<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/snail.svg">
    <img src="assets/snail-light.svg" width="96" alt="">
  </picture>
</p>
<h1 align="center">whyslow</h1>
<p align="center"><b>Your computer is slow. One command tells you why, in plain English, and fixes it if you say yes.</b></p>
<p align="center">
  <a href="https://github.com/OthmaneBlial/whyslow/actions/workflows/ci.yml"><img src="https://github.com/OthmaneBlial/whyslow/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/OthmaneBlial/whyslow/releases/latest"><img src="https://img.shields.io/github/v/release/OthmaneBlial/whyslow?color=FF8B3D&label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/runs%20on-macOS%20%7C%20Linux%20%7C%20Windows-6FE0B2" alt="Runs on macOS, Linux and Windows">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-F5EBDD" alt="MIT licence"></a>
</p>
<p align="center">
  <img src="docs/media/whyslow-demo.gif" width="800" alt="whyslow finds that Chrome uses 6.2 GB while the computer swaps, offers to quit it, and the slowness score drops from 91 to 14.">
</p>
<p align="center">
  <a href="https://othmaneblial.github.io/whyslow/#film"><b>Watch the 58 second film</b></a> (with sound) ·
  <a href="https://othmaneblial.github.io/whyslow/#try"><b>Try it in your browser</b></a>
</p>

## Install

**macOS and Linux**

```sh
curl -fsSL https://othmaneblial.github.io/whyslow/install.sh | sh
```

**Windows** (PowerShell)

```powershell
irm https://othmaneblial.github.io/whyslow/install.ps1 | iex
```

<details>
<summary>Homebrew, Scoop, Cargo, or by hand</summary>

```sh
# Homebrew
brew tap othmaneblial/whyslow https://github.com/OthmaneBlial/whyslow && brew install othmaneblial/whyslow/whyslow

# Scoop
scoop bucket add whyslow https://github.com/OthmaneBlial/whyslow; scoop install whyslow

# Cargo, needs Rust 1.95 or newer
cargo install --git https://github.com/OthmaneBlial/whyslow
```

Or download a file from the [releases](https://github.com/OthmaneBlial/whyslow/releases/latest), unpack it and put `whyslow` on your `PATH`.
The Linux files are static and run on any distribution. Every release has checksums and build provenance:
`gh attestation verify <file> --repo OthmaneBlial/whyslow`.

The install scripts ([sh](install.sh), [ps1](install.ps1)) check the checksum and write to your home folder. They never ask for root.
</details>

Then type `whyslow`. No account, no settings, about one second.

## Why

Activity Monitor, Task Manager and `top` show you hundreds of processes and wish you luck. You have to know that 48 rows called *Google Chrome Helper (Renderer)* are one browser, that 3 GB of swap is a problem but 3 GB of cache isn't, and that `mds_stores` will be done by lunchtime.

whyslow knows that. It adds processes up into apps, checks [42 known causes](docs/RULES.md), and tells you which ones matter right now:

```
  Slow because:

  1  Chrome uses 6.2 GB and you're swapping 3.1 GB         critical · 95% sure
     Your apps want more memory than the computer has, so it keeps moving
     pieces of them to the disk and back. Even a fast SSD takes hundreds of
     times longer to answer than memory, so everything stutters.
     · Swap: 3.1 GB used, 61 MB/s moving between memory and disk right now
     · RAM: 15.3 GB of 16.0 GB in use
     · Biggest apps: Chrome 6.2 GB, Docker 3.1 GB, code intelligence 1.3 GB
     · Chrome has 47 tabs and extensions running
     → Quit Chrome: frees about 6.2 GB and 92% of a core
```

Every cause comes with its severity, how sure whyslow is, the evidence, and what you get back by fixing it. When nothing is wrong, it says so.

## What it can do

| Command | What you get |
| --- | --- |
| `whyslow` | The diagnosis. In a terminal it then asks which cause to fix. |
| `whyslow --fix` | Goes through every cause: "Fix it? [y/N]" |
| `whyslow --dry-run` | Exactly what each fix would do. Changes nothing. |
| `whyslow --watch` | A live view with graphs, for slowness that comes and goes. |
| `whyslow --compare` | What got better or worse since your last run. |
| `whyslow --deep` | Watches for 5 seconds instead of 1, which also finds memory leaks. |
| `whyslow --explain swap-thrash` | What a cause means, how whyslow can tell, and what to do by hand. |
| `whyslow --roast` | The same diagnosis with less respect. |
| `whyslow --card` | A picture to post. Personal details are left out. |
| `whyslow --share` | A short text to paste, also without personal details. |
| `whyslow --json` | Everything, for scripts. |
| `whyslow --demo` | The invented laptop from the picture above. Works with all of these. |
| `whyslow doctor` | What whyslow can and can't see on this computer. |

`whyslow completions <shell>`, `whyslow man` and `whyslow config` print shell completions, a man page and a commented config file.

<p align="center"><img src="docs/media/watch.webp" width="720" alt="The live view: graphs for processor, memory, disk and swap, the list of causes, the biggest apps and a log of what happened."></p>

### It also has opinions

`whyslow --roast` replaces each explanation. *Your apps want more memory than the computer has* becomes:

> Your memory is so full it's sleeping on the disk's couch.

<p align="center"><img src="docs/media/card.png" width="600" alt="A picture made with --card: 91 out of 100 slow. My computer is held together by 47 Chrome tabs and hope."></p>

## Safe by design

- **It asks first.** Every fix is described and waits for a `y`. Enter means no. There is no flag to skip the question.
- **Apps are asked to quit, not killed.** On macOS and Windows they can still ask you to save. Linux has no such request, only a polite stop signal, so whyslow reminds you to save first. A Windows program without a window can't be asked at all, and whyslow says so. If an app doesn't react, whyslow asks a second time before it forces it.
- **Some things are never offered:** system processes, terminals and shells, and anything that belongs to another user.
- **Files are only deleted from a short built-in list of caches** that rebuild themselves, like npm downloads or Xcode build files.
- **No network.** The program contains no networking code and no telemetry. Only `--ai` can send something: it shows you the exact anonymised text, asks, and then uses your own `curl` with the address you configured.
- **No root.** It runs as you and sees what you can see. If something stays hidden, `whyslow doctor` says so.

Found a hole in one of these promises? That is a security bug. See [SECURITY.md](SECURITY.md).

## Isn't this just top?

| | whyslow | btop | htop | top |
| --- | --- | --- | --- | --- |
| Says what is wrong, in a sentence | **Yes** | No | No | No |
| Offers a fix that fits the problem | **Yes, and asks first** | Can end a process | Can end a process | Can end a process |
| Adds up all processes of one app | **Yes** | As a tree | As a tree | As a tree, on Linux |
| Checks disk space, heat, power saving and startup programs | **Yes** | Shows disks, heat and battery | Shows heat and battery, if set up | No |
| Compares before and after | **Yes** | No | No | No |
| Shows and manages every single process | No, only the ones that matter | **Yes** | **Yes** | **Yes** |
| Runs on Windows | **Yes** | As a separate project | No | No |

If you like watching processes, keep btop. It's lovely. Run whyslow when you want an answer.

## Questions

**It says 0 out of 100, but my computer feels slow.** Then the slowness isn't happening right now, or it isn't your computer. If one website is slow, it's probably the website. If it comes and goes, keep `whyslow --watch` open. If whyslow misses a real cause, [tell us](https://github.com/OthmaneBlial/whyslow/issues/new?template=missed-cause.yml) and it can become a new rule.

**Where does the score come from?** Each cause takes away part of the speed that is left: 70% for a critical one, 5% for a small one, and less when whyslow is less sure. What is missing at the end is the score.

**Does it use a language model?** No. The diagnosis comes from plain rules with fixed thresholds that you can read, test and change. `--ai` is an optional second opinion from a model you run or pay for yourself. The code itself was written with Claude Code, which you can see in the commit history, and [DECISIONS.md](DECISIONS.md) says why things are the way they are.

**How do I know it's right?** Every cause shows its evidence, so you can check it yourself. And with every change, GitHub's Linux, macOS and Windows machines are [made slow on purpose](scripts/slow.py): programs that leak memory, hog every core or flood the disk, a real Chrome and Firefox with ten heavy tabs, a network drive that stops answering. whyslow has to say why each time.

**How fast is it?** It watches your computer for one second and uses less than half a second of processor time, including the system tools it asks. Details are in [BENCHMARKS.md](docs/BENCHMARKS.md).

**Can I turn a rule off?** Yes. Save the output of `whyslow config` as `~/.config/whyslow/config.toml`, then ignore rules or apps, or change the thresholds.

**Does it work on servers?** Yes, over SSH and inside containers, where it understands the limits. It was made for the computer in front of you, though, so the advice assumes there is a person nearby.

## What's next

- Which app keeps the graphics chip busy, on Linux and Windows too
- Video memory and battery wear
- Weak Wi-Fi on macOS and Windows, and slow DNS, still without sending anything
- A history of slow moments, so you can ask what happened at 3 pm
- Texts in other languages

Ideas and missing causes are welcome in the [issues](https://github.com/OthmaneBlial/whyslow/issues).

## Helping out

Adding a rule takes about 30 lines, and most of them are English. [CONTRIBUTING.md](CONTRIBUTING.md) shows how, and [`good first issue`](https://github.com/OthmaneBlial/whyslow/labels/good%20first%20issue) has places to start. The video, the pictures and the website are built from this repository too: see [video/README.md](video/README.md).

If whyslow found out why your computer was slow, a star helps other people find whyslow.

## Licence

[MIT](LICENSE). The fonts in `assets` and `docs/fonts` are under the [SIL Open Font License](assets/fonts/).
