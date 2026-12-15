When checks become necessary
=============================

A price change alone requires the checkout compatibility check.
A stock change alone requires it too.
Our combined checkout test is more expensive, so the example policy requires it only when both change.

The model expresses this difference with two separators.

* ``pricing.rs;inventory.rs`` means either file is affected, or both.
* ``pricing.rs,inventory.rs`` means both files are affected.

Each check :math:`q` has a nonnegative weight and a collection of conditions called *trigger terms*.
All parts in a term must be affected.
Any one complete term makes the check necessary.
In logic this is an OR of ANDs, called positive disjunctive normal form.

Let the trigger family of q be T(q).
The check is active when at least one term is contained in the affected closure.

.. math::

   q\in O(S)\quad\Longleftrightarrow\quad
   \exists t\in T(q):t\subseteq D(S).

A term with no parts is always satisfied.
We write it as a dash in the model to mark a check we always require.
A check with no terms at all would never become active.

Why positive activation matters
--------------------------------

Suppose we enlarge S to T.
The closure law tells us that D(S) is contained in D(T).
Any trigger term already contained in the smaller closure remains contained in the larger one.
Active checks are therefore monotone under added seeds for a fixed graph and trigger model.

Define required demand as the sum of active check weights.
The runtime uses checked nonnegative integer policy units; the algebra also makes sense for arbitrary nonnegative real weights.
Within the supported integer range, its reported weight sum is exact.

.. math::

   R(S)=\sum_{q\in O(S)}w_q.

Nonnegative weights preserve monotonicity of this demand.
The statement would fail for an activation language with arbitrary negation or for a sum containing negative weights.
Those alternatives can be useful in another model, but they need different laws.
The implementation does not quietly adopt them.

Alternatives and conjunctions
-----------------------------

Checkout compatibility has two singleton terms: pricing and inventory.
Either edit activates it.
The combined checkout test has one two-member term containing both parts.
It activates only after the combined closure contains both.
These declarations distinguish shared work from newly joint work without guessing from source size.

A larger trigger is not necessarily a larger check weight.
The author can give a small joint check a weight of one and a broad standing review a weight of ten.
The units encode a declared policy scale.
They remain separate from counts of source files, minutes, tokens, or dollars.

Evaluation visits trigger terms and their memberships against the closure's seen vector.
It accumulates active indices and checked weight sums.
The model bounds total memberships so a compact-looking input cannot conceal unbounded conjunction work.
An overflow is a diagnostic rather than a wrapped total.

From necessity to completion
----------------------------

An active check is necessary under the model.
It is not necessarily unfinished.
Evidence can already support it, and that evidence can either survive or be invalidated by the current change.
The distinction between active and pending is the reason we need a certificate calculus rather than a list of tests.

The checkout example activates seven units of checks.
The surviving payment review supports one of them.
We therefore see seven required units and six pending units.
The difference is meaningful only because the report names the evidence and its support.
A bare total could not explain whether the reduction came from reuse, omission, or an arbitrary discount.
