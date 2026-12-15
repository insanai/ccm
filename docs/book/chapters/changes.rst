From two snapshots to a task
============================

In our shop, the price rises from 100 to 110 and the available stock falls from 10 to 9.
Neither change adds a line of code.
How can we tell which files changed?

We saved the original files in ``examples/book/before`` and the revised files in ``examples/book/after``.
Each directory gives us a snapshot of the shop at one point in time.

.. code-block:: sh

   ccm --compare examples/book/before examples/book/after

CCM reports modified pricing and inventory files.
It also distinguishes added and removed files.
A comment-only edit is still a byte change, even if it leaves program behavior untouched.

What comparison actually does
------------------------------

CCM applies the same selection rules to both directories.
It matches files by their paths relative to each directory and compares their contents.
Changing 100 to 110 leaves the line count unchanged, so comparing counts alone would miss the price change.

The report shows the counts before and after the change.
For a rebuild estimate, CCM includes the entire current version of each changed source file.
A deleted file contributes no current lines of code, but its removal can still require review.

Comparing Git revisions
-----------------------

To review our branch, we can compare it with the point where it split from ``main``.

.. code-block:: sh

   ccm diff main...HEAD

Git calls that starting point the merge base.
CCM requires a single merge base for this command.
To review just the changes staged for the next commit, we use ``ccm diff --staged``.

CCM reads the bytes stored in Git without switching branches.
The files on disk can differ if Git converts line endings or applies a filter during checkout.
CCM runs no hooks or filters and fetches no missing objects.
It applies the same file selection rules as a directory comparison.

CCM reviews its own diff engine
--------------------------------

How do we find a test worth running when the test itself did not change?
We faced that question while fixing a bug in CCM.

When we compare two versions of a file, CCM looks for lines they have in common.
This search can be expensive, so CCM limits it to 1,024 edits per file.
The limit counts lines added and removed, regardless of how many lines the file contains.
Changing one line in a 2,000-line file costs just two edits, one deletion and one insertion.

CCM used to apply that limit even when we added a new file.
Adding a file with 1,100 lines counted as 1,100 edits.
That exceeded the limit, so CCM showed the file totals and warned that the line details were missing.

We `fixed this <https://github.com/insanai/ccm/commit/91e3b45beec7bfa9f49e5e2ce98eaa33c10bc018>`_ by handling new files separately.
A new file has no previous version, so there are no lines to match.
CCM now reports all 1,100 lines as additions.

**Did the fix accidentally remove the limit for existing files too?**
We asked CCM to compare the changed code with the contents of six test files.
The first result from semantic search was `a test in git.rs <https://github.com/insanai/ccm/blob/91e3b45beec7bfa9f49e5e2ce98eaa33c10bc018/cmd/ccm/tests/git.rs#L157-L169>`_.
The test replaces one existing line with 1,100 lines of new text.
It checks that CCM still warns us when the change exceeds the limit.

None of those six test files appeared in the diff.
In the previous 50 commits, the top match had never changed alongside the code we fixed.
A search based on which files changed together would have missed this test.

How CCM counts edits
~~~~~~~~~~~~~~~~~~~~

We tried three changes with the same final file size.

.. list-table:: What happens when the result has 2,000 lines?
   :header-rows: 1
   :widths: 37 31 32

   * - Change
     - Lines removed and added
     - Result
   * - Add a new file
     - 0 removed, 2,000 added
     - Complete, no search needed
   * - Replace a single line
     - 1 removed, 1 added
     - Complete, two edits
   * - Replace every line with unrelated text
     - 2,000 removed, 2,000 added
     - Partial, 4,000 edits exceed the limit

Why limit the number of edits?
For two versions that both contain text, CCM looks for the fewest insertions and deletions that explain the change.
It saves intermediate results so it can reconstruct which lines changed.
As the number of edits grows, the search needs more time and memory.

The test in ``git.rs`` uses 1,100 lines simply to cross the 1,024-edit threshold.
Removing one line and adding 1,100 takes 1,101 edits.
Even the increase in file length alone, 1,099 lines, exceeds the limit.

If CCM reaches a work or line limit during the comparison, the report still gives the file totals.
It marks the line edits unavailable and returns exit status 4.
The test passes when it observes that warning.
If we also request ``--fail-on-pending`` and checks remain open, status 3 takes precedence.

Reproducing the search
~~~~~~~~~~~~~~~~~~~~~~

From a full clone of CCM we compare the fix with its parent.
The first command installs the model once (about 1.52 GB).
The second compares Rust files and searches four test directories.
We ask Git history how often files changed together with ``--history 50``.
With ``--semantic``, we also ask which files contain similar code.

.. code-block:: sh

   ccm model install embeddinggemma-2
   ccm diff ab33045 91e3b45 --include-ext rs --history 50 --semantic \
     --test-path cmd/ccm/tests --test-path crates/ccm-git/tests \
     --test-path crates/ccm-candle/tests --test-path crates/ccm-semantic/tests \
     --json > review.json

How can CCM compare code in two files that never changed together?
The model converts each passage of code into a list of numbers called an *embedding*.
CCM compares the direction of these vectors using cosine similarity.
It ranks the test files by how closely their passages match the changed code.

We start with ``retrieval.matches`` in ``review.json``.
Each result gives us a file to open under ``target.path``.
A higher similarity score means the model found a closer match.
The last column counts commits in which that file and ``edits.rs`` both changed.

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

History would have led us to ``parity.rs``.
In the first match, ``git.rs``, we found the check for exit status 4 at line 164.
The third suggestion tests the model itself, even though its score is close to the first two.
A score of 0.806 does not mean an 80.6% chance that the test covers the change.

We ran both the existing command-line test and the new test for whole files.

.. code-block:: sh

   cargo test --locked -p ccm --test git staged_conflict_and_edit_limit
   cargo test --locked -p ccm-git whole_files_need_no_search

Both passed.
CCM suggests where to look.
Only the checks and evidence in our project model determine what still needs verification and how that affects the estimate.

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

The first result points to bytes 3942 through 5321 in ``cmd/ccm/tests/git.rs`` at the fixed revision.
That range covers lines 133 through 188.
CCM compares passages of code, so a result can span more than one test.

We ran the Linux x86-64 musl executable with six Rayon threads and 768-dimensional float32 vectors.
The first run embedded six query chunks and 59 candidate chunks in 44.86 seconds.
The second reused all 65 vectors in 1.28 seconds and returned the same five matches in the same order.
We also compared the ``baseline`` member with a run using the same revisions and Rust selection alone.
It was identical.
These measurements describe this machine and snapshot.
They do not establish a general advantage over lexical search.

Where to look first
-------------------

Which files deserve a careful reading first?
``--quality`` finds repeated blocks of code and patterns worth checking.
``--evolution N`` looks back through :math:`N` commits, following the first parent at each merge.
It counts lines added and removed, finds lines that disappeared and returned, and flags renames that were later reversed.
For example, renaming ``count`` to ``total`` and then back to ``count`` can show up as a reversal.

.. code-block:: sh

   ccm diff main...HEAD --evolution 500 --history 500 --quality --html -o change.html

The report ranks files so we can choose where to start reading.
For example, a file with duplicated code can move up the list if its lines have also changed repeatedly.
Running the analyses in a different order leaves the scores unchanged.
Skipping an analysis contributes nothing to the score.
A stronger signal can only increase the score or leave it unchanged.

The score gives a review order, not the probability of a defect.
A suspicious pattern needs inspection.
CCM omits the text of any detected secret from the report.
These suggestions leave dependencies and required checks unchanged.
CMD 0014 states the definitions, the bounds and the Lean proofs.

``--html`` writes a summary with the first rows of each table.
``--html --technical`` adds every row, the file explorer and the appendix.
When an optional analysis is slow, such as the first embedding of a large tree, a progress line appears on the terminal after one second.

The model's edge direction
--------------------------

Back in our shop, suppose we change the price.
Checkout uses that price, so we need to check that it still calculates the right total.
This is why the arrow in our model points from pricing to checkout.
Following it tells us what to check next.
Editing checkout alone gives us no reason to follow the same arrow backwards.

.. figure:: ../../shared/_static/change.svg
   :alt: Pricing and inventory point to checkout; payment is an unchanged isolated boundary. The affected closure contains the two seeds and checkout.
   :width: 100%

   The declared dependency model for the running example.
   The payment part has no dependency edge in this model.

We write these dependencies in the project model.
A semantic match might give us a reason to investigate another file.
CCM only follows an arrow after we declare that dependency.

A task is more than a changed set
---------------------------------

The model also declares required checks and the evidence already available.
A pricing edit activates a pricing contract check.
An inventory edit activates stock availability.
Either edit activates checkout compatibility.
Their combination activates an additional combined checkout test.
A payment boundary review is standing work, active even with no edit seeds.

The model also needs a context name.
We use it to record which version of the source, task and testing policy the model describes.
CCM relies on us to keep that description accurate.

By default, CCM can use changed paths that match names in the model as starting points.
We can also name each starting point with ``--changed``.
For example, an interface or deployment setting can change even if it has no file of its own.
CCM can follow its dependencies, but it cannot estimate source lines for a part with no corresponding file.

In the next chapter we run this model and see why two edited files lead to three affected parts and four pending checks.
