# Reviews

Every two hours the project gets read by two imaginary people: a maintainer who does not trust it, and someone who just arrived from Hacker News. What they found, what was done about it, and what is still open.

Severity: **high** means it must not ship like this, **medium** means it would cost trust, **low** means polish.

## Open

| Severity | Finding |
| --- | --- |
| low | Windows always gets the colours for a dark terminal. |
| low | Nobody has run whyslow on a physical Linux or Windows computer yet. CI runs it on real, but virtual, machines. |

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
