---
name: openctx-author
description: Create, update, retire or validate project rules in an Open Knowledge Format bundle that openctx reads. Use when a rule, policy or procedure must be written down, corrected, replaced or checked. Use openctx-workflow to find and apply existing rules.
compatibility: A host with shell access to openctx 0.1 and write access to the bundle.
---
# Write project rules

1. Find the bundle roots in openctx.toml. If the file is missing, preview
   openctx init with --dry-run and ask before running it. Look for an existing rule with
   openctx search and --all-statuses. Update that rule instead of adding another.
2. Write one rule per Markdown file. Avoid the reserved names index.md and log.md.

   ```markdown
   ---
   type: Rule
   title: Refund windows
   description: How fast cleared funds go back to the customer.
   x-openctx-paths: ["src/refunds/**"]
   x-openctx-requires: ["/rules/journal.md"]
   x-openctx-owner: payments
   ---
   Return cleared funds within seven days.
   ```

   - type is mandatory. A file without it is not a rule.
   - x-openctx-paths lists globs of the code that the rule governs. Paths start at
     the directory of openctx.toml. Without this key a changed file cannot find the rule.
   - x-openctx-requires lists rules that must always arrive together with this one.
   - x-openctx-roles lists roles that should see the rule earlier.
   - title, tags and the body are searched as text. Use the words of a typical task.
3. State only what a source supports and list it in sources. Ask when a fact is
   unknown. Never add a verified entry for your own text. Record a human: entry only
   when that person confirmed the content and gave you the identifier to use.
4. Keep a rule short enough to arrive whole. Split unrelated obligations into files.
5. Mark unfinished text with status: draft. To retire a rule, keep its file, set
   status: deprecated and point superseded_by to the replacement. Set stale_after
   only for a known review date. By default openctx leaves out drafts and stale rules
   and answers a retired name with its replacement.
6. Run openctx check. Fix each error and explain each warning that stays.
   Run openctx pack with --path set to a governed file and confirm the rule arrives
   whole. Run openctx impact with --path set to the rule file and review each rule
   that depends on it.
7. Describe the code on the main branch. When a rule follows from a code change,
   update it after that change is merged, in a separate pull request or a later CI
   step. Leave the edit for human review.
