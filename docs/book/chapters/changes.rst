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

A source build with the ``git`` feature compares two stored trees without a checkout.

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

Finding a test outside the diff
-------------------------------

Consider the one-line change from ``input.len()`` to ``input.chars().count()`` in a Rust parser.
We staged this change in a small repository with seven test files and two commits.

.. code-block:: sh

   ccm diff --staged --history 100 --semantic --test-path tests --json

The encoder ranked ``tests/limits.rs`` first with a score of 0.795.
The history section reported one shared commit, the initial addition of the parser and that test.
That observation alone tells us little.
Opening the suggested test showed that it checked only ``"abc"``.
Both implementations return three for this string.
For ``"é"`` the old implementation returns two UTF-8 bytes and the new one counts one Unicode scalar value.
The reviewer can now ask which unit the interface promises and add a test for it.
The report locates the example and leaves that decision to us.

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
