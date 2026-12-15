// Insight sections: the fused review ranking, duplication, risk signals, code evolution,
// Git changes, co-change history and semantic matches. Each section renders only when
// its analysis ran. The summary report shows the first rows; --technical shows all.

const SUMMARY_ROWS = 10;

const CHANNEL_INFO = {
  size: ["Change size", "lines added and removed by this change", "Git comparison"],
  churn: ["Churn", "commits that touched the file", "--evolution N"],
  rework: ["Rework", "percent of changed lines that were short-lived, restored or renamed back",
    "--evolution N"],
  duplication: ["Duplication", "code lines shared with an exact clone", "--quality"],
  risk: ["Risk signals", "weighted signals: high 8, medium 3, low 1", "--quality"],
  coupling: ["Coupling", "usual co-change partners left unchanged", "--history N"],
  semantic: ["Semantic", "near-duplicate regions found by embeddings", "--semantic"],
};

const SEVERITY_TONE = { high: "bad", medium: "warn", low: "affected", info: "" };
const SEVERITY_ORDER = { high: 0, medium: 1, low: 2, info: 3 };

// Rows to show: all in the detailed report, the first few in the summary.
function limitRows(model, rows) {
  return model.detailed ? rows : rows.slice(0, SUMMARY_ROWS);
}

function moreNote(model, total, noun) {
  if (model.detailed || total <= SUMMARY_ROWS) return null;
  return h("p", { class: "note", text: "Showing " + SUMMARY_ROWS + " of " + num(total) + " "
    + noun + ". Run with --technical for the detailed report." });
}

function pathCell(model, view, path) {
  const file = model.byPath.get(path);
  if (!file) return h("span", { class: "path" }, shown(path));
  return h("button", { class: "link path", type: "button", text: path,
    onclick: (event) => { event.stopPropagation(); view.file(file); } });
}

function gitPath(value) {
  return typeof value === "string" ? value : "hex:" + value.hex;
}

// A concern on the 0..scale integer scale as a short bar with its percent.
function concernBar(value, scale, title) {
  const share = scale > 0 ? value / scale : 0;
  return h("span", { class: "concern", title: title || "" },
    h("span", { class: "concern-bar", role: "presentation" },
      h("span", { style: "width:" + (100 * share).toFixed(1) + "%" })),
    h("span", { class: "concern-value", text: value ? Math.round(100 * share) + "%" : "-" }));
}

// ---------------------------------------------------------------------------------------

function renderAttention(model, view) {
  const a = model.data.attention;
  const section = h("section", { id: "attention" });
  section.appendChild(sectionHead("Review first", "Every analysis that ran, fused per file. "
    + "A higher score means more independent reasons to look. It is a pointer for review, "
    + "not a defect probability."));
  const active = a.channels.filter((c) => c.active);
  const chips = h("div", { class: "chips" });
  for (const c of a.channels) {
    const info = CHANNEL_INFO[c.name];
    chips.appendChild(h("span", { class: "chip" + (c.active ? " ok" : ""),
      title: c.active ? info[1] : "Not measured; add " + info[2],
      text: info[0] + (c.active ? "" : " (not run)") }));
  }
  section.appendChild(chips);
  const rows = a.files.map(([path, score, raw, concerns]) => ({ path, score, raw, concerns }));
  const columns = [
    { key: "path", label: "File", value: (r) => r.path,
      cell: (r) => pathCell(model, view, r.path) },
    { key: "score", label: "Fused", num: true, value: (r) => r.score,
      cell: (r) => concernBar(Math.round(r.score * a.scale), a.scale) },
  ];
  a.channels.forEach((c, i) => {
    if (!c.active) return;
    columns.push({ key: c.name, label: CHANNEL_INFO[c.name][0], num: true, narrow: true,
      value: (r) => r.concerns[i], cell: (r) => concernBar(r.concerns[i], a.scale,
        num(r.raw[i]) + " " + CHANNEL_INFO[c.name][1]) });
  });
  const table = dataTable({ label: "Files to review first", rows: limitRows(model, rows),
    sort: "score", columns, pageSize: model.detailed ? 25 : 0,
    onRow: (r) => attentionDetail(model, view, a, r),
    empty: active.length ? "No file shows any concern." : "No analysis ran." });
  section.appendChild(table.el);
  append(section, [moreNote(model, rows.length, "files")]);
  section.appendChild(h("p", { class: "note", text: "Each channel maps its raw count x to "
    + "w * x / (x + k) on a 0..1 scale; the fused score is 1 - product of (1 - channel). "
    + "The order of channels and any analysis that did not run cannot change it (CMD 0014)." }));
  return section;
}

function attentionDetail(model, view, a, row) {
  const body = h("tbody");
  a.channels.forEach((c, i) => {
    const info = CHANNEL_INFO[c.name];
    body.appendChild(h("tr", null, h("td", { class: "l", text: info[0] }),
      h("td", { class: "l", text: c.active ? num(row.raw[i]) + " " + info[1]
        : "not run (" + info[2] + ")" }),
      h("td", null, concernBar(row.concerns[i], a.scale))));
  });
  const content = h("div", null,
    h("p", null, "Fused concern ", h("strong", { text: Math.round(row.score * 100) + "%" })),
    h("table", null, h("thead", null, h("tr", null, h("th", { class: "l", text: "Channel" }),
      h("th", { class: "l", text: "Evidence" }), h("th", { text: "Concern" }))), body));
  const extra = fileInsights(model, row.path);
  if (extra) content.appendChild(extra);
  const file = model.byPath.get(row.path);
  if (file) {
    content.appendChild(h("div", { class: "actions" }, h("button", { class: "btn",
      type: "button", text: "Open file", onclick: () => view.file(file) })));
  }
  showDetail(row.path, "Why this file", content);
}

// Clones, signals and history of one file, for the detail panels.
function fileInsights(model, path) {
  const parts = [];
  const q = model.data.quality;
  if (q && q.status !== "disabled" && q.status !== "failed") {
    const index = q.files.findIndex((f) => f[0] === path);
    if (index >= 0) {
      const classes = q.clones.classes.filter((c) => c[1].some((o) => o[0] === index));
      for (const c of classes.slice(0, 5)) {
        const others = c[1].filter((o) => o[0] !== index).map((o) => q.files[o[0]][0] + ":"
          + o[1] + "-" + o[2]);
        parts.push(["Clone, " + num(c[0]) + " lines", others.join(", ") || "within this file"]);
      }
      for (const s of q.signals.filter((s) => s[0] === index).slice(0, 8)) {
        const rule = q.rules[s[1]];
        parts.push(["Line " + num(s[2]), rule[1] + " (" + rule[2] + ")"]);
      }
    }
  }
  const e = model.data.git && model.data.git.evolution;
  if (e && e.paths) {
    const p = e.paths.find((x) => gitPath(x.path) === path);
    if (p) {
      parts.push(["History", num(p.commits) + " commits, longest run " + num(p.streak)
        + ", +" + num(p.added) + " -" + num(p.removed)]);
      if (p.short_lived + p.restored) {
        parts.push(["Rework", num(p.short_lived) + " short-lived, " + num(p.restored)
          + " restored lines"]);
      }
      if (p.renames) {
        parts.push(["Renames", num(p.renames) + " (" + num(p.reversals) + " reversed): "
          + p.examples.map((x) => x[0] + " -> " + x[1]).join(", ")]);
      }
    }
  }
  return parts.length ? h("div", null, h("h3", { text: "Evidence" }), facts(parts)) : null;
}

// ---------------------------------------------------------------------------------------

function renderDuplication(model, view) {
  const q = model.data.quality;
  const section = h("section", { id: "duplication" });
  section.appendChild(sectionHead("Duplication", "Exact clones of at least "
    + q.clones.min_lines + " code lines, after whitespace is normalized. Comments and blank "
    + "lines are ignored."));
  const duplicated = q.files.reduce((sum, f) => sum + f[3], 0);
  section.appendChild(metrics(
    metric("Clone classes", num(q.clones.classes.length), q.clones.truncated
      ? "more exist; the list is capped" : "groups of identical regions", "primary"),
    metric("Duplicated code", num(duplicated), percent(duplicated, q.code_lines)
      + " of " + num(q.code_lines) + " code lines"),
    metric("Files analysed", num(q.analysed), "program source")));
  const rows = q.clones.classes.map((c, i) => ({ id: i, lines: c[0], occurrences: c[1],
    weight: c[0] * (c[1].length - 1) }));
  const place = (o) => q.files[o[0]][0] + ":" + o[1] + "-" + o[2];
  const table = dataTable({ label: "Clone classes", rows: limitRows(model, rows),
    sort: "weight", pageSize: model.detailed ? 25 : 0,
    onRow: (r) => cloneDetail(model, view, q, r), empty: "No duplicated code was found.",
    columns: [
      { key: "lines", label: "Lines", num: true, value: (r) => r.lines },
      { key: "count", label: "Copies", num: true, value: (r) => r.occurrences.length },
      { key: "weight", label: "Redundant", num: true, value: (r) => r.weight },
      { key: "where", label: "Locations", cell: (r) => h("span", { class: "places" },
        r.occurrences.slice(0, 3).map((o) => h("span", { class: "path", text: place(o) })),
        r.occurrences.length > 3 ? h("small", { text: "and " + (r.occurrences.length - 3)
          + " more" }) : null) },
    ] });
  section.appendChild(table.el);
  append(section, [moreNote(model, rows.length, "clone classes")]);
  return section;
}

function cloneDetail(model, view, q, row) {
  const list = h("ul", { class: "plain-list" });
  for (const o of row.occurrences) {
    const path = q.files[o[0]][0];
    list.appendChild(h("li", null, pathCell(model, view, path),
      h("span", { text: "  lines " + o[1] + "-" + o[2] })));
  }
  showDetail(num(row.lines) + " duplicated lines", num(row.occurrences.length) + " copies",
    h("div", null, list, h("p", { class: "note", text: "Extract the shared code into one "
      + "function or module when the copies must change together." })));
}

// ---------------------------------------------------------------------------------------

function renderSignals(model, view) {
  const q = model.data.quality;
  const section = h("section", { id: "signals" });
  section.appendChild(sectionHead("Risk signals", "Lexical patterns that often precede "
    + "security defects: dangerous calls, weak hashes, disabled certificate checks and "
    + "hard-coded secrets. They are pointers for review, not proven vulnerabilities; "
    + "secret values are never shown."));
  const counts = { high: 0, medium: 0, low: 0, info: 0 };
  for (const s of q.signals) counts[q.rules[s[1]][2]] += 1;
  section.appendChild(metrics(
    metric("High", num(counts.high), "code execution, deserialization, secrets",
      counts.high ? "bad" : null),
    metric("Medium", num(counts.medium), "commands, injection, TLS"),
    metric("Low", num(counts.low), "weak hashes and memory tricks"),
    metric("Informational", num(counts.info), "unsafe blocks to audit")));
  const rows = q.signals.map((s) => ({ file: q.files[s[0]][0], rule: q.rules[s[1]],
    line: s[2], column: s[3], label: s[4] }));
  rows.sort((a, b) => SEVERITY_ORDER[a.rule[2]] - SEVERITY_ORDER[b.rule[2]]
    || a.file.localeCompare(b.file) || a.line - b.line);
  const table = dataTable({ label: "Risk signals", rows: limitRows(model, rows),
    pageSize: model.detailed ? 50 : 0, empty: "No risk signal was found.",
    onRow: (r) => showDetail(r.rule[1], r.file + ":" + r.line, h("div", null,
      facts([["Severity", r.rule[2]], ["Rule", r.rule[0]], ["Matched", r.label],
        ["CWE", r.rule[3] ? "CWE-" + r.rule[3] : "-"], ["Hint", r.rule[4]]]))),
    columns: [
      { key: "severity", label: "Severity", value: (r) => SEVERITY_ORDER[r.rule[2]],
        cell: (r) => tag(r.rule[2], SEVERITY_TONE[r.rule[2]]) },
      { key: "title", label: "Signal", value: (r) => r.rule[1], cell: (r) => r.rule[1] },
      { key: "file", label: "Location", value: (r) => r.file,
        cell: (r) => h("span", { class: "path", text: r.file + ":" + r.line }) },
      { key: "label", label: "Matched", value: (r) => r.label, narrow: true },
    ] });
  section.appendChild(table.el);
  append(section, [moreNote(model, rows.length, "signals")]);
  return section;
}

// ---------------------------------------------------------------------------------------

function renderEvolution(model, view) {
  const e = model.data.git.evolution;
  const section = h("section", { id: "evolution" });
  section.appendChild(sectionHead("Evolution", "How the program files changed over "
    + num(e.window.commits) + " first-parent commits. Rework counts lines that were added and "
    + "removed again, or removed and restored; a reversed rename changes an identifier "
    + "and later changes it back."));
  const sum = (key) => e.paths.reduce((total, p) => total + p[key], 0);
  const flips = e.paths.filter((p) => p.reversals > 0).length;
  section.appendChild(metrics(
    metric("Commits", num(e.window.commits), num(e.window.merges) + " merges", "primary"),
    metric("Files touched", num(e.window.paths), "program files"),
    metric("Short-lived lines", num(sum("short_lived")), "added, then removed"),
    metric("Restored lines", num(sum("restored")), "removed, then added back"),
    metric("Rename reversals", num(sum("reversals")), plural(flips, "file") + " flip-flop",
      flips ? "warn" : null)));
  append(section, [commitChart(e)]);
  const rows = e.paths.map((p) => Object.assign({ name: gitPath(p.path),
    rework: p.short_lived + p.restored }, p));
  const table = dataTable({ label: "Files by commits", rows: limitRows(model, rows),
    sort: "commits", pageSize: model.detailed ? 25 : 0, empty: "No program file changed.",
    rowClass: (r) => (r.reversals ? "flag" : ""),
    columns: [
      { key: "name", label: "File", value: (r) => r.name,
        cell: (r) => h("span", null, pathCell(model, view, r.name),
          r.reversals ? tag("flip-flop", "warn") : null) },
      { key: "commits", label: "Commits", num: true, value: (r) => r.commits },
      { key: "streak", label: "Longest run", num: true, value: (r) => r.streak, narrow: true },
      { key: "added", label: "Added", num: true, value: (r) => r.added, narrow: true },
      { key: "removed", label: "Removed", num: true, value: (r) => r.removed, narrow: true },
      { key: "rework", label: "Rework", num: true, value: (r) => r.rework },
      { key: "renames", label: "Renames", num: true, value: (r) => r.renames,
        cell: (r) => r.renames ? num(r.renames) + (r.reversals ? " (" + num(r.reversals)
          + " back)" : "") : "-", title: (r) => r.examples.map((x) => x[0] + " -> "
          + x[1]).join(", ") },
    ] });
  section.appendChild(table.el);
  append(section, [moreNote(model, rows.length, "files")]);
  return section;
}

// Lines added (up) and removed (down) per commit, oldest on the left.
function commitChart(e) {
  const commits = e.commits.slice().reverse();
  if (!commits.length) return null;
  const width = 1000;
  const height = 160;
  const middle = height / 2;
  const most = Math.max(1, ...commits.map((c) => Math.max(c[4], c[5])));
  const step = width / commits.length;
  const bar = Math.max(1, step - 2);
  const scale = (v) => (middle - 6) * Math.sqrt(v / most);
  const chart = svg("svg", { viewBox: "0 0 " + width + " " + height, class: "commits",
    role: "img", preserveAspectRatio: "none",
    "aria-label": "Lines added and removed per commit, oldest first" });
  chart.appendChild(svg("line", { x1: 0, x2: width, y1: middle, y2: middle,
    class: "axis" }));
  commits.forEach((c, i) => {
    const x = i * step + (step - bar) / 2;
    const title = c[0].slice(0, 12) + (c[1] ? " " + new Date(c[1] * 1000).toISOString()
      .slice(0, 10) : "") + ": +" + num(c[4]) + " -" + num(c[5]) + " in " + plural(c[3], "file");
    const group = svg("g", null, svg("title", { text: title }));
    group.appendChild(svg("rect", { x, width: bar, y: middle - scale(c[4]),
      height: Math.max(0, scale(c[4])), class: "added" }));
    group.appendChild(svg("rect", { x, width: bar, y: middle, height: Math.max(0,
      scale(c[5])), class: "removed" }));
    chart.appendChild(group);
  });
  return h("figure", { class: "chart" }, chart, h("figcaption", null,
    h("ul", { class: "legend" },
      h("li", null, h("span", { class: "swatch", style: "background:var(--s1)" }),
        "Lines added"),
      h("li", null, h("span", { class: "swatch", style: "background:var(--s2)" }),
        "Lines removed"),
      h("li", { text: "Oldest commit on the left; bar height is the square root of lines." }))));
}

// ---------------------------------------------------------------------------------------

function renderGitChanges(model, view) {
  const g = model.data.git;
  const section = h("section", { id: "git" });
  const files = g.diff.files;
  section.appendChild(sectionHead("Git changes", "Stored Git objects compared without a "
    + "checkout: " + shortId(g.left_commit || g.left) + " to " + shortId(g.right_commit
      || g.right) + ". Edits are minimal line scripts; renames pair identical content."));
  let added = 0;
  let removed = 0;
  for (const f of files) {
    added += f.code_comment_blank[1].reduce((s, v) => s + v, 0);
    removed += f.code_comment_blank[0].reduce((s, v) => s + v, 0);
  }
  section.appendChild(metrics(
    metric("Changed paths", num(files.length), g.diff.unavailable ? num(g.diff.unavailable)
      + " beyond the edit bound" : "all edits computed", "primary"),
    metric("Lines added", "+" + num(added), "code, comments and blanks"),
    metric("Lines removed", "-" + num(removed), "code, comments and blanks"),
    metric("Renames", num(files.filter((f) => f.renamed_from).length), "identical content")));
  const rows = files.map((f) => ({ path: gitPath(f.path), kind: f.kind, from: f.renamed_from,
    plus: f.code_comment_blank[1][0], minus: f.code_comment_blank[0][0],
    hunks: f.hunk_count, lines: f.lines }));
  const table = dataTable({ label: "Changed paths", rows: limitRows(model, rows),
    sort: "plus", pageSize: model.detailed ? 50 : 0, empty: "No stored path changed.",
    columns: [
      { key: "path", label: "Path", value: (r) => r.path, cell: (r) => h("span", null,
        pathCell(model, view, r.path), r.from ? h("small", { text: " from "
          + gitPath(r.from) }) : null) },
      { key: "kind", label: "Kind", value: (r) => r.kind, cell: (r) => tag(r.kind,
        r.kind === "edit-limit" ? "warn" : "affected") },
      { key: "plus", label: "Code +", num: true, value: (r) => r.plus },
      { key: "minus", label: "Code -", num: true, value: (r) => r.minus },
      { key: "hunks", label: "Hunks", num: true, value: (r) => r.hunks, narrow: true },
      { key: "size", label: "Lines", num: true, narrow: true, value: (r) => r.lines[1],
        cell: (r) => num(r.lines[0]) + " -> " + num(r.lines[1]) },
    ] });
  section.appendChild(table.el);
  append(section, [moreNote(model, rows.length, "paths")]);
  return section;
}

function shortId(id) {
  return id ? String(id).replace(/^.*:/, "").slice(0, 12) : "-";
}

function renderHistory(model, view) {
  const hist = model.data.git.history;
  const section = h("section", { id: "history" });
  const shown = hist.pairs.length < hist.pairs_total ? " The page keeps the "
    + num(hist.pairs.length) + " strongest of " + num(hist.pairs_total)
    + " pairs; the JSON report lists all." : "";
  section.appendChild(sectionHead("Co-change history", "Files that changed together with a "
    + "changed file in " + num(hist.window.commits) + " earlier first-parent commits. "
    + "History suggests; it never adds a dependency or a required check." + shown));
  const rows = hist.pairs.map((p) => ({ source: gitPath(p.source), target: gitPath(p.target),
    joint: p.joint, share: p.joint / Math.max(1, p.source_commits) }));
  const table = dataTable({ label: "Co-changed files", rows: limitRows(model, rows),
    sort: "joint", pageSize: model.detailed ? 50 : 0, empty: "No co-change was observed.",
    columns: [
      { key: "source", label: "Changed file", value: (r) => r.source,
        cell: (r) => pathCell(model, view, r.source) },
      { key: "target", label: "Usually with", value: (r) => r.target,
        cell: (r) => pathCell(model, view, r.target) },
      { key: "joint", label: "Together", num: true, value: (r) => r.joint },
      { key: "share", label: "Share", num: true, value: (r) => r.share,
        cell: (r) => h("span", { class: "share" }, bar(r.share, 1), h("span",
          { text: Math.round(100 * r.share) + "%" })) },
    ] });
  section.appendChild(table.el);
  append(section, [moreNote(model, rows.length, "pairs")]);
  return section;
}

function renderRetrieval(model, view) {
  const r = model.data.git.retrieval;
  const section = h("section", { id: "semantic" });
  section.appendChild(sectionHead("Semantic matches", "Code and tests whose meaning is close "
    + "to the changed regions, found by a local embedding model (" + r.space.model + ", "
    + r.space.dimension + " dimensions). Matches suggest where to look; they prove nothing."));
  section.appendChild(metrics(
    metric("Matches", num(r.matches.length), "best regions per changed span", "primary"),
    metric("Queries", num(r.queries), "changed regions"),
    metric("Candidates", num(r.documents), num(r.cache_hits) + " from the vector cache"),
    metric("Skipped", num(r.skipped.length + r.unavailable), "regions over the token limit")));
  const rows = r.matches.map((m) => ({ source: gitPath(m.source.path), sb: m.source.bytes,
    target: gitPath(m.target.path), tb: m.target.bytes, score: m.score }));
  const range = (b) => " bytes " + num(b[0]) + "-" + num(b[1]);
  const table = dataTable({ label: "Semantic matches", rows: limitRows(model, rows),
    sort: "score", pageSize: model.detailed ? 50 : 0, empty: "No match was found.",
    columns: [
      { key: "source", label: "Changed", value: (x) => x.source, cell: (x) => h("span", null,
        pathCell(model, view, x.source), h("small", { text: range(x.sb) })) },
      { key: "target", label: "Related", value: (x) => x.target, cell: (x) => h("span", null,
        pathCell(model, view, x.target), h("small", { text: range(x.tb) })) },
      { key: "score", label: "Similarity", num: true, value: (x) => x.score,
        cell: (x) => h("span", { class: "share" }, bar(Math.max(0, x.score), 1),
          h("span", { text: fixed(x.score, 3) })) },
    ] });
  section.appendChild(table.el);
  append(section, [moreNote(model, rows.length, "matches")]);
  return section;
}

// Whether an optional analysis ran and left a result to show.
function ran(part) {
  return Boolean(part) && part.status !== "disabled" && part.status !== "failed";
}
