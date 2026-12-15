:cmd-number: 0013
:cmd-title: Git history and local semantic analysis
:cmd-state: discussion
:cmd-type: Standards Track
:cmd-authors: ["Vikrant Rathore"]
:cmd-created: 2026-12-15
:cmd-updated: 2026-12-15
:cmd-discussion: No external discussion URL assigned
:cmd-labels: ["architecture"]

Git history and local semantic analysis
=======================================

Abstract
--------

We propose native Git comparisons and optional local retrieval of related code and tests.
We install model files separately from the executable.
We keep the existing rules for impact, verification and cost.

Motivation and scope
--------------------

A change to a parser may have a corresponding test in a file that the dependency model omits.
Git history tells us how often the files changed together.
An embedding search can find a similar test even when the files have no shared history.
We show each observation with its source so that a reviewer can judge it.
Neither observation creates a dependency or discharges a check.

Specification
-------------

We use the following commands for a build with Git and local inference enabled.

.. code-block:: console

   $ ccm diff main...HEAD
   $ ccm model install embeddinggemma-2
   $ ccm diff main...HEAD --semantic --embedding-model embeddinggemma-2

We resolve two explicit revisions to their trees.
For the three-dot form we compare the unique merge base with the right revision.
We report missing history or an ambiguous merge base.
We use Git objects directly and leave the checkout untouched.
We preserve both paths for a rename so that the existing artifact model can account for removal and addition.
We distinguish binary changes from text hunks and report incomplete coverage.
We apply the same source selection and byte limits as snapshot analysis where applicable.
A change to selection rules can change the status of an unchanged blob.

We measure blob bytes as the repository stores them.
End-of-line conversion, ``ident`` expansion and smudge filters do not apply, so a Windows checkout with ``core.autocrlf`` can differ in bytes but not in line counts.
We recognize a Git LFS pointer, count it as the stored text and label it, and we never fetch the content it names.
We use raw tree entries and our own edit policy to bypass ``diff.renames``, ``diff.algorithm`` and every other user or repository setting that would change the result.
The first release pairs only exact-content renames; similarity pairing is a later, versioned option.
We never run a program that repository or user configuration names: filters, text conversion, diff drivers, the file system monitor, hooks or credential helpers.
We open a repository that another user owns with reduced trust, as Git does.
We record the object format, SHA-1 or SHA-256, with each identity.
A missing object in a shallow or partial clone ends the comparison with a diagnostic and a hint to deepen or complete the clone.
Continuous integration often checks out one commit, so the three-dot form needs a fetch of enough history.

We follow the split used in Anahita, another of our projects, between an independent AI interface and its embedding adapter.
We keep the first interface small enough to test with a fixed set of vectors.

* ``ccm-git`` reads revisions, paths and blobs through Gitoxide and computes bounded minimal edit scripts.
  It supplies ordinary change records to the existing analysis.
* ``ccm-ai`` defines an embedding provider, task, batch request, vector response and structured errors.
  A provider identifies its model revision, output dimensions and supported tasks.
  It returns one finite vector per input in input order.
* ``ccm-embed`` owns the local model catalog, verified installation and access to the pinned files.
  The catalog pins the revision, file names, hashes, sizes and license.
  The provider defines pooling, dimensions, precision and context limits.
  Retrieval supplies versioned prompts.
* ``ccm-candle`` is the experimental Rust provider.
  It owns tensor operations and checkpoint loading.
* ``ccm-semantic`` uses only the provider contract for inference.
  It splits source into bounded chunks, records paths and byte ranges, caches vectors and ranks matches.
  The CLI selects the provider and joins the results with the change report.

We keep model identifiers independent of filenames.
A model entry can select a compatible set of weights, configuration and tokenizer files.
A new architecture may still require a new provider implementation.
A future external provider can implement the same contract behind an explicit CLI selection.

Data flow
---------

.. figure:: ../_static/diagrams/git-architecture.svg
   :width: 100%
   :align: center
   :alt: Git trees feed selection and the core. Selected chunks and local vectors meet in retrieval. Only the report joins suggestions to measurements.

   Data flows into the report along two paths.
   The core receives no vectors.

The CLI owns one run and constructs the adapters.
We extract a shared selection and scan operation from ``ccm-project`` that accepts a repository relative path, mode, bounded bytes and effective selection context.
The filesystem and Git adapters supply those inputs separately.
We retain the filesystem stamp checks for mutable files.
We avoid constructing fake filesystem paths for immutable blobs.
We pass the resulting change records through the existing artifact lookup, including its unknown artifact diagnostic.
We identify observations by path bytes, side and half-open byte range.
Edit and hunk line ranges are zero-based and half-open on each side.
An empty span records its insertion offset.

.. figure:: ../_static/diagrams/git-sequence.svg
   :width: 100%
   :align: center
   :alt: The CLI computes the baseline, requests optional history, looks up chunks, embeds misses and emits the report.

   One successful local comparison after installation.
   Dashed replies carry data back to the caller.

We support ``ccm diff LEFT RIGHT``, ``ccm diff LEFT...RIGHT`` and ``ccm diff --staged``.
We resolve names once and record immutable object identities.
The staged case compares HEAD with an index snapshot, using an empty tree for an unborn branch.
We reject unmerged stages and an index changed during capture.
The first release excludes unstaged changes.
We never fetch a missing object implicitly.

Axioms and scope of the model
-----------------------------

We make three assumptions explicit so that each proof has a testable boundary.

* **A1.** Each snapshot is a finite partial map from raw paths to immutable entries.
  Absence is a distinct value.
  An entry includes mode, object kind and content identity.
  We assume content identities distinguish the bytes under comparison.
* **A2.** Selection is a total deterministic function on successfully read inputs.
  Its context includes the policy version, scoped ignore rules, language settings and every other selection input.
  A read error ends the comparison with a diagnostic.
* **A3.** Only the task model supplies declared dependency edges.
  Change seeds and verification inputs are fixed before retrieval.
  Providers have no authority to write either input.

These are hypotheses for a mathematical model.
We discharge the implementation obligations with differential tests, resource limits and interface boundaries.
The Lean development introduces no new axioms.

Snapshot equivalence
--------------------

Let :math:`R_i(p)` denote the raw entry and :math:`C_i(p)` its effective context on side :math:`i`.
We write :math:`S` for selection, returning absence for an excluded entry.
We define the exact selected change set by

.. math::

   T_i(p) = S(p,R_i(p),C_i(p)), \qquad
   D = \{p \mid T_0(p) \ne T_1(p)\}.

We compare selected entries in the union of both path domains.
We choose a candidate set :math:`K` covering every raw entry change and every possible context change.
An affected ignore file can put a whole subtree into :math:`K`.
We include the subtree of every changed ignore file, even an empty one, conservatively.
Inside a repository the root already governs the subtree, so adding an empty file alone cannot switch governance.
When we cannot bound the affected scope, we enumerate both trees.

A2 needs selection of one path to depend only on that path's entry and context.
File and byte budgets therefore end the comparison with a diagnostic, as they end a directory scan.
A budget that silently dropped files would make selection depend on the size of the rest of the tree.
``.git/info/exclude`` belongs to no revision.
We read it once, apply it to both sides and record its digest in the report.

**Lemma 1.** Restricting the exact comparison to :math:`K` returns :math:`D`.

**Proof.** Outside :math:`K` both arguments agree by coverage.
A2 gives equal selected entries.
Hence :math:`D \subseteq K`.
Inside :math:`K` we use the defining test for :math:`D`, so every reported member belongs to :math:`D`.
This proves equality.

For directory parity we compare the projection onto selected path and bytes with identical selection inputs.
The reference is a clean checkout of the same commit with ``.git`` present, so that CMD 0011 governs the root on both sides.
Git itself ignores ``.gitignore`` for tracked files, but a directory scan applies it.
We apply it to tracked files in a tree as well, so a force-added file that matches an ignore rule stays excluded on both paths.
Git mode-only changes appear in a separate metadata field.
We inventory symlinks and submodule references without following them.
We label binary content found during selection and reject an oversized required blob.
The raw inventory can include names and modes of unselected paths.
Selection governs counts and retrieval, so we never treat an exclusion as a redaction rule for the Git report.
A partial inventory cannot certify a complete comparison.
Rename detection adds a pairing hint after the exact comparison.
We never erase the two underlying path events.

We fix a versioned line comparison algorithm, tie rule and context size in the report.
The initial policy uses Myers edits, deletion first on ties, three lines of display context and LF delimiters.
A final unterminated line is a line.
The policy requires a minimal edit script.
A library that trades minimality for speed returns a different valid script, so we disable such heuristics or implement the algorithm ourselves and test it against exhaustive search on small inputs.
We bound the edit distance to 1,024 per file and limit the size and work of each comparison.
A file added or removed whole has exactly one minimal script, which needs no search, so the bound does not apply to it.
Beyond the bound we report the file's line totals, mark its hunks unavailable and count it in the coverage.
For a text file with :math:`a` inserted and :math:`d` removed lines, conservation gives

.. math::

   L_1 - L_0 = a - d, \qquad \mathrm{churn}=a+d.

Each insertion increments the length by one and each deletion decrements it by one.
Summing the increments proves the identity.
We count each edit once before adding display context.
We scan each complete side before assigning lexical classes to edited lines because a multiline comment may begin outside the hunk.

Declared impact
---------------

Let :math:`B` be the seed set and let :math:`E` point from an artifact to its dependents.
We model the reachability part of CMD 0002 by

.. math::

   X_0=B,\qquad X_{j+1}=X_j \cup \{v \mid u \in X_j,\ (u,v) \in E\}.

**Lemma 2.** On :math:`n` artifacts the iteration reaches the least closed superset of :math:`B` after at most :math:`n-|B|` strict expansions.

**Proof.** Each strict expansion adds at least one artifact and none removes an artifact.
For any closed superset, induction on the iteration places every new dependent in that superset.
At equality the result is itself closed.
Cycles therefore terminate.
A queue with a visited set examines each reachable artifact once and each outgoing edge once.

**Theorem 1.** Appending any list of suggested edges preserves declared impact.

**Proof.** Project a list of tagged edges onto rows tagged declared.
Projection distributes over concatenation and the projection of a list of suggestions is empty.
The initial seeds agree by A3.
Every iterate uses the same relation, so induction gives identical iterates.
With the remaining inputs held fixed, the deterministic verification and cost functions receive identical arguments.

The theorem treats rows as tagged triples.
An implementation that deduplicates edges by endpoints alone could keep a suggested row and drop the declared row it duplicates.
We therefore include the tag in every deduplication key.

The theorem covers an arbitrary provider result, even an adversarial ranking.
It says nothing about the accuracy of the task model or completion under resource exhaustion.

Historical evidence
-------------------

For a request of ``--history N`` we walk at most :math:`N` first-parent commits ending at the left comparison tree's commit.
We compare each commit with its first parent, including a merge once.
We compare a genuine root with the empty tree.
We stop with incomplete coverage at a shallow boundary.
We count a raw path at most once per commit and keep rename endpoints separate.
A rename inside the window therefore splits a file's counts between its two names.
For history we use tracked paths before source selection and label that population explicitly.
History requires the left side to name a commit; a bare tree makes the section unavailable.
A merge's first-parent difference contains the whole merged branch, so we report how many commits in the window were merges and how many exceeded the per-commit path bound.

Let :math:`I_t(p)` equal one when commit :math:`t` touches path :math:`p` and zero otherwise.
For distinct paths define

.. math::

   n_p=\sum_t I_t(p),\qquad n_{pq}=\sum_t I_t(p)I_t(q),\qquad
   h(q\mid p)=\frac{n_{pq}}{n_p}\quad(n_p>0).

**Lemma 3.** The ratio belongs to :math:`[0,1]` whenever defined.

**Proof.** Each product is nonnegative and bounded above by its first factor.
Sum and divide by the positive denominator.
At zero support we report unavailable.

If a parser changed four times and its test changed in three of those commits, the observed fraction is :math:`3/4`.
If the test changed ten times, the reverse fraction is :math:`3/10`.
We show both counts and the window.
A repository-wide formatting commit can inflate both counts.
We claim neither causation nor a future failure probability.

We restrict the first member of each pair to the requested changed paths.
We accept 1 to 10,000 commits and stop before counting a commit that exceeds 100,000 paths, the cumulative work limit of one million path and pair visits or the 64 MiB path storage budget.
With :math:`m_t` touched paths and :math:`s_t` requested paths touched in commit :math:`t`, pair updates cost :math:`O(\sum_t s_t m_t)`.
We bound work before expanding a large commit and mark missing coverage explicitly.

Embedding and retrieval
-----------------------

We split UTF-8 text on line boundaries within the token budget after reserving prompts and special tokens.
We split long lines at valid character boundaries and recheck token counts.
We record skipped spans and never silently truncate.
For each affected file we query chunks intersecting inserted lines on the right and removed lines on the left.
We search selected right-side chunks outside the query file and its known rename counterpart.
For one affected file, the score of a target path is the maximum over all pairs of a query chunk and a target chunk.
We deduplicate by target path using its highest scoring chunk.
We preserve the winning source and target spans.
We can restrict the candidate set to test directories with repeated ``--test-path`` options.
The search budget admits at most 4,096 queries, 65,536 documents and ten million comparisons.
Exhausting this budget fails retrieval and preserves the baseline.

For valid token indicators :math:`m_i`, hidden states :math:`z_i` and the learned bias-free projection :math:`W`, let

.. math::

   M=\sum_i m_i,\qquad
   v=\frac{1}{M}\sum_i m_i W z_i,\qquad
   e_d=\frac{P_d v}{\|P_d v\|_2}.

Here :math:`P_d` keeps the leading :math:`d` coordinates.
We reject empty masks, zero norms, nonfinite values and unsupported dimensions.
The pinned pooling configuration sets ``include_prompt`` to true, so :math:`m_i` covers every non-padding token, including the prompt and special tokens.
A normalization module follows pooling; no dense module follows it.
Only compatible roles in one model space may be compared.

The checkpoint defines no prompt for comparing code with code.
Its ``CodeRetrieval`` prefix ``task: code retrieval | query:`` expects a natural-language query.
The model card formats a code document as ``title: {filename} | text: {code}``.
We evaluate two templates and record the chosen one in the report.
The asymmetric template uses the code retrieval prefix for the changed chunk and the document form for targets.
The symmetric template uses the document form on both sides.
Both put the path in the input, so a rename changes the vector and a similar file name alone can raise a score.

We decode bfloat16 weights and run the encoder in float32 only.
The model card states that activations exceed the float16 range and that float16 silently produces NaN or degraded vectors.
A degraded but finite vector passes our validation, so every precision needs its own comparison with the reference.
The sliding attention layers use an inclusive radius of 512 tokens, which the model card describes as a 1024-token window.
We follow the reference code and test inputs longer than 1024 tokens.
The documented context limit is 8,192 tokens, although the configuration admits longer positions.

**Lemma 4.** Projecting the masked mean gives the same vector as averaging the projections in exact arithmetic.

**Proof.** Distribute the linear map over the finite sum and factor out :math:`1/M`.
Padding contributes zero.
The proof does not justify changing the attention mask or averaging normalized token vectors.
We test floating point agreement separately.

For unit query and document vectors we rank by descending dot product.

.. math::

   s(q,x)=q^\mathsf{T}x,\qquad \|q-x\|_2^2=2-2s(q,x).

Expanding the square and substituting the two unit norms proves the identity.
Hence descending similarity and ascending Euclidean distance induce the same ordering in exact arithmetic.
This argument applies within a dimension.
For example, projecting :math:`(1,1)` and :math:`(1,-1)` onto their first coordinate and normalizing maps both to one although the original vectors are orthogonal.
We must measure the effect of reducing dimension.

We order equal finite scores by the target path used for selection, target offset and then source identity.
Floating point addition is not associative, so a different summation order can split or create a tie.
We compute each score with one fixed summation order, independent of thread count, and claim reproducible rankings only for one backend and build.
An exact scan for :math:`Q` queries against :math:`N` chunks costs :math:`O(QNd)` arithmetic operations.
Raw float32 vector storage is :math:`4Nd` bytes before metadata.
We stream candidates grouped by target file and retain the best five distinct targets in a sorted list of length at most five.
We report uncovered queries explicitly.

Rationale and alternatives
--------------------------

Candle supplies Rust tensor operations, but its reviewed Gemma 4 text path masks future tokens and returns last-token vocabulary logits.
EmbeddingGemma 2 uses bidirectional full and sliding attention, a learned projection from 512 to 768 dimensions, mean pooling over valid tokens and normalization.
Pooling generation logits cannot reproduce that encoder.

We implement the text encoder on CPU using Candle 0.11.1 tensor operations and the pinned tokenizer.
We start with full vectors and compare them with the Transformers reference before we try quantization or hardware acceleration.
For 256 dimensions we keep the first 256 components and normalize again.
A smaller index does not reduce the weight download.
The CLI limits chunks to 512 tokens, including prompts and special tokens.

The pinned checkpoint is one bfloat16 safetensors file of about 1.49 GB.
It holds about 740 million parameters, including vision and audio towers; the text backbone has about 270 million.
Loading only text tensors reduces memory but not the download.
In this checkpoint the layer inputs come from a learned projection of the shared embeddings.
The text encoder needs no additional per-layer token table.
The model card labels the license Apache 2.0 but links the Gemma 4 terms.
The catalog records the license of each model, the installer shows it, and we never redistribute weights.

Anahita's local adapter runs a separate llama.cpp server with GGUF weights.
We can use that path as a comparison if the Candle prototype proves too costly to maintain.
We do not assume that the same checkpoint format works in both runtimes.

Our dependency rules prefer a well-known installed tool over a large crate when the tool is reliable.
The ``git`` command can supply every object we need through ``ls-tree -z``, ``cat-file --batch`` and ``rev-list --first-parent``.
It adds no crate, but it adds a process, varies by installed version and reads configuration that we must override on every call.
We chose the native Gitoxide adapter after comparing the command prototype and reviewing the Git backend in Jujutsu (jj).
We use ``gix`` 0.91.0 with default features disabled and enable revision parsing, SHA-1 and SHA-256.
CCM opens the repository in isolation, resolves revisions and reads objects and the index directly.
We walk both complete trees for selection, so the candidate set in Lemma 1 covers the union of their entries.
For history we use the low-level ``gix::diff::tree`` visitor.
It needs neither the ``blob-diff`` feature nor a checkout filter pipeline.
We build hunks from stored bytes in CCM.
The installed Git command remains a test fixture tool only.

The pinned tokenizer contains about 32 MB of normalization rules, vocabulary and special tokens.
We use ``tokenizers`` 0.23.2 with the Rust regular expression backend and compare exact IDs with the reference.

Security and operational considerations
---------------------------------------

Only explicit installation fetches model assets, using curl with HTTPS redirects restricted to HTTPS.
We pin revisions, verify file sizes and SHA-256 digests against a trusted manifest and publish a complete installation atomically.
A failed update leaves the previous installation usable.
We keep installed models in the per-user data directory and disposable indexes in the cache directory.
We never run model repository scripts or Git filters.
Local analysis works offline and never falls back to an external service.
A missing model produces an installation hint when semantic analysis is requested.

We bound history depth, input bytes, token count, batch size and index space.
We key cached vectors by blob identity, chunk boundaries, preprocessing version, task and complete provider configuration.
We include path context when it contributes to the input.
We never compare vectors from different embedding spaces.

Provider and installation contracts
-----------------------------------

We keep the interface synchronous for the first local implementation.
We expose the following conceptual signatures, with the CLI responsible for formatting errors.

.. code-block:: rust

   trait EmbedModel {
       fn describe(&self) -> &ModelInfo;
       fn embed(&mut self, batch: Batch<'_>) -> Result<Vec<Vector>, EmbedError>;
   }

A batch carries one role, ordered inputs, a dimension and a token budget.
The adapter validates the response count, order identifiers when available, dimension, finite coordinates and norm before accepting the batch.
A protocol with no response identifiers requires an ordered provider guarantee.
We test it with distinct sentinels and repeated inputs.
We reject a malformed batch as a unit.
We keep the task interface independent of Candle types, model stores and transport.

The CLI resolves ``--embedding-model`` through the installed catalog.
We default to ``embeddinggemma-2`` for ``--semantic`` and preserve ``--model FILE`` for the task model.
A build lacking the requested feature reports the missing capability.
The ``git`` and ``semantic`` features are independent.
We require both for semantic revision comparison.
We keep the dependency direction from the CLI to concrete providers and from providers to ``ccm-ai``.
We pass a provider into retrieval so that a test double can exercise all ranking paths.

Installation acquires a per-model lock and writes into a fresh directory on the same filesystem.
We restrict catalog paths to relative children, refuse symlink traversal and reject excess bytes while streaming.
We verify every asset before committing an immutable revision directory.
The compiled catalog selects the revision directly, so there is no mutable pointer to update.
An install checks the existing revision before downloading.
A repair sets aside a damaged revision only after the replacement passes verification.
On interruption we discard abandoned staging data under the lock.
We validate the manifest and file identities before loading.
A model identifier in project content cannot request installation or route code to a network endpoint.

Cache correctness
-----------------

We separate the reusable vector store from the per-tree path inventory.
One blob can occur at many paths.
We include the complete rendered input, including prompts and any supplied path, in the vector identity.
The immutable revision identifies a pinned set of asset digests.
We include that revision, tokenizer, provider implementation, precision, role, pooling, dimension and preprocessing versions.
We rebuild membership from the selected tree, even on a complete cache hit.
A deleted path therefore disappears from the candidate set.
We isolate private caches per repository, validate shapes and checksums on read and treat corruption as a miss.
We keep raw source out of cache metadata.
We expose an uncached mode for sensitive runs and reproducibility tests.
Two runs may share a cache.
Each writes an entry to a temporary file and renames it into place, so a reader sees a whole entry or none.
We trim the cache to 16,384 vectors per repository after each run and every 1,024 writes, evicting the oldest modification times first.
We refresh the time on each successful read.

**Conditional reuse lemma.** Suppose inference is deterministic for a fixed configuration and input.
If a cache entry was produced by that function and the complete input and configuration match, substituting its vector preserves every score.

**Proof.** Equal arguments give equal function values.
Substitution in each dot product preserves the value and the deterministic tie order.
Hash collisions, forged entries and changes in numerical execution violate the premises.
A checksum detects accidental corruption and supplies no proof of origin.
We record the backend and numerical settings and compare cold and warm runs on fixtures.

Report and failure contract
---------------------------

We use a separate versioned ``git-analysis-v1`` envelope in JSON.
It contains resolved tree identities, selection and diff policy versions, the baseline, and optional history and retrieval sections.
The baseline is the comparison report that ``--compare`` produces for equivalent directory snapshots, embedded unchanged.
``--compare`` remains the command for directories.
We render Git comparisons in JSON, the terminal and standalone HTML.
CMD 0014 adds the HTML summary and technical views, including a bounded selection of co-change pairs.
CSV and NDJSON remain directory report formats.
Optional quality and attention results sit beside the JSON baseline and never enter it.
Each section states its status, coverage counts, limits reached and diagnostic codes.
History records the window and pair counts.
Retrieval records the embedding space, role templates, dimension, source and target spans and similarity.
We encode non-UTF-8 paths losslessly as tagged hex bytes in the Git sections.
For selection and the UTF-8 baseline we escape individual components using the prefix ``@ccm-hex-`` and preserve ASCII alphanumeric extensions.
We escape literal components starting with that prefix too, so the two names cannot alias.
We escape labels for terminal rendering.
We omit source excerpts by default.

For example, a query from a parser may retrieve an undeclared test.
The following fragment illustrates one outcome with invented values.

.. code-block:: json

   {
     "history": {
       "status": "complete",
       "window": {"commits": 200, "merges": 4, "over_bound": 0},
       "pairs": [{"source": "parser.rs", "target": "tests/tree.rs",
                  "joint": 3, "source_commits": 4, "target_commits": 10}]
     },
     "retrieval": {
       "status": "complete",
       "space": {"model": "embeddinggemma-2", "dimension": 768,
                 "template": "symmetric-v1"},
       "matches": [{
         "source": {"path": "parser.rs", "side": "right", "bytes": [40, 89]},
         "target": {"path": "tests/tree.rs", "side": "right", "bytes": [10, 76]},
         "score": 0.82
       }]
     }
   }

The reviewer can inspect the test and edit a future task model deliberately.
We give the score no probability interpretation.
We separate ``disabled``, ``complete``, ``partial`` and ``failed``.
A successful search with no matches yields an empty list.
A failed search has no ranked list.
We preserve completed baseline fields on optional analysis failure and exit with status 4 when requested optional work is partial or failed.
Status 3 keeps its meaning for pending checks and takes precedence, because the baseline governs acceptance; the envelope still records the optional status.
Status 1 remains the status for an error that prevents the baseline.
We refuse a baseline certificate when mandatory inputs are missing.

Backwards compatibility
-----------------------

Ordinary counting and directory comparisons require no model or network access.
We enable both Git and local inference in the default Cargo feature set for RC.2.
A source build with ``--no-default-features`` retains the smaller executable.
We require Rust 1.100 throughout the workspace and retain the standard allocator.
We keep semantic suggestions separate from baseline report fields and estimates.

The subcommand words ``diff`` and ``model`` become reserved.
We now scan these directories with ``ccm -- diff`` and ``ccm -- model``.
This breaks a public beta invocation, so the release notes must state it.
RC.1 omitted both adapters from its release archives.
For RC.2 we separate availability from execution.
We ship the two adapters on all six targets, but only explicit installation downloads weights and only ``--semantic`` requests inference.

Acceptance criteria and implementation status
---------------------------------------------

The following criteria guide evaluation of the adapters.
We continue to require independent retrieval measurements before considering automatic execution.

1. Compare Git results with equivalent directory snapshots on fixtures covering additions, deletions, renames, binary files and changed ignore rules.
   Include a newly added empty ignore file, a force-added ignored file, an LFS pointer, CRLF content and a repository whose configuration sets ``diff.renames`` and ``diff.algorithm``; that configuration must not change the output.
   Run the fixtures against the ``git`` command adapter and the gitoxide adapter, and time both on the largest CMD 0009 corpus with a root ignore change.
   Test shallow and blobless clones for a diagnostic, never a partial result labeled complete.
   Add staged comparisons and bounded co-change counts after revision comparisons agree.
2. Test the provider contract with a fake provider and test interrupted, corrupt and offline installations.
   Verify that switching models invalidates incompatible vectors.
3. Compare Candle with pinned reference outputs for code, queries, unequal padded batches and long inputs.
   Require matching token IDs and cosine similarity of at least 0.999 for each full-precision test vector.
   Include inputs longer than 1024 tokens to exercise the sliding attention radius.
   Repeat the comparison for each supported precision; reject float16.
   A cosine of 0.999 per vector does not fix a ranking near a tie, so also compare the first five targets on the ranking fixtures and report every difference.
   Record cold start, peak memory, throughput and executable size on supported targets before selecting a runtime.
4. Rank related code and tests on held-out changes.
   Compare recall at five results against lexical search, historical co-change counts and a file-name baseline that pairs ``parser.rs`` with test files whose names contain ``parser``.
   Compare the asymmetric and symmetric templates.
   Compare 256 and 768 dimensions and report time for cold and incremental indexing.
   Confirm that enabling retrieval leaves verification and cost unchanged.
5. Consider an external provider only after we specify endpoint selection, source disclosure and failure handling.

Measurements on Linux x86-64
----------------------------

We compared two Linux 6.12 trees after an edit to the root ignore file.
Both sides selected 82,405 files.
The command prototype took 17.88 and 15.92 seconds.
The native reader took 10.28 and 10.93 seconds with an empty PATH.
Its two JSON reports were byte-identical.
These are elapsed times on one machine, with no control for operating system disk caches.

We compared eight CPU float32 inputs against Transformers 5.27.1, including unequal lengths and a sequence longer than 1,024 tokens.
All token IDs matched.
Every cosine exceeded 0.999999 and the first five targets agreed in order.
We can repeat the comparison after installation.

.. code-block:: console

   $ cargo build --release --locked --features git,semantic
   $ target/release/ccm model install embeddinggemma-2
   $ cargo test --release -p ccm-candle --features runtime --test encoder -- --ignored

For a small retrieval experiment we used the production edits to ``budget.rs`` and ``amount.rs`` in Aje commit ``8dd7909``.
We kept twelve test files at their parent versions.
We labelled ``budgets.rs`` and ``reports.rs`` relevant for the first file, and ``decimal.rs`` and ``reports.rs`` for the second.
We measured the fraction of the two labelled paths in the first five results for each source, then took the mean.
Both prompt formats at both dimensions scored 0.75.
Jaccard similarity on lower-case word sets from edits and tests also scored 0.75.
So did joint change counts over 86 first-parent commits through the parent.
Substring matching on file stems scored 0.25.
This sample from a private project lacks independent labels and cannot establish a retrieval advantage.

On six Rayon threads the combined release executable occupied about 11.8 MB without weights.
The pinned assets total 1,521,090,253 bytes.
With an empty vector cache the native comparison took 40.10 seconds for 13 query and 81 document chunks, about 2.34 chunks per second including startup.
Peak resident memory was 2,662,204 KiB.
A second run reused all 94 vectors in 0.99 seconds at 369,016 KiB.
Both runs used an empty PATH and produced identical matches and the same baseline as a comparison without retrieval.
In separate trials 256 and 768 dimensions took 40.48 and 40.36 seconds from cold vector caches.
Switching to asymmetric queries with cached documents took 11.14 and 10.80 seconds respectively.
Before recommending automatic retrieval we still need independent evaluation on more changes and resource measurements on the other release targets.

Reproduction and proof coverage
-------------------------------

We use the Rust task runner pattern from Aje, another of our projects, and the existing CCM artwork generator.
With Lean 4.19.0, GuideDog and Cargo on PATH we run the following command from the repository root.

.. code-block:: console

   $ cargo xtask cmd13

The task regenerates both SVG files, checks ``GitAnalysis.lean`` and ``Evidence.lean`` in ``docs/cmd/proofs`` with warnings treated as errors, validates the registry and builds HTML and PDF.
The checked-in figures keep ordinary documentation builds independent of Lean.
The Lean file uses the standard library.

* ``candidate_complete`` proves the coverage implication of Lemma 1 for arbitrary context and selection types.
* ``least`` proves the induction principle for the least reachable set in Lemma 2.
* ``advisory_invariance`` proves Theorem 1 for lists of edges tagged by source.
* ``support_bound`` proves the numerator bound of Lemma 3 for finite lists.

We prove the remaining arithmetic on paper above.
The executable proofs concern the abstract definitions.
They do not verify the Rust implementation, Git object decoder or learned model.

Adversarial review and revisions
--------------------------------

We challenged the draft with the following cases on 2026-12-15.
Each case supplies a regression test for the proposed implementation.

**An unchanged blob becomes visible.**
A commit removes ``*.rs`` from a scoped ignore file.
A raw blob diff misses the newly selected parser.
We broadened candidate coverage in Lemma 1.
A changed language override can also reclassify a selected file without changing its bytes.
We rescan the affected scope for inventory totals and report reclassification separately from edits.
We never derive a complete inventory from the edit list alone.

**A suggestion masquerades as a declaration.**
With seed A and no declared edges, promoting a suggested edge from A to B puts B in the closure.
We require the application to assign the provenance tag and keep provider data out of the graph constructor.
In a temporary negative test we replaced the suggested tag with the declared tag in the Lean statement and its proof.
Lean rejected the proof because the new edge need not occur in the original relation.
The trusted tag assignment remains an implementation obligation.

**Identical vectors leak information across runs.**
Two repositories may share a blob while their path context, task prompts or permissions differ.
We isolate stores and validate tree membership.
Even within a project we test a rename, a deletion and a role change on warm indexes.
An old vector with the expected dimension can still belong to a different model.

**Partial history can look conclusive.**
A budget cut midway through a large commit could add the numerator without its denominator.
We accumulate a complete commit locally and publish all its counts together.
On exhaustion we stop before that commit and label the observed prefix.
We report observed counts only and suppress ratios for an incomplete window.
A root reached before the requested bound constitutes complete history.
We never treat a shallow boundary as a root.

**A benchmark can reveal its answer.**
A patch that edits both parser and tests gives the retriever the test names and updated test text.
For evaluation we query production edits alone and search the parent tree for existing tests.
We freeze history at that parent, hide the commit message and future edits, and remove duplicate patches across splits.
We use independently reviewed relevant test sets.
We report unavailable new tests separately.
For each query with a nonempty set of eligible relevant tests, recall at five is the fraction of that set returned in the first five distinct paths.
We average over queries, publish the denominator and count failed searches as zero.
We report paired differences per repository against each baseline.
We defer automatic retrieval until held-out results show a useful gain at an acceptable measured cost.

**A high score hides a behavioral change.**
Changing ``balance >= amount`` to ``balance > amount`` changes the equality case.
Even a perfect retrieval score cannot justify retaining a check or lowering an estimate.
We exclude automatic risk thresholds, intent gates and verification exemptions from this proposal.

**The command line already has a model.**
We separated the encoder flag from ``--model`` after checking the current parser.
New subcommands also collide with existing positional directories.
We dispatch only explicit subcommand forms and retain ``ccm -- diff model`` for literal paths.
We document the ambiguity of old multi-path invocations before release.
No fallback from an invalid analysis request may start a scan or an installation.

We challenged the revised draft again on 2026-12-15 against the code, CMD 0011 and the pinned checkpoint files.

**User configuration changes the answer.**
Gitoxide fills unset comparison options from Git configuration.
A user with ``diff.renames=copies`` or ``diff.algorithm=histogram`` would get different pairs and hunks from the same trees.
We now pass every option explicitly and test a fixture whose configuration sets both.

**The checkout is not the tree.**
With ``core.autocrlf`` or Git LFS, the bytes in the working tree differ from the blob.
Directory parity would fail for a reason unrelated to selection.
We now define the measured bytes as the stored blob and label LFS pointers.

**An empty file flips governance.**
Under CMD 0011 a directory with any ignore file is governed, and the name exclusions stop applying.
Adding an empty ``.gitignore`` above ``build/`` therefore selects files whose entries and rules did not change.
We now put the governed subtree into the candidate set.

**A budget breaks locality.**
If a file budget dropped files instead of failing, adding a file elsewhere could deselect an unchanged one, and A2 would fail.
The directory walker already fails on its budgets; we require the same of the Git path.

**Machine-local excludes.**
The directory scanner reads ``.git/info/exclude``, which no revision contains.
Two machines comparing the same revisions could select different files.
We now apply one copy to both sides and record its digest.

**A duplicate edge loses its tag.**
Theorem 1 holds for tagged rows, but endpoint-only deduplication could replace a declared row with a suggested one and shrink impact.
We now require the tag in every deduplication key.

**Prompt tokens are part of the mean.**
The pinned pooling configuration includes prompt tokens in the mean.
An encoder that masked them out would pass every finiteness check and still drift from the reference.
We now state the mask and test it through the reference comparison.

**There is no code-to-code prompt.**
The checkpoint's code retrieval prefix expects a natural-language query.
Our queries are changed code, so the template is an experimental variable, not a given.
Because the document form contains the path, we added a file-name baseline that may explain much of the measured recall.

**float16 fails quietly.**
The model card says float16 can produce degraded vectors that are still finite.
Our validator would accept them, so we exclude float16 and compare each precision with the reference.

**Near ties are not reproducible.**
Vectors that agree to a cosine of 0.999 can still reorder two targets with nearly equal scores.
A parallel reduction can do the same between two runs.
We now fix the summation order and compare the first five targets, not only vectors.

**Our own rules prefer the installed tool.**
The draft chose gitoxide without considering the ``git`` command, which our dependency rules prefer when it is reliable.
We compared the prototype with the in-process reader and retained only the native adapter.

Open questions
--------------

Which checkpoint and precision meet the measured memory and latency budgets on each target?
Does semantic retrieval improve on the best baseline enough to justify indexing?
Which template, asymmetric or symmetric, ranks related tests better, and how much of its recall does the file-name baseline already achieve?
How much of the measured runtime comes from model loading, tokenization and inference respectively?

Review history
--------------

On 2026-12-15 we reviewed the Candle and Transformers source and the Anahita crate boundaries.
The same day a second adversarial review checked the draft against the CLI parser, the directory walker, CMD 0011, the gitoxide documentation and the pinned checkpoint configuration.
Lean 4.19.0 accepts ``GitAnalysis.lean`` with warnings treated as errors; the revisions changed no proof.
We retain status 3 ahead of 4 and pair only exact content.
For duplicate contents we pair removed and added paths in raw byte order within each object identity.
The provider contract lives in ``ccm-ai``.
The existing cost scenario stays in ``ccm-core``.
The final review selected Gitoxide and added tests for unavailable objects, ambiguous merge bases and Git configuration independence.
The index has no tree ID until Git writes it, so we identify staged input by a digest of its ordered entries without writing an object.
A successful history prefix at a shallow boundary is insufficient for a complete result.
We require all objects needed by the baseline and distinguish an unavailable optional history from a failed comparison.

References
----------

* `Candle Gemma 4 text implementation <https://github.com/huggingface/candle/blob/e3e84bdddd7166561f862054a54a82fa49bde1b8/candle-transformers/src/models/gemma4/text.rs#L477-L649>`_
* `Transformers EmbeddingGemma 2 encoder <https://github.com/huggingface/transformers/blob/7244d1e8328506e650b7d40a28312dcf29d77594/src/transformers/models/embedding_gemma2/modeling_embedding_gemma2.py#L490-L564>`_
* `EmbeddingGemma 2 model card <https://huggingface.co/google/embeddinggemma-2>`_
* `EmbeddingGemma 2 checkpoint at revision f9972ac <https://huggingface.co/google/embeddinggemma-2/tree/f9972ac22e696a105c482202646979e33e4b5a1e>`_, including ``modules.json``, ``1_Pooling/config.json`` and ``config_sentence_transformers.json``
* `Jujutsu Git backend at d16ee1f <https://github.com/jj-vcs/jj/blob/d16ee1fc88a72c54142241b079a34bbf3b033bc0/git-backend/src/git_backend.rs>`_
* `Gitoxide 0.91.0 tree comparisons <https://docs.rs/gix/0.91.0/gix/struct.Repository.html#method.diff_tree_to_tree>`_

.. rubric:: Lifecycle event

::

   2026-12-15: prediscussion -> discussion. Assigned a permanent number and
   opened for discussion.
