CCM 1.0.0-rc.1 is the first release candidate of the Code Counter Machine.

Source builds can now compare stored Git revisions and suggest related code, as CMD 0013 specifies. With the ``git`` feature, ``ccm diff LEFT RIGHT``, ``ccm diff LEFT...RIGHT`` and ``ccm diff --staged`` read Git objects directly, apply the same selection as a directory scan, and report minimal line edits and optional co-change history. With the ``semantic`` feature, ``ccm model install embeddinggemma-2`` installs verified weights, and ``--semantic`` ranks related code and tests on the CPU without a network connection. Suggestions never change declared impact, checks or cost. The release archives leave both features off. Counts are unchanged: the count policy is still lexical-v5.

Every build can now point a reviewer at the files that deserve attention first, as CMD 0014 specifies. ``--quality`` finds exact duplicated code and lexical risk signals, including hard-coded secrets, whose labels never repeat the secret. ``ccm diff --evolution N`` measures churn, short-lived and restored lines, and identifier renames that were later reversed. A review ranking fuses every analysis that ran by a weighted noisy-OR whose properties are proved in Lean. ``ccm diff`` writes HTML, ``--html`` is now a summary report, and ``--html --technical`` shows every table.

The first arguments ``diff`` and ``model`` now name commands in every build. We scan directories with these names using ``ccm -- diff`` and ``ccm -- model``. Building from source requires Rust 1.100.

Count source, follow a declared change, and inspect the evidence and resource assumptions behind the result. The release includes terminal, standalone HTML, JSON, NDJSON, and CSV reports, a broad language catalog, and an editable 2026 AI, tool, and human cost scenario.

Downloads include Linux x86-64 and ARM64 (static musl), Windows x86-64 (static MSVC runtime), macOS Intel and Apple Silicon (macOS 12+), and FreeBSD x86-64 (15.1). Each archive contains the executable, licenses, and a build record naming its exact source commit. SHA256SUMS covers all six archives and the PDF book.

macOS binaries are unsigned. This is a release candidate; the economic model is a planning scenario with unverified workload assumptions, not measured usage or a validated delivery forecast.

Website and book: https://insanai.github.io/ccm/
Corresponding source and build instructions: https://github.com/insanai/ccm/tree/v1.0.0-rc.1
License: LGPL-3.0-or-later; bundled language metadata retains its MIT notice.
