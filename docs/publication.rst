Building the CCM publications
==============================

The publication project lives under ``docs/conf.toml``.
We use the installed Guidedog CLI to assemble four mounts: the landing page, the HTML book, the PDF book, and the design catalog.
Guidedog owns reading, references, page generation, PDF source generation, mounted outputs, and final assembly.
The project contains no alternative website or book generator.

.. code-block:: sh

   guidedog ssg build docs --out docs/_build/site
   guidedog build html docs/book -W -n
   guidedog build pdf docs/book -W

Guidedog generates the PDF through its normal built-in Typst support.
The book configuration does not override that compiler with an external executable.
The separately installed Typst CLI is used only to regenerate SVG artwork and PNG previews.
The asset task checks for it before making changes and reports an Elm-style diagnostic with a concrete installation hint when it is unavailable.
A publication build from the prepared assets does not require that CLI.
The artwork imports CeTZ 0.3.4 for the cover.
Their Typst package cache is the standard Typst cache.

The complete site starts at ``docs/_build/site/index.html``.
The HTML book starts at ``docs/_build/site/book/index.html``.
The assembled PDF is ``docs/_build/site/books/ccm-book-en.pdf``.
Generated build trees are ignored by version control and source-limit checks.

Assets and screenshots
-----------------------

``assets/ccm-logo.svg`` is the canonical colored mark, with a monochrome variant beside it.
``tools/ccm-art`` projects their faces from voxel coordinates with the Rust standard library.
The same tool writes architecture, sequence, dependency, and resource-flow diagrams.
It adds no external crate dependency to CCM.

``docs/book/_templates/cover-art.typ`` draws the isometric lattice of modules and the closure of one change with CeTZ.
``book.typ`` supplies the actual cover, type hierarchy, page furniture, captions, tables, and code treatment.
``render-cover.typ`` exports the vector illustration, and ``cover-preview.typ`` renders the first page for the landing page.
A fixed integer hash chooses the dependency edges; the illustration contains no raster texture or random seed.

The CLI screenshots capture actual ANSI output from the executable against ``examples/book``.
A small Rust helper displays that output with the book's terminal palette, and a headless Chrome, Chromium, or Edge captures it.
The HTML screenshot is generated from CCM's own report for the same source and model.
The corresponding structured result is staged as ``worked-example.json``.
The preparation task also copies the catalog's supporting source references into the shared static tree so their links work in the standalone catalog and assembled site.

After changing any of these inputs we run:

.. code-block:: sh

   cargo xtask assets
   cargo xtask docs

This optional preparation task regenerates the assets, invokes the installed Typst CLI for SVG and PNG cover assets, builds CCM, captures screenshots, and invokes the installed Guidedog CLI for publication.
``--guidedog PATH`` chooses another installed Guidedog executable, and ``--no-pdf`` requests an HTML preview through Guidedog's mount builder.

The screenshots are committed, so a new machine does not need to capture them again.
We recapture them only when the terminal or HTML report changes.
The task looks for ``chromium``, ``google-chrome``, ``chrome``, or ``msedge`` on PATH, and then for Google Chrome, Chromium, or Microsoft Edge in the standard macOS and Windows locations.
``CCM_BROWSER`` names a browser explicitly, for example ``CCM_BROWSER="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"``.
When no browser is installed, the task says so, keeps the committed screenshots, and finishes the build.
``--no-screenshots`` keeps them even when a browser is present.
Fonts differ between systems, so a capture on another system can change the images slightly; we commit such changes only on purpose.
The ordinary publication command remains ``guidedog ssg build`` and works from the checked-in publication inputs.

``guidedog serve`` previews one project, such as ``docs/book`` or ``docs/cmd``.
It cannot preview the whole website: ``docs`` has no root document of its own, and the home page's ``mount://`` links resolve only when ``guidedog ssg build`` assembles every mount.
For a live preview of the assembled site we run ``cargo xtask site-serve``.
We can also use the aliases ``serve-site`` and ``serve``.
It builds the site, including the PDF book, with ``guidedog ssg build docs``, serves ``docs/_build/site`` at ``http://127.0.0.1:8000/``, and rebuilds when a file under ``docs`` or ``assets`` changes.
Guidedog caches the PDF, so a rebuild after an edit takes about a second.
``--port N`` chooses another port.
With ``--port 0`` the operating system chooses a free port and we print the resulting URL.
We add ``--preview`` to include withheld pages in the initial build and each rebuild.
``--no-pdf`` skips the PDF for faster rebuilds; Guidedog then leaves the site's PDF links as plain text, because there is no PDF to link to.
CCM measurement itself invokes none of these documentation tools.

The shared static tree includes a local MathJax SVG bundle so mathematical pages do not depend on a remote script.
Its upstream license and provenance are retained alongside the bundle.
No screenshot or illustration requires an external hosted image.
Building the site does not publish it to an external host.
