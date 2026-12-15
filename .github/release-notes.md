## From a source count to a review plan

CCM 1.0.0-rc.1 brings duplicate code, lexical risk signals and change evidence into one local review.
Open the summary to see where to start, then use the technical view to inspect files, line counts and the evidence behind the ranking.

```sh
ccm . --quality --html -o review.html
ccm . --compare ../before --quality --technical --html -o detail.html
```

### Which test did the diff leave out?

A parser changes from counting bytes to counting Unicode scalar values.
The diff shows one edited line.
In a seven-test example, CCM ranked the unchanged `tests/limits.rs` first and reported that it had changed alongside the parser once.
The existing test used `"abc"`, which passes either way.
A reviewer can now try `"é"` and decide which unit the limit should enforce.

That is the practical benefit of [CMD 0013](https://github.com/insanai/ccm/blob/v1.0.0-rc.1/README.md#which-test-did-the-diff-leave-out).
The optional Git and semantic features bring together the exact edit, its history and related code while keeping required checks independent of model predictions.

### Available in every archive

- **Review priorities.** See the strongest contributing signals for each ranked file, including exact clones and suspicious code patterns.
- **Two standalone HTML views.** Share a summary or add `--technical` for the detailed tables, file explorer and appendix.
- **Comparable counts.** The lexical-v5 counting policy is unchanged. Suggestions never discharge a check or change a cost estimate.

### Optional source features

Build with Rust 1.100 or newer and enable `git` for native Gitoxide comparisons.
Add `semantic` for offline CPU retrieval through Candle.

```sh
cargo install --git https://github.com/insanai/ccm.git --tag v1.0.0-rc.1 --locked --features git,semantic ccm
ccm diff main...HEAD --history 100 --evolution 100 --quality --html -o change.html
ccm model install embeddinggemma-2
ccm diff main...HEAD --semantic --test-path tests --json
```

Git comparisons read stored objects, including the staged index.
History shows which files change together and where lines were removed or restored.
Retrieval suggests related code and tests with source spans.
The verified model download is separate and about 1.52 GB.
The six prebuilt executables omit both optional adapters.

### Upgrading from beta

The first arguments `diff` and `model` are reserved.
Use `ccm -- diff` or `ccm -- model` for directories with those names.
Status 4 reports incomplete optional work, with pending checks taking precedence at status 3.

### Downloads

Choose static Linux x86-64 or ARM64, Windows x86-64, macOS Intel or Apple Silicon (12+), or FreeBSD x86-64 (15.1).
The macOS executables are unsigned.
Verify the archive or PDF book with `SHA256SUMS`.
Each archive includes a build record and license notices.
This version is a regular GitHub release. The [CCM Homebrew tap](https://github.com/insanai/homebrew-ccm) follows the Latest release.

[Book and website](https://insanai.github.io/ccm/) | [Tagged source](https://github.com/insanai/ccm/tree/v1.0.0-rc.1) | [Changelog](https://github.com/insanai/ccm/blob/v1.0.0-rc.1/CHANGELOG.rst)
