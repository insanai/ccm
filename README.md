<p align="center"><img src="assets/ccm-logo.svg" width="104" alt="CCM"></p>

# CCM - Code Counter Machine

**What changed, where should we look first, and which checks still matter?**

CCM measures a source tree, compares revisions and traces changes through a declared dependency model.
It runs locally, never executes the source it measures and produces a standalone HTML report we can share without a server.

[Download 1.0.0-rc.1](https://github.com/insanai/ccm/releases/tag/v1.0.0-rc.1) | [Website](https://insanai.github.io/ccm/) | [Book](https://insanai.github.io/ccm/book/) | [PDF](https://insanai.github.io/ccm/books/ccm-book-en.pdf) | [Command guide](README.rst) | [Changelog](CHANGELOG.rst)

## Start a review in three commands

Download the [RC.1 archive](https://github.com/insanai/ccm/releases/tag/v1.0.0-rc.1) for Linux, macOS, Windows or FreeBSD, verify it against `SHA256SUMS`, extract it and put `ccm` on PATH.

```sh
ccm .
ccm . --quality --html -o review.html
ccm . --compare ../before --quality --technical --html -o detail.html
```

The first command counts code, comments and blank lines.
Open `review.html` to see which files deserve a closer look and why.
The third command compares two directories and adds detailed tables and a file explorer.

[![CCM standalone report](docs/shared/_static/report.png)](https://insanai.github.io/ccm/_static/report.html)

## What RC.1 adds

| Review question | What CCM measures | Availability |
| --- | --- | --- |
| Where does code repeat? | Exact duplicated regions and lexical risk signals, with a ranking that shows the contributing evidence | All builds with `--quality` |
| What changed since the branch point? | Stored Git objects, minimal line edits within the work budget, exact renames and staged changes | `git` feature |
| Which files usually change together? | First-parent co-change counts, churn, restored lines and reversed identifier renames | `--history` and `--evolution` with Git |
| Which tests resemble the edited code? | Up to five related files per changed source with matching byte ranges | `git,semantic` features and a local encoder |

A high review score is a reason to inspect a file.
Only declared dependencies and verification evidence determine which checks remain open.
The cost report exposes its assumptions about human review, tools and AI usage so we can adjust the scenario.

## Compare Git revisions and find related tests

The six release archives keep Git and inference disabled.
We can build both from the tagged source with Rust 1.100 or newer, or use `--features git` alone for Gitoxide.

```sh
cargo install --git https://github.com/insanai/ccm.git --tag v1.0.0-rc.1 --locked --features git,semantic ccm
```

Run these commands inside the repository under review.

```sh
ccm diff --staged
ccm diff HEAD~1 HEAD --json
ccm diff main...HEAD --history 100 --evolution 100 --quality --html -o change.html
```

Gitoxide reads stored objects directly, without a checkout, Git subprocess or implicit fetch.
The three-dot form needs enough history to establish a unique merge base.

```sh
ccm model install embeddinggemma-2
ccm diff main...HEAD --semantic --test-path tests --json
```

Installation uses curl to download about 1.52 GB of pinned files and verifies their sizes and SHA-256 digests.
Candle runs the text encoder offline on CPU.
We can repeat `--test-path` for other test directories, omit it to search the selected tree, or use `--no-cache` to avoid storing vectors.
On a small Linux trial, a cold run took 40 seconds and a repeat with all 94 vectors cached took about one second.
The [measurement record](docs/cmd/records/0013-git-and-semantic-analysis.rst) explains why this small trial cannot establish a retrieval advantage.

## Use the evidence in CI

Git JSON keeps the ordinary comparison under `baseline` and reports advisory results separately.
Exit status 4 means optional work was incomplete or failed.
Pending checks with `--fail-on-pending` take precedence and return 3.
Use `ccm -- diff` or `ccm -- model` to scan a directory with a reserved name.

[Worked example](examples/book/checkout.ccm) | [Design discussions](https://insanai.github.io/ccm/decisions/) | [Contributing](CONTRIBUTING.rst) | [License](COPYING.LESSER) | [Third-party notices](NOTICE)
