Changes in CCM
===============

1.0.0-rc.2 - 2026-12-15
-----------------------

Every release archive and the Homebrew formula now include native Git comparisons and local CPU inference.
We can inspect staged changes, compare revisions and measure history without compiling CCM.
We install EmbeddingGemma 2 separately with ``ccm model install embeddinggemma-2``.
Only ``--semantic`` requests retrieval.
Existing verified installations work unchanged.
The lexical-v5 counts, declared checks and cost calculations are unchanged.

For a smaller executable we use ``cargo build --release --locked -p ccm --no-default-features``.
We can add ``--features git`` for Git alone.
The README and book now use CCM's own history to demonstrate retrieval of an unchanged test.

1.0.0-rc.1 - 2026-12-15
-----------------------

We publish the first release candidate.
We require Rust 1.100.
We added optional native Git comparisons and local EmbeddingGemma 2 retrieval, as CMD 0013 specifies.
The default executable includes neither adapter.
The first arguments ``diff`` and ``model`` now name commands in every build.
We scan directories with these names using ``ccm -- diff`` and ``ccm -- model``.
A partial or failed optional analysis returns 4 unless pending checks require 3.

We added code evolution, duplication, risk signals and evidence fusion, as CMD 0014 specifies.
``--quality`` reports exact clones and lexical risk signals in program files and ranks files for review.
``ccm diff --evolution N`` measures churn, short-lived and restored lines, and reversed renames over first-parent history.
The review ranking fuses every analysis that ran, including change size, co-change history and semantic near-duplicates.
Lean proofs show that the fusion ignores channel order and absent analyses, stays bounded and never lowers a file for more evidence.
``ccm diff`` now writes HTML as well.
``--html`` is now a summary report; ``--html --technical`` shows every table, the file explorer and the appendix.
A slow optional analysis, such as the first embedding of a tree, draws a progress line on a terminal after one second.

Validation on macOS and Linux led to these corrections before the release.
Model and cache storage now refuse symbolic links only inside the CCM directory, so a linked home, data directory or temporary directory works; macOS links ``/var`` to ``/private/var``.
A failed model download reports curl's error and aborts a stalled transfer instead of a slow one.
The vector cache removes temporary files abandoned by a crashed run.
A file added or removed whole receives its edit script at any size, so a large new file no longer makes a comparison partial.
A tree entry with the legacy mode ``100664`` counts as a regular file, as in a checkout.
A mode-only change on a selected file appears as metadata instead of an unselected path.
The Git JSON envelope now keeps quality and attention outside the baseline.
Quality scans report partial coverage when a line or finding limit hides evidence.
We reject unsupported quality output formats before scanning.
Counts are unchanged under lexical-v5.

1.0.0-beta.3 - 2026-10-26
-------------------------

Standalone HTML reports now scroll smoothly in Chrome.
Updating the active link in the sticky navigation bar scrolls only the horizontal navigation list instead of calling ``scrollIntoView`` on a sticky element, which previously caused Chrome to apply ``scroll-padding-top`` to the root document and jump the page while scrolling.
Table pagination scrolls back to the table header only when it has moved above the sticky navigation bar, and drill-down dialogs contain scroll events within the modal.

On the website, landing-page headings stay left-aligned and dark while body paragraphs use Knuth-Plass hyphenation and justification.
Counts are unchanged; the count policy is still lexical-v5.

1.0.0-beta.2 - 2026-10-24
-------------------------

The terminal report shows every count column whenever the terminal has room for it.
It stays 80 columns wide, and widens only as far as the language table needs and the terminal allows, so a wide terminal shows Lines, Blank, Comments, and Code for a tree such as Linux or lxc/incus.
On a narrow terminal the share bars narrow, down to five cells, before a count column is dropped, and only when that saves the column.

On the website, justified lines no longer run past the text column (issue #1).
The line breaker no longer counts a hyphen into the line after it, lines set tighter than their natural width are shrunk, and splitting at hyphens keeps every character.
Counts are unchanged; the count policy is still lexical-v5.

1.0.0-beta.1 - 2026-10-24
-------------------------

We publish the first public beta of the Code Counter Machine.
It includes a dependency-free Rust CLI, native and declarative language policies, bounded parallel selection, and terminal, HTML, JSON, CSV, and NDJSON reports.
The finite change model explains dependency closure, required checks, reusable evidence, and pending acceptance work.
The editable 2026 economic scenario prices AI, tool, and human resources separately.

The release provides six native archives across Linux, Windows, macOS, and FreeBSD, with source provenance, license texts, and checksums.
GitHub Actions checks the supported platforms, builds the release archives, and publishes the complete Guidedog website and PDF book.
The repository adds issue forms, a pull request template, contribution instructions, and security reporting guidance.

This is a beta interface and an R&D cost model.
Automatic semantic extraction and empirical labor calibration remain research work.
