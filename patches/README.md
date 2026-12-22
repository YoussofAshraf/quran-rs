# Patched crates

## iced_graphics 0.14.0

`src/text.rs`, in `align()`: for a paragraph laid out on a single line,
upstream sets `needs_relayout = line.set_align(None)`, which discards the
`has_rtl` flag computed just above. A single-line right-to-left paragraph
then keeps its full-width cosmic-text buffer, cosmic-text right-aligns the
glyphs inside it, and iced places the paragraph's minimum-width box at the
alignment edge, so the line is drawn shifted right by the unused width and
its first words run off the edge. Multi-line paragraphs are unaffected.

The patch is `needs_relayout = line.set_align(None) || has_rtl;`. Everything
else is the published crate, unchanged. Drop this directory and the
`[patch.crates-io]` entry in `Cargo.toml` once an iced release carries the fix.
