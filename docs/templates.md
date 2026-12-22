# Document templates (Phase 4)

Templates are JSON documents with page size, margins, header, footer, styles, and blocks.

## Blocks

`text`, `rich_text`, `image`, `table`, `line_items`, `totals`, `signature`, `page_break`, `spacer`.

## Merge fields

Fields use `{{client.name}}`, `{{job.number}}`, `{{proposal.total}}`, and company branding keys. Filters: `currency`, `date`, `number`, `percent`.

Preview shows `[[missing:field]]` for absent values. Finalization fails when a required field such as `client.name` or `proposal.number` is missing.

## Conditionals

`show_if` is evaluated by the `formula` crate. Example: `[detail_level] = "lump_sum"` hides unit prices. Client templates never render internal cost, unit cost, or margin fields.

## Fonts

PDF output embeds Liberation Sans. License: SIL Open Font License 1.1, recorded in `crates/doc-engine/fonts/LICENSE-OFL.txt`.

## Seeded templates

Proposal (lump sum, phase, itemized), Contract, Change Order, Sub Work Order (prices masked), Purchase Order, and Invoice.
