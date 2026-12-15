<p align="center"><a href="https://insanai.github.io/ccm/"><img src="assets/ccm-logo.svg" width="112" alt="CCM's cut purple cube, with a pink change at its centre."></a></p>

# CCM

**Measure the code. Understand the change.**

[Download](https://github.com/insanai/ccm/releases/tag/v1.0.0-rc.2) | [Website](https://insanai.github.io/ccm/) | [The book](https://insanai.github.io/ccm/book/) | [PDF](https://insanai.github.io/ccm/books/ccm-book-en.pdf) | [Design](https://insanai.github.io/ccm/decisions/)

[![Release 1.0.0-rc.2](https://img.shields.io/badge/release-1.0.0--rc.2-7341aa)](https://github.com/insanai/ccm/releases/tag/v1.0.0-rc.2)
[![Build and test status](https://github.com/insanai/ccm/actions/workflows/ci.yml/badge.svg)](https://github.com/insanai/ccm/actions/workflows/ci.yml)
[![LGPL 3.0 or later](https://img.shields.io/badge/license-LGPL--3.0--or--later-ee77ad)](COPYING.LESSER)

CCM, the Code Counter Machine, counts source lines, compares versions of a project and helps us plan a code review.

Run `ccm .` to see how many files, lines of code, comments and blank lines each language contributes.
When we change the code, we can ask three more questions.

* **What changed?** Compare two directories, two Git commits or the changes staged for the next commit.
* **What should we test?** Search for related tests, including tests outside the diff. With a project model, we can also see which checks we need to repeat and which results we can reuse.
* **What will the work cost?** Estimate spending on AI tools, hosted sessions, human review and testing using prices we can edit.

We can read the summary in the terminal, share a standalone HTML report or export JSON, NDJSON or CSV for automation.

CCM is written in Rust.
**Git comparisons and local search for related code and tests are built into every RC.2 archive.**
It runs entirely on the local machine, never executes the code it scans, and never sends source code or telemetry to an external service.

**New in RC.2** | [Find a related test](#which-test-did-the-diff-leave-out) | [Review duplicated code](#review-a-change-in-rc2) | [Inspect revision history](#git-comparisons-and-local-retrieval)

## Which test did the diff leave out?

How do we find a test worth running when the test itself did not change?
We faced that question while fixing a bug in CCM.

When we compare two versions of a file, CCM looks for lines they have in common.
This search can be expensive, so CCM limits it to 1,024 edits per file.
The limit counts lines added and removed, regardless of how many lines the file contains.
Changing one line in a 2,000-line file costs just two edits, one deletion and one insertion.

CCM used to apply that limit even when we added a new file.
Adding a file with 1,100 lines counted as 1,100 edits.
That exceeded the limit, so CCM showed the file totals and warned that the line details were missing.

We [fixed this](https://github.com/insanai/ccm/commit/91e3b45beec7bfa9f49e5e2ce98eaa33c10bc018) by handling new files separately.
A new file has no previous version, so there are no lines to match.
CCM now reports all 1,100 lines as additions.

**Did the fix accidentally remove the limit for existing files too?**
We asked CCM to compare the changed code with the contents of six test files.
The first result from semantic search was [a test in `git.rs`](https://github.com/insanai/ccm/blob/91e3b45beec7bfa9f49e5e2ce98eaa33c10bc018/cmd/ccm/tests/git.rs#L157-L169).
The test replaces one existing line with 1,100 lines of new text.
It checks that CCM still warns us when the change exceeds the limit.

None of those six test files appeared in the diff.
In the previous 50 commits, the top match had never changed alongside the code we fixed.
A search based on which files changed together would have missed this test.

We ran the suggested test alongside the new test for adding a file.
Both passed.

<details>
<summary>Reproduce the search in CCM's repository</summary>

From a full clone of CCM, we compare the fix with its parent.
We install the model once (about 1.52 GB), then search four test directories offline.

```sh
ccm model install embeddinggemma-2
ccm diff ab33045 91e3b45 --include-ext rs --history 50 --semantic \
  --test-path cmd/ccm/tests --test-path crates/ccm-git/tests \
  --test-path crates/ccm-candle/tests --test-path crates/ccm-semantic/tests \
  --json > review.json
```

In `review.json`, the first result under `retrieval.matches` names `cmd/ccm/tests/git.rs` in `target.path`.
The `--history 50` option lets us check how often each suggested file changed with the edited file.

[Read how the search works](docs/cmd/records/0013-git-and-semantic-analysis.rst)

</details>

[![Standalone CCM review report](docs/shared/_static/report.png)](https://insanai.github.io/ccm/_static/report.html)

[Open the interactive report](https://insanai.github.io/ccm/_static/report.html) | [Try the Git commands](#git-comparisons-and-local-retrieval) | [Read the release notes](CHANGELOG.rst)

## Features

* **Count mixed files.** CCM recognizes code inside Markdown fences and scripts and styles inside HTML. Its 67 scanners cover a catalog of 658 language names, formats and aliases.
* **Choose what counts.** Follow local ignore rules, exclude generated files, override file extensions and set limits on memory, file size and worker threads.
* **Review a change.** Find repeated blocks of code, lines that were removed and later restored, and names that changed and then changed back.
* **Find related tests.** With EmbeddingGemma 2 installed, CCM suggests up to five files for each changed source file. The model runs locally.
* **Trace the impact.** Declare which parts depend on each other and when a change requires an extra integration test.
* **Estimate costs.** Adjust the 2026 research profile to reflect local prices and the time we spend reviewing changes.
* **Run on Linux, Windows, macOS or FreeBSD.** Downloads include licenses and a record of the source commit. We publish SHA-256 checksums for each release.

[The counting policies](docs/language-catalog.rst) explain how the native scanners and declarative rules classify every line.

## A real source tree

<img src="docs/shared/_static/linux-terminal.png" width="820" alt="CCM's recorded Linux 6.12 report, with language shares, line counts, and the development scenario.">

Above is the actual terminal output from running CCM on the Linux 6.12 kernel source tree, as shown on the project website.
In that recorded run, CCM scanned 82,405 files and classified 27,828,995 lines of program code (1.46 GB of source text) in about two seconds on the test machine.
These figures are recorded measurements of that specific snapshot and hardware, not a universal speed guarantee for every repository.
Similarly, the dollar amount shown at the bottom is a theoretical "rebuild from scratch" planning scenario under default assumptions, not the Linux project's historical development bill or market value.
The [measurement record](docs/performance.rst) documents the hardware, methodology, and verification checks behind the benchmark.

## Download and run

**To try RC.2**, [download a native archive](https://github.com/insanai/ccm/releases/tag/v1.0.0-rc.2) or [build from source](#build-and-contribute).
The native archives and Homebrew formula include `--quality`, `ccm diff` and local model support.
Only `ccm model install embeddinggemma-2` downloads the model.

On macOS and Linux, the quickest way to install CCM is through the [CCM Homebrew tap](https://github.com/insanai/homebrew-ccm):

```sh
brew tap insanai/ccm
brew install insanai/ccm/ccm
ccm .
```

The tap follows the GitHub Latest channel and installs the matching x86-64 or ARM64 binary after verifying its SHA-256 checksum.
An automated workflow checks for new releases every hour and can also be triggered on demand.

We can also download prebuilt archives and the PDF book directly from [Release 1.0.0-rc.2](https://github.com/insanai/ccm/releases/tag/v1.0.0-rc.2).

| Platform | Archive | Build target |
| --- | --- | --- |
| Linux x86-64 | `ccm-linux-amd64.tar.gz` | Static musl |
| Linux ARM64 | `ccm-linux-arm64.tar.gz` | Static musl |
| macOS Apple Silicon | `ccm-macos-arm64.tar.gz` | macOS 12 or later |
| macOS Intel | `ccm-macos-amd64.tar.gz` | macOS 12 or later |
| Windows x86-64 | `ccm-windows-amd64.zip` | Windows 10 or later; static MSVC runtime |
| FreeBSD x86-64 | `ccm-freebsd-amd64.tar.gz` | FreeBSD 15.1 |

This is a release candidate, and the macOS executables are currently unsigned.
Each archive contains the `ccm` binary, license texts, third-party notices, and a build manifest recording the exact source commit and compiler used.
The `SHA256SUMS` file covers all six platform archives and the PDF book.

For example, to download, verify, and run CCM on Linux x86-64:

```sh
curl -fLO https://github.com/insanai/ccm/releases/download/v1.0.0-rc.2/ccm-linux-amd64.tar.gz
curl -fLO https://github.com/insanai/ccm/releases/download/v1.0.0-rc.2/SHA256SUMS
sha256sum --ignore-missing -c SHA256SUMS
tar -xzf ccm-linux-amd64.tar.gz
./ccm-linux-amd64/ccm .
```

On macOS or FreeBSD, extract the matching `tar.gz` archive and run its `ccm` binary.
On Windows, extract the ZIP archive and run `.\ccm-windows-amd64\ccm.exe .` in PowerShell.
We can place the binary on `PATH` for everyday use; no server, database, or language runtime is required.

## A few useful commands

```sh
ccm .                                    # Count the current directory and show a summary
ccm . --no-cost                          # Count code only, omitting the cost estimate
ccm . --color=always                     # Force colored output for pagers or CI logs
ccm . --by-file --sort code              # Break down results by file, sorted by code lines
ccm . --html -o report.html              # Save a standalone HTML report for sharing
ccm . --json -o report.json              # Save the full structured report as JSON
ccm . --format=csv --include-ext=rs,py   # Export CSV restricted to Rust and Python files
ccm . --compare ../before --technical    # Compare two snapshots and show full equations
```

Color output is automatic on supported terminals, can be disabled by setting a nonempty `NO_COLOR` environment variable, or can be forced explicitly with `--color=always`.
Running `ccm --help` lists all file selection, reporting, cost override, and resource limit options.
Rather than silently guessing or inventing numbers, CCM explicitly reports unknown file types and any files skipped due to configured limits.

## Review a change in RC.2

Start with the files that contain the most duplicated code or patterns worth checking.
The summary explains why each file ranks highly.
The technical report lets us inspect the evidence in detail.

```sh
ccm . --quality --html -o review.html
ccm . --quality --html --technical -o detail.html
```

For a Git repository we can also see where lines changed repeatedly or a rename was later undone.
The ranking helps us decide where to look first.
Only declared dependencies and verification evidence determine which checks remain open.

## Git comparisons and local retrieval

Inside a Git repository, the first command shows what we have staged for the next commit.
The second compares the latest commit with its parent.
The third shows what changed on our branch since it split from `main` and adds context from the last 100 commits.

```sh
ccm diff --staged
ccm diff HEAD~1 HEAD --json
ccm diff main...HEAD --history 100 --evolution 100 --quality --html -o change.html
```

Gitoxide reads the data stored in Git without switching branches or running Git commands.
The three-dot form requires a single common starting point (merge base).

To find related tests in a project with a `tests` directory, we add `--semantic`.
The install command uses curl to download and verify about 1.52 GB of model files.
Candle runs the model offline on the CPU.

```sh
ccm model install embeddinggemma-2
ccm diff main...HEAD --semantic --test-path tests --json
```

We can repeat `--test-path` to search several directories.
CCM saves the model's numerical representations of code (embeddings) so it can reuse them on the next run.
Use `--no-cache` to disable this cache.

On Linux x86-64 the CCM example above took 44.86 seconds with an empty vector cache and 1.28 seconds on a repeat run.
The second run reused all 65 vectors and returned the same five matches.
These timings describe one run on one machine.

The terminal, JSON and HTML reports keep suggestions separate from verification and cost.
Status 4 signals partial or failed optional analysis, including unavailable edits.
Pending checks with `--fail-on-pending` take precedence and return 3.
We use `ccm -- diff` or `ccm -- model` to scan a directory with a reserved name.

## Why a different cost method?

A one-line price change can require a checkout test and a human review.
A thousand lines of generated code might take less work to check.
How much should we budget for each change?

A team with historical project data can calibrate a model such as [COCOMO II](https://boehmcsse.org/tools/cocomo-ii/).
For a review in progress, we want to see which activities account for the estimate.
CCM separates **what work remains** from **what we expect to pay for it**.

```text
declared change -> affected parts -> required checks -> reusable evidence
source workload + remaining checks -> AI, tool, and human resources -> cost
```

1. **Identify the work.** Our project model tells CCM which parts depend on the files we changed. CCM lists the required checks and identifies earlier results we can reuse.
2. **Price the work.** CCM estimates AI usage, hosted sessions, human review and the checks still open. We can allow for rework if some changes take several attempts.

Without a project model, CCM estimates what it might cost to rebuild the selected code with AI.
It marks project-specific testing work as unknown.

The 2026 profile estimates token use from published examples and assumes rates for tools and human time.
We can inspect the assumptions with `--technical` and supply our own rates with `--cost-profile`.
The [economic model](docs/economics.rst) and [the CCM book](https://insanai.github.io/ccm/book/chapters/economics.html) explain the exact equations, research sources, and how to calibrate the model to a team's own data.

## A change we can explain

```sh
ccm examples/book/after --compare examples/book/before \
    --model examples/book/checkout.ccm --technical
```

In the shop example, we changed the price in `pricing.rs` and the stock level in `inventory.rs`.
Checkout uses both values, so we need to check `checkout.rs` too.
That gives us **two changed files and three affected parts**.

The rules in `examples/book/checkout.ccm` require five checks.
The previous payment review still counts because it depends only on `payment.rs`, which neither change affects.
That leaves **four checks**.

* The pricing, stock and checkout compatibility checks cost one unit of work each.
* Changing both price and stock also requires a combined checkout test worth three units.

Those four checks add up to **six units of work**.
At one hour per unit, plus 15 minutes to review each of the three affected parts, we budget 6.75 hours.
At 100 USD per hour that comes to 675 USD.
The estimated AI and hosting charges bring the total to **675.86 USD**.

CCM reads the rules and recorded results in the `.ccm` file.
It does not run the tests.
A failed test leaves the check open, and a semantic match alone cannot satisfy it.

## Build and contribute

Building CCM from source requires Rust 1.100 or later.
For a smaller build without Git or inference we use `cargo build --locked --release -p ccm --no-default-features`.
We can add `--features git` to that command for Git alone.
Our release workflows build with Rust 1.100.0 and continuously test the minimum supported Rust version.

```sh
git clone https://github.com/insanai/ccm.git
cd ccm
cargo build --release --locked -p ccm
./target/release/ccm .
cargo install --path cmd/ccm --locked
```

The workspace separates pure calculation from file-system scanning and CLI formatting:

* `crates/ccm-core` contains the pure mathematical kernel for metrics, change impact, verification rules, and cost modeling, and does not read files from disk.
* `crates/ccm-scan` and `crates/ccm-project` provide language counting rules, file selection, ignore handling, and bounded parallel scanning.
* `ccm-git` reads stored Git objects and history, while `ccm-clones`, `ccm-signals` and `ccm-evidence` produce the review ranking.
* `ccm-ai` defines the provider interface used by `ccm-semantic`, with model storage in `ccm-embed` and local inference in `ccm-candle`.
* `cmd/ccm` implements the command-line executable and report output formats.
* `tools/` contains internal Rust programs for release packaging, benchmarks, artwork generation, and repository checks.

[CONTRIBUTING.rst](CONTRIBUTING.rst) describes the required verification checks and our local Jujutsu (`jj`) workflow.
[RELEASING.rst](RELEASING.rst) explains native builds, archive verification, and release publication.
GitHub issue forms are available for bug reports and research proposals, and pull requests include a structured review template.

## Documentation

* [Website](https://insanai.github.io/ccm/): Project overview, Linux benchmark capture, and downloads.
* [The CCM book](https://insanai.github.io/ccm/book/): In-depth guide to the counting algorithms, system architecture, mathematical model, cost estimation, and research roadmap.
* [PDF book](https://insanai.github.io/ccm/books/ccm-book-en.pdf): The complete book typeset as a print-ready PDF edition.
* [Design records](https://insanai.github.io/ccm/decisions/): Architectural decisions and formal research specifications.
* Reference guides for [language counting policies](docs/language-catalog.rst), [file selection](docs/counting.rst), and [machine report schemas](docs/reports.rst).

Guidedog builds the complete website and PDF book directly from the committed documentation sources:

```sh
guidedog ssg build docs --out docs/_build/site
```

Our GitHub Pages workflow runs this same command using Guidedog's embedded PDF compiler.
The Typst CLI is only needed when regenerating SVG diagrams and PNG previews via `cargo xtask assets`.
The benchmark showcase reports for Linux, FreeBSD, and Chromium are committed snapshots, so building the documentation never downloads or rescans those repositories.

## Authors and license

Vikrant Rathore created CCM, with assistance from Ronak Rathore and Kanak Rathore.
CCM is free software distributed under the **LGPL 3.0 or later** license.
See `COPYING.LESSER` and `COPYING` for the full license text, and `NOTICE` for attribution of bundled materials.
Complete source code and Rust build tools are published at every release tag.
Language catalog metadata retains its original MIT license notice, which can also be viewed by running `ccm --licenses`.
Organizations interested in alternative commercial licensing terms can reach out to [Vikrant Rathore](https://github.com/vikrantrathore) through the [GitHub repository](https://github.com/insanai/ccm).
All third-party materials retain their respective licenses.
