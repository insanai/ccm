## Git comparisons and local test discovery in every download

CCM 1.0.0-rc.2 brings native Gitoxide comparisons and Candle inference to all six archives and Homebrew.
We can review staged changes and branch history immediately, without a Rust toolchain or an inference server.

```sh
ccm diff --staged
ccm diff main...HEAD --history 100 --evolution 100 --quality --html -o change.html
```

### Find tests outside the diff

We used CCM to review [a change to its own diff engine](https://github.com/insanai/ccm/commit/91e3b45beec7bfa9f49e5e2ce98eaa33c10bc018).
The first semantic match was an [unchanged CLI test](https://github.com/insanai/ccm/blob/91e3b45beec7bfa9f49e5e2ce98eaa33c10bc018/cmd/ccm/tests/git.rs#L157-L169) that had never changed together with the edited file in the preceding 50 commits.
Its assertion explains why replacing one line with 1,100 lines still hits the work limit, even though adding a whole file can bypass the search.
[Reproduce the review](https://github.com/insanai/ccm/blob/v1.0.0-rc.2/README.md#which-test-did-the-diff-leave-out).

```sh
ccm model install embeddinggemma-2
ccm diff main...HEAD --semantic --test-path tests --json
```

Model installation uses curl and verifies about 1.52 GB of pinned assets.
RC.1 users with verified model files can reuse them.
Analysis runs offline and only uses the encoder on request.
Suggestions leave verification requirements and cost estimates unchanged.

### Upgrade

```sh
brew update
brew upgrade insanai/ccm/ccm
ccm --version
```

For a first installation use `brew install insanai/ccm/ccm`.
For a smaller source build use `cargo build --locked --release -p ccm --no-default-features`.

### Downloads

Choose static Linux x86-64 or ARM64, Windows x86-64, macOS Intel or Apple Silicon (12+), or FreeBSD x86-64 (15.1).
The macOS executables are unsigned.
Verify the archive or PDF book with `SHA256SUMS`.
Each archive includes its build record and dependency notices.
The model weights are separate.

[Website](https://insanai.github.io/ccm/) | [Book](https://insanai.github.io/ccm/book/) | [Source](https://github.com/insanai/ccm/tree/v1.0.0-rc.2) | [Changelog](https://github.com/insanai/ccm/blob/v1.0.0-rc.2/CHANGELOG.rst)
