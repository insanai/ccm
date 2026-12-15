:cmd-number: 0014
:cmd-title: Code evolution, quality signals and evidence fusion
:cmd-state: discussion
:cmd-type: Standards Track
:cmd-authors: ["Vikrant Rathore"]
:cmd-created: 2026-12-15
:cmd-updated: 2026-12-15
:cmd-discussion: No external discussion URL assigned
:cmd-labels: ["architecture","analysis"]

Code evolution, quality signals and evidence fusion
===================================================

Abstract
--------

We add four optional analyses and one way to combine them.
Evolution measures churn, rework and renames over Git history.
Duplication finds exact clones across the selection.
Risk signals find lexical patterns that often precede security defects.
Evidence fusion combines every analysis that ran into one review ranking per file.
We prove the properties of the fusion in Lean and implement it in exact integer arithmetic.
The HTML report becomes a summary by default and shows every table with ``--technical``.
Counts, the count policy and the cost scenario do not change.

Motivation and scope
--------------------

A reviewer of a large change asks where to look first.
Counts answer how much changed, but not where the trouble is likely to be.
Several observations help.
A file that many commits touched in a row may be unstable.
Lines that an author adds and removes again show rework.
A coding agent that renames one variable and later renames it back shows the same churn in a sharper form.
Duplicated code makes one fix incomplete when its copies are forgotten.
Calls such as ``eval``, ``strcpy`` or ``pickle.loads`` deserve a second look, and so does a hard-coded secret.
A usual co-change partner that did not change, or a near-duplicate found by embeddings, also points somewhere.

Each observation is weak alone and noisy in general.
Together they corroborate one another.
We therefore report each observation with its source and add a fused score that only orders files for review.
No analysis in this record creates a dependency, discharges a check or changes a count.

Specification
-------------

``--quality`` reads every counted program file once more after the snapshot.
It reports exact clones and risk signals for the current side, and the attention ranking.
``ccm diff`` accepts ``--evolution N`` for 1 to 10,000 first-parent commits.
``ccm diff`` now also writes HTML.

.. code-block:: console

   $ ccm . --quality --html -o review.html
   $ ccm diff main...HEAD --evolution 500 --history 500 --quality --html -o change.html
   $ ccm diff main...HEAD --evolution 500 --semantic --technical --html -o detail.html

The JSON report gains three members when they ran: ``quality`` (policy ``quality-v1``), ``attention`` (policy ``evidence-v1``) and, in the Git envelope, ``evolution`` (policy ``evolution-v1``).
A member that was not requested reads ``{"status":"disabled"}`` in the Git envelope and is absent from a directory report.
A requested analysis that fails reads ``{"status":"failed","code":...,"message":...,"hint":...}``.
A failed or partial optional analysis gives exit status 4, after statuses 2 and 3 take precedence.

The HTML report reads the same data.
``--html`` is a summary that shows the first ten rows of each insight table.
``--html --technical`` adds the file explorer, the comparison table, the appendix and every row.
A slow analysis draws a progress line on standard error when it is a terminal and the work has run for one second.

Evolution
---------

We walk first-parent commits from the newest side of the comparison, or from ``HEAD`` for a staged comparison.
Each commit is compared with its first parent, so a merge contributes the changes it brought to the main line.
The population is the set of program files on either side of the comparison.
We track paths by name, so a renamed file starts a new history.

For one path, a commit that changes it is a touch.
We compute the minimal line edit script of CMD 0013 between the two blobs.
Let :math:`h` be a 64-bit FNV-1a hash of a line with surrounding whitespace removed.
We ignore lines shorter than six bytes after trimming, because a lone brace recurs by chance.

We walk from newer to older commits and keep two multisets per path.
:math:`A` holds hashes added by newer commits and not yet paired.
:math:`R` holds hashes removed by newer commits and not yet paired.
When an older commit adds :math:`h` and :math:`h \in R`, a newer commit removed that line again; we count one short-lived line and remove one copy of :math:`h` from :math:`R`.
When an older commit removes :math:`h` and :math:`h \in A`, a newer commit added it back; we count one restored line and remove one copy from :math:`A`.
Unpaired hashes of the older commit join the multisets afterwards.

**Lemma 1.** For every path, short-lived lines are at most the added lines, and restored lines are at most the removed lines, in the window.

**Proof.** Each short-lived count consumes one added line of the older commit and one copy in :math:`R`.
Each copy in :math:`R` came from one removed line and is consumed once.
Hence short-lived lines never exceed added or removed lines.
The argument for restored lines is symmetric.
A hash collision can pair two different lines, but each pairing still consumes one line on each side, so the bound holds.

A renaming edit is a hunk with equally many old and new lines, at most 64, whose tokens differ only where one identifier :math:`x` becomes another identifier :math:`y`, consistently and at least once.
We exclude pairs that differ only in digits, such as ``rc1`` and ``rc2``, because those are version bumps.
A reversal is a renaming edit :math:`(x,y)` on a path where :math:`(y,x)` also occurs in the window.
The streak of a path is the longest run of consecutive inspected commits that touch it.
Each path lists up to four distinct renames as examples.

The walk reads at most 256 MiB of blobs and skips a blob larger than ``--max-file-bytes``.
A blob that is binary, oversized or beyond the edit bound is counted as a touch without line statistics.
Reaching the read budget, a shallow boundary or the tree expansion bound of CMD 0013 ends the walk with status ``partial`` and the commits inspected so far.

Duplication
-----------

We keep only code lines, as classified by the lexical policy, and collapse whitespace in each.
A window is six consecutive kept lines of one file with at least 60 non-space characters.
We hash windows and group them by hash, then compare the text inside each group.

**Lemma 2.** Every reported clone is textually equal after normalization.

**Proof.** We place two windows in one group only after comparing their text.
Extension adds a line pair only when the two lines are equal.
Hence every reported pair of regions is equal line by line, whatever the hash function.

We extend each pair of equal windows to a maximal region.
Regions with the same text form a clone class, and occurrences in one class never overlap.
Classes are ordered by redundant lines, :math:`\ell (n-1)` for :math:`n` copies of :math:`\ell` lines.
We index at most 5,000,000 code lines, keep at most 64 copies per group and 500 classes.
A larger selection fails before any file is read, with a hint to select a subtree.

Risk signals
------------

A signal is a lexical match of one of 54 rules in nine families.
The families are C and C++, Python, JavaScript and TypeScript, Rust, Go, Java and Kotlin, PHP, Ruby and shell.
A SQL rule finds query text built from strings in nine languages.
Secret rules find private keys, cloud and service tokens and hard-coded credentials in every file.
API rules apply only to code lines, so a commented call is not reported.
Each rule carries a severity, a CWE identifier where one applies, and a hint.

Signals are pointers for review, not proven vulnerabilities.
They are neither complete nor precise: we see no data flow, and a name inside a string literal still matches.
A label names the matched API or the kind of secret.
It never contains text from a string literal, so a report never repeats a secret.

Evidence fusion
---------------

Each analysis is a channel :math:`i` with a raw count :math:`x_i \in \mathbb{N}`.
The channels are change size, churn, rework, duplication, risk, coupling and semantic similarity.
Change size counts lines added and removed by the change.
Churn counts commits in the evolution window.
Rework is the percentage of the lines changed in the window that were short-lived or restored, with each reversed rename worth eight lines; a file with fewer than 20 changed lines has none.
Duplication counts duplicated code lines.
Risk weighs signals as 8 for high, 3 for medium and 1 for low severity.
Coupling counts usual co-change partners that did not change, where a partner changed with the file at least three times and in at least half of its commits.
Semantic counts retrieval matches to other code with similarity at least 0.85 that no exact clone class explains.
With ``--test-path`` the candidates are tests, and a related test is not a concern, so the semantic channel stays off.

We fix a scale :math:`S = 10\,000`.
A channel has a weight :math:`w_i \le S` and a half-saturation :math:`k_i > 0`.
Its calibrated concern and its clearance are

.. math::

   \sigma(x) = \left\lfloor \frac{S x}{x + k} \right\rfloor, \qquad
   c_i = \left\lfloor \frac{w_i\,\sigma(x_i)}{S} \right\rfloor, \qquad
   r_i = S - c_i.

The fused concern of a file over :math:`n` channels is

.. math::

   F = 1 - \frac{\prod_{i=1}^{n} r_i}{S^n}.

This is a weighted noisy-OR.
We compute the product exactly in 128-bit integers and compare two files by cross-multiplying their fractions.
The model rests on one axiom.

* **E1.** Every clearance lies on the scale: :math:`0 \le r_i \le S`.

We do not assume that channels are independent.
The fusion is an ordering device, not a probability, so its properties must hold without independence.

**Theorem 1 (order independence).** The fused concern does not depend on the order of the channels.

**Theorem 2 (boundedness).** Under E1, :math:`0 \le F \le 1`.

**Theorem 3 (neutrality).** A channel whose analysis did not run has :math:`r = S` and leaves :math:`F` unchanged.

**Theorem 4 (Pareto consistency).** If every channel of file :math:`f` shows at least the concern of file :math:`g`, then :math:`F(f) \ge F(g)`.

**Theorem 5 (dominance).** :math:`F \ge c_i / S` for every channel :math:`i`.

**Theorem 6 (absorption).** A channel with certain concern, :math:`r_i = 0`, gives :math:`F = 1`.

**Theorem 7 (stable ranking).** A channel with the same clearance :math:`s > 0` for every file never reorders two files.

**Lemma 8.** :math:`\sigma(0) = 0`, :math:`\sigma(x) \le S`, and :math:`\sigma` is monotone for :math:`k > 0`.

**Lemma 9.** Under :math:`w \le S`, each :math:`c_i` lies on the scale and is monotone in :math:`x_i`.

**Proofs.** Theorem 1 follows because multiplication of natural numbers is commutative and associative, so a permutation preserves the product.
For Theorem 2 each factor is at most :math:`S`, so the product is at most :math:`S^n` by induction on :math:`n`.
For Theorem 3 we compare fractions by cross multiplication: :math:`S \cdot P \cdot S^n = P \cdot S^{n+1}`.
For Theorem 4, pointwise :math:`r_i(f) \le r_i(g)` and monotone multiplication give :math:`\prod r_i(f) \le \prod r_i(g)`.
For Theorem 5, the other factors are at most :math:`S`, so :math:`\prod_j r_j \le r_i S^{n-1}`; with Theorem 1 this holds for every position.
Theorem 6 holds because zero absorbs a product.
Theorem 7 holds because multiplication by a positive constant preserves order in both directions.
For Lemma 8 we cross-multiply: :math:`x \le y` gives :math:`x(y+k) \le y(x+k)` because :math:`xk \le yk`, and division by a positive number is monotone.
Lemma 9 follows from Lemma 8 and :math:`w\,\sigma \le S \cdot S`.

Theorems 3 and 7 matter most for a reviewer.
A ranking from a directory scan and one from a full Git comparison agree on how they order files whenever the extra analyses add equal evidence, and an analysis that was not requested cannot move a file.
Theorem 4 says that more evidence of any kind never lowers a file.

The two kinds of similarity do not count the same evidence twice.
An exact clone shared by two files explains their semantic similarity, so a semantic match between files of one clone class adds nothing to the semantic channel.

Rationale and alternatives
--------------------------

A weighted sum is unbounded and lets one noisy channel dominate.
The maximum ignores corroboration: three independent warnings rank no higher than one.
Reciprocal rank fusion discards magnitudes and depends on the set of files ranked.
A learned model needs labeled defects that we do not have, and it would hide its reasons.
The noisy-OR is bounded, rewards corroboration, keeps each channel's contribution visible and has the algebraic properties above.
Its weights are a judgment, recorded as ``evidence-v1`` in every report so that a future calibration can replace them visibly.

We pair lines by hash instead of tracking line identity through every commit, because blame-style tracking costs a diff per line per commit.
We detect renames per hunk because a cross-file rename analysis needs a parser for every language.
We keep clones exact after whitespace normalization because identifier-normalized clones need per-language token classes; semantic matches cover part of that gap.

Security and operational considerations
---------------------------------------

All analyses run locally on the selected files and stored objects.
Secret rules never copy matched text into a report.
Repository names enter the HTML data island with ``<`` escaped, so a crafted name cannot end the script element.
Every analysis has an explicit bound: 5,000,000 indexed code lines for duplication, 4,096 bytes per signal scan line, 200 findings per file and 5,000 per report for signals, 256 MiB of blobs and 10,000 commits for evolution.
A bound ends the analysis with a diagnostic or a partial result; it never truncates silently.

The HTML page for a Git comparison omits edit byte ranges and keeps the 1,000 strongest co-change pairs; the page states both totals and the JSON report lists everything.
For ``v6.11..v6.12`` of Linux with 500 commits of history this reduced the page from 75.7 MB to 9.5 MB.

Backwards compatibility
-----------------------

``--html`` without ``--technical`` now omits the file explorer, the comparison table and the appendix.
Readers who relied on them add ``--technical``.
Directory JSON gains review fields with ``--quality``.
Git JSON keeps review fields outside the baseline, including the size ranking available without optional channels.
Directory and Git snapshot counts are byte-identical to the previous release on the Linux, FreeBSD and Chromium corpora.

Acceptance criteria and implementation status
---------------------------------------------

The analyses are implemented in ``ccm-clones``, ``ccm-signals``, ``ccm-evidence`` and ``ccm-git``.
The following criteria govern moving this record to accepted.

1. Lean 4.19.0 accepts ``docs/cmd/proofs/Evidence.lean`` with warnings treated as errors.
   The ``ccm-evidence`` tests check Theorems 1 to 7 and Lemmas 8 and 9 on the implementation.
2. A repository whose history renames ``count`` to ``total`` and back reports two renames and one reversal.
3. Clone tests cover whitespace changes, interleaved comments, trivial windows, triple copies, self-overlap and forced hash collisions.
4. Every signal rule has a positive and a negative test, and no label contains a tested secret.
5. Reports load without script errors in Chrome and Firefox, including a Linux release comparison.
6. Before accepted, we calibrate the weights on changes with known later fixes and report how often the first ten files contain the fixed file.

Measurements
------------

We measured on an AMD Ryzen 9 5950X with 32 threads and 121 GiB of memory, with the release executable built with ``--features git,semantic``.

.. list-table::
   :header-rows: 1

   * - Run
     - Wall time
     - Peak memory
     - Result
   * - ``diff v6.11 v6.12`` of Linux
     - 13.7 s
     - 952 MB
     - 13,099 changed paths
   * - with ``--evolution 200``
     - 17.5 s
     - 1.10 GB
     - 200 commits, 185 merges, 1,374 files
   * - with ``--evolution 2000``
     - 17.5 s
     - 1.12 GB
     - partial at 266 commits, read budget
   * - with ``--evolution 200 --history 500 --html``
     - 17.5 s
     - 1.12 GB
     - 9.5 MB page
   * - ``--quality`` on ``linux-6.12/kernel``
     - 0.9 s
     - 58 MB
     - 319,729 code lines, 146 medium signals
   * - ``--quality`` on ``linux-6.12/fs``
     - 3.3 s
     - 201 MB
     - 1,181,194 code lines, 243 medium signals
   * - ``--quality`` on ``linux-6.12/drivers/net``
     - 10.8 s
     - 626 MB
     - 3,724,230 code lines, 1,016 medium signals
   * - ``--quality`` on all of Linux 6.12
     - 1.2 s
     - 122 MB
     - refused at the line limit

A plain snapshot of Linux 6.12 still takes 0.8 s.
The HTML reports above load in Chrome in 0.4 s and in Firefox in 0.6 s, with no main-thread gap above 0.35 s.

Reproduction and proof coverage
-------------------------------

With Lean 4.19.0, GuideDog and Cargo on PATH we run ``cargo xtask cmd13`` from the repository root.
The task now checks both ``GitAnalysis.lean`` and ``Evidence.lean``.
The Lean file uses only the core library and introduces no axioms of its own; E1 appears as the hypothesis ``OnScale``.

* ``perm_invariant`` proves Theorem 1 by induction on list permutations.
* ``bounded`` proves Theorem 2.
* ``neutral`` proves Theorem 3.
* ``pareto`` proves Theorem 4 for profiles of equal length.
* ``dominance`` and ``dominance_mem`` prove Theorem 5.
* ``absorbing`` proves Theorem 6.
* ``order_preserved`` proves Theorem 7.
* ``saturate_zero``, ``saturate_le`` and ``saturate_mono`` prove Lemma 8.
* ``concern_le`` and ``concern_mono`` prove Lemma 9.

Lemmas 1 and 2 are proved on paper above.
The proofs concern the model; tests connect it to the Rust implementation.

Open questions
--------------

Which weights rank files with later fixes highest, and how stable are they across projects?
Should rename detection follow identifiers across files?
Would identifier-normalized clones add enough over exact and semantic matches to justify per-language token classes?
Can a sampled semantic index find near-duplicates across a whole tree within the memory of a laptop?

References
----------

* Judea Pearl, *Probabilistic Reasoning in Intelligent Systems*, Morgan Kaufmann, 1988, section 4.3 on the noisy-OR model.
* Brenda S. Baker, "On finding duplication and near-duplication in large software systems", Working Conference on Reverse Engineering, 1995.
* Eugene W. Myers, "An O(ND) difference algorithm and its variations", Algorithmica 1, 1986.
* `Common Weakness Enumeration <https://cwe.mitre.org/>`_

.. rubric:: Lifecycle event

::

   2026-12-15: prediscussion -> discussion. Assigned a permanent number and
   opened for discussion.
