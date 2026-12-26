# Contributing

Thank you for helping. The most useful thing you can contribute is a cause of slowness that whyslow doesn't know yet, and you don't have to write code for that: [describe it](https://github.com/OthmaneBlial/whyslow/issues/new?template=missed-cause.yml) and attach a snapshot.

## Set up

You need [Rust](https://rustup.rs) 1.95 or newer. Nothing else.

```sh
git clone https://github.com/OthmaneBlial/whyslow
cd whyslow
cargo run -- --demo      # the invented laptop
cargo run                # your computer
scripts/check.sh         # formatting, lints and tests, the same as CI
```

## How it works

```
Collector  →  Snapshot  →  rules  →  Diagnosis  →  report, JSON, live view, card
src/collect   plain data   src/rules                src/report.rs, src/watch.rs, src/card.rs
```

A **snapshot** is everything whyslow measured, as plain data. **Rules** only read snapshots. That is why every rule can be tested without a slow computer, and why a snapshot from someone else's machine is a complete bug report:

```sh
whyslow --snapshot --share > slow.json    # personal details are left out
whyslow --replay slow.json                # the diagnosis, on any computer
```

## Add a rule

A rule is one entry in a table and one function. This is all of `spinning-disk`:

```rust
Rule {
    id: "spinning-disk",
    title: "Your system runs from a hard drive",
    meaning: "Your computer starts apps from a disk with moving parts. ...",
    detects: "The disk holding your home folder reports that it is rotational. ...",
    advice: "Replacing it with an SSD is the cheapest way to make an old computer feel new.",
    roast: "You have a disk with moving parts. Like a washing machine.",
    hides: &[],
    check: spinning,
},

fn spinning(c: &Ctx) -> Option<Hit> {
    c.snap.system_disk().filter(|d| d.spinning == Some(true))?;
    Some(
        Hit::new(Medium, 70, "Your system runs from a spinning hard drive")
            .proof("The disk with your home folder reports moving parts")
            .fix(Fix::guide("Switch to an SSD", "the biggest upgrade an old computer can get", &["..."])),
    )
}
```

1. Put both in the file for its area in `src/rules/`.
2. Add a line to `CASES` in `tests/rules.rs` that breaks a healthy machine in exactly this way. The tests check that your rule comes out on top there and stays quiet on healthy machines.
3. Can you cause the problem with a few lines of code? Then add it to `scripts/slow.py`. CI makes real computers slow with it and checks that whyslow says why.
4. Run `INSTA_UPDATE=always cargo test`, look at the changed files in `tests/snapshots`, then run `scripts/check.sh`.
5. Run `cargo build --release && node scripts/build-site.mjs` to update the website and `docs/RULES.md`. No Node? Leave this step to us and say so in the pull request.

### What makes a good rule

- **It explains slowness you can feel.** "87 kernel tasks" is trivia.
- **It is quiet on healthy computers.** A false alarm costs more trust than a missed cause. If you aren't sure, lower the confidence number.
- **It shows its evidence.** The reader should be able to check it.
- **It is honest about what helps.** If the best advice is to wait ten minutes, say that.

### How we write

Write for someone who has never heard of RAM, and don't talk down to them. Say what happens before you name the technical term. Numbers beat adjectives. No blame: people have good reasons to keep 47 tabs open. Roasts make fun of the computer or of all of us, never of who somebody is.

## Fixes must be safe

A fix never does more than its description says, never runs without a yes, and works without root. Deleting is only possible for the caches listed in `src/fix.rs`: folders that the owning program rebuilds by itself. If a fix could lose somebody's work, make it a guide with steps instead.

## Dependencies

Please ask before adding one. Every dependency has to earn its place in [DECISIONS.md](DECISIONS.md), and networking code will not be accepted, because "no network" is a promise.

## Pull requests

Small ones are read faster. Describe what you saw on a real computer, and paste the output of whyslow if it changed. AI tools are welcome here, whyslow was built with one. You are still the author: test what you send, and be able to explain it. By contributing you agree that your work is published under the [MIT licence](LICENSE), and to follow the [code of conduct](CODE_OF_CONDUCT.md).
