# Security

## Report a problem

Please [report it privately on GitHub](https://github.com/OthmaneBlial/whyslow/security/advisories/new) and not in a public issue. You will get an answer within a week. Once a fixed version is out, the report is published with your name, if you want that.

Only the latest release gets fixes.

## What counts

whyslow makes promises, and breaking one of them is a security problem even if nobody gets hacked:

- something is quit, deleted or changed **without a yes**, or more than the description said
- a system process, another user's process or a terminal is offered for quitting
- a cache fix deletes anything outside the folder it named, for example through a symbolic link
- anything is sent over the network without `--ai`, or something else than the text you approved
- the name of a program or a file changes what whyslow prints or asks, for example with escape codes
- personal details end up in `--share`, `--card`, `--ai` or `--snapshot --share`: user names, file names, host names, or apps that aren't widely known
- an API key shows up in output or in the list of running processes
- the install scripts install a file that doesn't match its checksum

Wrong diagnoses are normal bugs. Please [open an issue](https://github.com/OthmaneBlial/whyslow/issues/new/choose) for those.

## Verify a download

Every release file has a checksum in `SHA256SUMS` and a signed statement about which workflow built it from which commit:

```sh
gh attestation verify whyslow-*.tar.gz --repo OthmaneBlial/whyslow
```
