From two snapshots to a task
============================

A snapshot tells us what is present.
A comparison tells us which selected files have different bytes.
Neither statement yet tells us why a change is being made.
The task model supplies that missing context.

Our checkout example changes two values.
The pricing function returns 100 before the edit and 110 afterward.
The inventory function returns 10 before the edit and 9 afterward.
The checkout and payment source files retain their bytes.

.. code-block:: sh

   ccm --compare examples/book/before examples/book/after

CCM reports modified pricing and inventory files.
It also distinguishes added and removed files.
A comment-only edit is still a byte change, even if it leaves program behavior untouched.
This is deliberate: the snapshot comparison is an exact file-byte operation, not a semantic equivalence test.

What comparison actually does
------------------------------

The project adapter first measures both snapshots under the same selected options.
It matches root-relative file identities and compares the retained files' bytes, with bounded reads and mutation checks.
Equal line counts are insufficient to establish equal contents.
Two files can have the same number of code lines while implementing different functions.

The comparison retains before and after counts alongside its file status.
It does not compute a general patch algebra or estimate the implementation effort of individual changed statements.
In the current economic adapter, a comparison selects whole changed source files in the current snapshot for the rebuild scenario.
A removed file has no current implementation lines, but it can still contribute review work.
This scope is conservative about what a file-level observation can justify.

Comparing Git revisions
-----------------------

The standard executable compares two stored trees without a checkout.

.. code-block:: sh

   ccm diff main...HEAD

The three-dot form compares the unique merge base with the right revision.
We apply the directory selection rules to stored blobs.
Directory comparisons agree when the selection inputs and file bytes agree.
A checkout filter or end-of-line conversion can change the bytes on disk.
We never run a filter, hook or other program that Git configuration names, and we never fetch a missing object.
The report adds minimal line edits for each changed text file, with lexical classes for the edited lines.
For two nonempty sides we bound the edit distance to 1,024 per file.
A whole addition or removal needs no search.
If a comparison exceeds its work or line budget we keep the line totals, mark the edits unavailable and return status 4 unless pending checks require status 3.

``--history N`` counts how often each changed path changed together with other paths in the last :math:`N` first-parent commits.
``--semantic`` asks a locally installed encoder for related code and tests.
Both are suggestions for a reviewer.
Neither adds a dependency edge or discharges a check, so the closure and the estimate below stay the same.
CMD 0013 states the contract and its proofs.

CCM reviews its own diff engine
--------------------------------

We asked CCM to review a change to its own diff engine.
Before `commit 91e3b45 <https://github.com/insanai/ccm/commit/91e3b45beec7bfa9f49e5e2ce98eaa33c10bc018>`_, adding a file with more than 1,024 lines could make the comparison report incomplete.
The fix was simple.
When the old file is empty, every line is an insertion.
There is no need to search for a shorter edit script.

**Should a 1,100-line replacement now pass too?**
We looked for an existing test that would settle the question.
From a clone of CCM with the full history, we ran the following commands with the RC.2 executable.

.. code-block:: sh

   ccm model install embeddinggemma-2
   ccm diff ab33045 91e3b45 --include-ext rs --history 50 --semantic \
     --test-path cmd/ccm/tests --test-path crates/ccm-git/tests \
     --test-path crates/ccm-candle/tests --test-path crates/ccm-semantic/tests \
     --json > review.json

We limited the comparison to Rust and searched the six integration test files present in those four directories.
All six were unchanged by the commit.

.. list-table:: Top matches for ``edits.rs`` in CCM
   :header-rows: 1
   :widths: 54 20 26

   * - Test file
     - Similarity
     - Shared commits in the preceding 50
   * - ``cmd/ccm/tests/git.rs``
     - 0.806
     - 0
   * - ``crates/ccm-git/tests/parity.rs``
     - 0.798
     - 1
   * - ``crates/ccm-candle/tests/encoder.rs``
     - 0.790
     - 0

The first match points to `the CLI test for staged conflicts and the edit limit <https://github.com/insanai/ccm/blob/91e3b45beec7bfa9f49e5e2ce98eaa33c10bc018/cmd/ccm/tests/git.rs#L157-L169>`_.
It replaces one existing line with 1,100 lines and expects exit status 4.
The old side contains text, so the general edit limit still applies.
We can keep this test alongside the new whole-file test.

The similarity score tells us where to look.
The assertion tells us what behavior to preserve.

Reading the evidence
~~~~~~~~~~~~~~~~~~~~

Gitoxide compared the stored trees of the parent and the fix.
In ``crates/ccm-git/src/edits.rs`` we counted 25 added code lines, three added comment lines and one added blank line.
The edit removed one code line and one comment line.
The changed documentation file appears in the raw inventory but falls outside ``--include-ext rs``.

We checked ``history.window.commits`` before interpreting the counts.
The window ended at the parent and contained 50 first-parent commits.
The edit engine had changed only once there, alongside the parity test.
History alone supplied no link to the CLI test.

The winning target span in ``retrieval.matches`` was the half-open byte range ``[3942, 5322)`` in ``cmd/ccm/tests/git.rs`` at the right revision.
It covers lines 133 through 188, including the assertion at line 164.
The third match concerns encoder tests, so we should inspect even close scores before acting on them.
The scores are similarities, not probabilities.

We ran the Linux x86-64 musl executable with six Rayon threads and 768-dimensional float32 vectors.
The first run embedded six query chunks and 59 candidate chunks in 44.86 seconds.
The second reused all 65 vectors in 1.28 seconds and returned the same five matches in the same order.
We also compared the ``baseline`` member with a run using the same revisions and Rust selection alone.
It was identical.
These measurements describe this machine and snapshot.
They do not establish a general advantage over lexical search.

Where to look first
-------------------

A large change raises a practical question: which files deserve a careful reading first?
``--quality`` reads the program files once more and reports exact clones and lexical risk signals.
``ccm diff --evolution N`` walks :math:`N` first-parent commits and measures churn, short-lived and restored lines, and renames that were later reversed.
A coding agent that renames ``count`` to ``total`` and back again appears as a reversal on that file.

.. code-block:: sh

   ccm diff main...HEAD --evolution 500 --history 500 --quality --html -o change.html

The report fuses every analysis that ran into one score per file, a weighted noisy-OR of bounded channel concerns.
The order of the analyses does not matter, an analysis that did not run changes nothing, and more evidence of any kind never lowers a file.
The score orders files for review; it is not a probability of a defect, and it adds no dependency edge or required check.
Risk signals in particular are pointers, not proven vulnerabilities, and a report never repeats a matched secret.
CMD 0014 states the definitions, the bounds and the Lean proofs.

``--html`` writes a summary with the first rows of each table.
``--html --technical`` adds every row, the file explorer and the appendix.
When an optional analysis is slow, such as the first embedding of a large tree, a progress line appears on the terminal after one second.

The model's edge direction
--------------------------

We now declare that checkout depends on pricing and inventory.
The graph records the direction in which invalidation travels: an assumption points to its dependent.
A pricing edit therefore reaches checkout.
A checkout edit does not automatically reach pricing through the same edge.

.. figure:: ../../shared/_static/change.svg
   :alt: Pricing and inventory point to checkout; payment is an unchanged isolated boundary. The affected closure contains the two seeds and checkout.
   :width: 100%

   The declared dependency model for the running example.
   The payment part has no dependency edge in this model.

This graph is supplied by the model author.
The lexical language registry does not extract it.
Broad counting support and automatic semantic dependency extraction are separate engineering problems.
Tree-sitter, code property graphs, compiler data, and patches can become future adapters, but a source counter does not obtain their guarantees merely by recognizing an extension.

A task is more than a changed set
---------------------------------

The model also declares required checks and the evidence already available.
A pricing edit activates a pricing contract check.
An inventory edit activates stock availability.
Either edit activates checkout compatibility.
Their combination activates an additional combined checkout test.
A payment boundary review is standing work, active even with no edit seeds.

The model's context identity binds these declarations to a task, source snapshot, environment, and policy by author assertion.
The identity is required, but the current executable does not authenticate it or cryptographically bind it to source bytes.
A precise string is a useful discipline; it is not a substitute for a provenance mechanism.

We can let comparison paths supply the seeds when those paths match declared artifacts.
We can also supply explicit seeds with repeated ``--changed`` options.
Explicit names are particularly useful when artifacts represent interfaces or environmental assumptions rather than files.
An abstract artifact can participate in exact finite reasoning while remaining unmapped to an implementation line count.
The estimate must then preserve the unpriced scope.

The next chapter makes these declarations executable.
The result will explain three different sets: the files whose bytes changed, the parts reached by invalidation, and the checks that remain open.
Keeping those sets distinct is the first step toward an intelligible change report.
