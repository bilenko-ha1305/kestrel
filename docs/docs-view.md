---
title: Docs view
type: guide
parent: User guide
---
# Docs view

The **Docs** view (switch at the right of the repo tabs) shows every Markdown file in the repository as a
spec, doc or task, draws how they depend on each other, and opens the selected one in a reader.

## Using it

- **List (left):** filter by title or path, show or hide Specs / Docs / Tasks. Tasks show checkbox
  progress (`2/4`) or their `status`.
- **Graph (middle):** each file sits to the right of what it builds on. Drag to pan, scroll or pinch to
  zoom, **Fit** to see everything. Selecting a file highlights its chain and dims the rest.
  - solid line: declared dependency
  - dashed line: folder order (requirements → design → tasks)
  - dotted line: a link in the text
- **Reader (bottom):** the rendered Markdown, with **Depends on** / **Needed by** chips. Links to other
  docs open inside Kestrel. **Open** uses the default app; **Ask Claude** types a question about the
  file into the Claude terminal (without sending it).

The list rescans after git actions and Claude runs; ↻ rescans by hand.

## Which files

Every `.md`, `.markdown` and `.mdx` file that git tracks, or that is untracked but not ignored. Files in
`.gitignore` (like `target/` or `node_modules/`) are skipped. Large repositories stop at 2000 files.

## Spec, doc or task

1. Front matter `type:` (or `kind:`) wins: values containing *task, todo, issue, ticket, story, bug,
   chore, epic* → task; *spec, rfc, adr, design, requirement, proposal, prd, decision, plan* → spec;
   *doc, guide, readme, note, reference, manual* → doc.
2. Otherwise the file name: `tasks.md`, `todo.md`, `backlog.md`, `task-…` → task;
   `spec.md`, `requirements.md`, `design.md`, `plan.md`, `prd.md`, `rfc-…`, `adr-…` → spec.
3. Otherwise the folder: `tasks/`, `todo/`, `issues/`, `tickets/` → task; `specs/`, `rfcs/`, `adr/`,
   `decisions/`, `design/`, `proposals/`, `.kiro/` → spec.
4. Everything else is a doc.

The **title** is front matter `title:`, else the first `#` heading, else the file name.
**Status** is front matter `status:` (or `state:`). **Progress** counts `- [ ]` / `- [x]` checkboxes
outside code blocks.

## Dependencies

A file can point at another by **path** (relative to itself, or `/`-rooted at the repository),
front matter **`id`**, **title**, or **file name**. Titles and file names only count when exactly one file
has them.

### Front matter

```markdown
---
id: T-3
title: Sales reports
status: todo
depends_on: [T-2, Product search]
blocked_by:
  - ../specs/billing/design.md
---
```

Dependency keys: `depends_on`, `depends`, `dependencies`, `requires`, `blocked_by`, `after`,
`parent`, `implements`, `spec`, `specs`. Weaker "related" keys: `related`, `see_also`, `links`.

### Lines in the text

```markdown
Depends on: T-1, Checkout design
**Blocked by:** [Billing](billing.md), [[refunds]]
```

Lines starting with *Depends on*, *Dependencies*, *Blocked by*, *Requires* or *Prerequisites*,
followed by a colon. When the line has links, only the links count.

### Links

Any other Markdown link (`[text](other.md#section)`) or wiki link (`[[other]]`) to a file in the list is a
weaker "link" relation. Web links and in-page anchors are ignored.

### Folder conventions

Within one folder, as used by Kiro (`.kiro/specs/<feature>/`) and Spec Kit (`specs/<nnn-feature>/`):

`requirements.md` / `spec.md` / `prd.md` → `design.md` / `plan.md` / `research.md` → `tasks.md` / `checklist.md`

Each file links to the nearest earlier stage present in the same folder.
