# Visual directions (pick one; all avoid template/AI-slop palettes)

1. **Machined graphite + signal amber** (implemented in the demo shell):
   graphite `#16181c`/`#1e2127`, ink `#e8e6e1`, single accent `#d97a2b`
   (signal amber), semantic set for success/warn/danger kept in the
   warm quadrant; monospace for all live values. Feels like a bench
   instrument.
2. **Paper-white lab**: bone `#f6f4ef` surfaces, ink-teal `#0f5d5a`
   accent, signal-red reserved exclusively for destructive/firmware
   actions; high-contrast mode falls out naturally.
3. **Deep forest + brass**: moss `#1a211d` ground, brass `#b08d3f`
   accent, ivory text; strongest "premium hardware" vibe, needs the
   most contrast care.

Rules regardless: light + dark designed separately; WCAG 2.2 AA; custom
SVG controller art (ours, never traced); tabular numerals for live
values; motion on transform/opacity only, `prefers-reduced-motion`
respected. Fonts: self-hosted, subset, licence recorded in
docs/design/FONTS.md (pending selection — currently system stacks).
