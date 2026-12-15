Changes in CCM
===============

Unreleased
----------

We require Rust 1.100.
We added optional native Git comparisons and local EmbeddingGemma 2 retrieval.
The default executable includes neither adapter.
The first arguments ``diff`` and ``model`` now name commands in every build.
We scan directories with these names using ``ccm -- diff`` and ``ccm -- model``.
A partial or failed optional analysis returns 4 unless pending checks require 3.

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
