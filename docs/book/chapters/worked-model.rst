A checkout change, calculated
=============================

We changed the price and the available stock.
How do we tell CCM that either change can affect checkout?

Open ``examples/book/checkout.ccm``.
It names four files as the parts of our project, called *artifacts*.
The two edited files, ``pricing.rs`` and ``inventory.rs``, are the starting points, or *seeds*.
Each has an ``edge`` pointing to ``checkout.rs``.
Following those edges explains why we check checkout even though its file stayed the same.

No edge leads to ``payment.rs``.
Our policy still requires a payment review on every change.
We call this a *standing check*.
We will see when an earlier review can satisfy it.

To write a model, we start with ``ccm-model``, a tab and the version number ``2``.
We separate fields with tabs and declare names before using them.
Lines starting with ``#`` are comments.

.. list-table:: Required checks in the example
   :header-rows: 1
   :widths: 42 13 45

   * - Check
     - Units
     - Activation
   * - Pricing contract
     - 1
     - Pricing is affected.
   * - Stock availability
     - 1
     - Inventory is affected.
   * - Checkout compatibility
     - 1
     - Pricing or inventory is affected.
   * - Combined checkout test
     - 3
     - Pricing and inventory are affected.
   * - Payment boundary review
     - 1
     - Always active.

In the model file a comma means "and", a semicolon means "or" and a dash means "always".
The units let us give the combined test three times the weight of the pricing check.
To turn units into hours, we need to know how long one unit of work usually takes.

Running the complete example
-----------------------------

.. code-block:: sh

   ccm examples/book/after --compare examples/book/before \
       --model examples/book/checkout.ccm

.. figure:: ../../shared/_static/cli-change.png
   :alt: Actual terminal report for the checkout comparison, including five checks, four pending checks, reusable payment evidence, and the development estimate.
   :width: 100%

   One change report connects file differences, affected parts, evidence, and resource assumptions.

The report lists two changed files and three affected parts.
Checkout is the third because it depends on both pricing and inventory.
Both changes together require all five checks, worth seven units.

The old pricing and checkout tests covered parts affected by this change.
We need fresh results for both.
The payment review still counts because it depends only on the unaffected payment code.
That satisfies one check worth one unit.

We now have four checks left.
They account for six units because the combined checkout test alone takes three.
CCM calculated this list from the model without running any tests.

Shared and joint work
----------------------

If we had submitted the two changes separately, we would have had to check checkout compatibility twice.
Together we check it once, saving one unit.
But changing both values at once also requires the combined test, which costs three units.
The extra test outweighs the saving by two units.

We leave the payment review out of this comparison because our policy requires it even when nothing changes.
Later we will derive the general rule for comparing the two ways of grouping work.

Behavior and evidence
---------------------

What can still go wrong?
Our model lists four outcomes.
Checkout can succeed, charge the wrong price, report the wrong stock level or time out during payment.
The payment review rules out the timeout under the assumptions of this example.
It tells us nothing about price or stock, so three outcomes remain possible.

The technical report expresses the number of remaining outcomes in bits.
Here each outcome has its own label, so the value is :math:`\log_2 3`, about 1.585 bits.
Before the changes, all three earlier results applied.
Together they left just one outcome, giving :math:`\log_2 1 = 0` bits.
This calculation can only distinguish the outcomes we listed.

Pricing the declared activities
-------------------------------

The review assumption is 0.25 hours for each affected artifact.
Three affected artifacts therefore contribute 0.75 review hours.
Six remaining policy units, at one human hour per unit, contribute six more hours.
At 100 USD per loaded hour, these human activities total 675 USD.

Implementation scope attaches to the two seed source files, which contain six program lines in total.
The 2026 profile prices their inferred Rust workload at about 0.74424 USD.
The additional agent check budget contributes 0.084 USD and one assumed hosted session contributes 0.03 USD.
With no additional repeat probability, the expected total is about 675.85824 USD, displayed as 675.86 USD.

The report rounds displayed components independently and rounds the total after summation.
A one-cent difference between the sum of displayed components and the displayed total can therefore occur.
The JSON report retains the underlying numeric components for reconciliation.
The quantities are useful because their origin is visible, not because the small example validates a general development forecast.
