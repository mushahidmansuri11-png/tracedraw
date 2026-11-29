# Pattern Maker

Object > Pattern Maker... (`pattern_maker.rs`) repeats the selected objects
(the motif) as copies, for decorative panels, jali screens and borders in
laser and CNC work. The motif stays; the copies are added on the active
layer in one undo step, "Pattern Maker".

- **Grid**: columns and rows of copies, a gap (mm) between them. **Half
  drop** shifts every second row by half a cell (brick and diamond tiles).
  The first cell is the motif's own place and gets no copy.
- **Border**: copies one spacing (mm) apart round the edges of the
  selection's box, so a motif makes a frame. **Turn to the curve** turns
  each copy to its edge.
- **Along curve**: copies one spacing apart along the open curve selected
  with the motif (the box's edge when there is none), turned to follow the
  curve when **Turn to the curve** is on.

Convert the finished pattern to curves with Object > Convert Outline to
Object. At most 2000 copies. Tests: `pattern_maker::tests`.
