# Stitch Studio: the spec

This is the agreement for what Stitch Studio is. Every build starts by reading
it, and every change is checked against it before Jordi sees it. If something
here is unclear, the answer is in Jordi's own words below, not in a guess.

Status: waiting for Jordi's approval. Nothing new gets built until she says yes.

## The purpose

Jordi makes custom jackets. She wants to digitize her own art like a pro,
within minutes. The programs that exist, ZigZag's own screens included, don't
fit how she thinks. Stitch Studio is Cricut Design Space simple on the outside
("Canva with stitching", a blend of Procreate and Illustrator), with ZigZag's
real stitch engine underneath.

She makes the decisions: which thread, which stitch, where a shape is split,
which way the stitches run, what sews first. The app does all the embroidery
engineering and keeps it out of her way. She never has to understand the
machinery to get a perfect stitch-out.

## The rules

1. **What she picks is what she gets.** A border she made satin is one satin
   border. The app never splits, changes or adds to her art unless she told it
   to. ZigZag's inner workings (columns, rungs, settings) never show on screen.
2. **Her SVG comes in exactly as she drew it.** Stacked in her order, same
   colours united, never broken up.
3. **ZigZag sews with its own defaults, plus only what she chose.** No hidden
   settings added by the builder.
4. **A tool works, or it isn't there.** Nothing that quietly does nothing, and
   nothing that shows up where it isn't needed.
5. **Every tool does one obvious thing,** the way it works in Cricut,
   Illustrator or Procreate. If it needs a paragraph to explain, the tool is
   wrong.
6. **"That doesn't make sense" means explain it or redo it, never delete it.**
7. **Before Jordi sees anything,** every tool is tested on her Nashville 1,
   zoomed in, on the real published page, then one clear screenshot is sent.
8. **The pancake stack.** The base colour is one whole, solid shape (the whole
   yellow "1"). Everything else is an addition sitting on top of it. The layers
   panel is the stack, and the machine sews it bottom to top. A layer on top
   can cookie-cut into the one under it. No bleeds are needed under pieces that
   sit on a solid base.
9. **The look matches Layer Studio:** Inter and Space Grotesk, teal accent
   #0e7c6f, tool rail on the left, rulers, layers panel on the right, zoom pill
   with Home. Minimal and modern; small controls are bare icons.

## How it's built

- A web page with ZigZag's real engine inside (built for the web from this
  repository's `web/` folder by GitHub on the `stitch-studio` branch). It can be
  installed from Claude as an app on her Mac.
- Same engine as Threadquarters. Engine fixes help both.
- Prototypes are published as artifacts so she can click around without
  touching anything else.

## The tools, in her words

**Import.** Her SVG comes in as stacked layers in SVG order: solid yellow base,
navy details, white windows, the white border ring on top with its existing
lip. Same colours are united automatically. Never broken up.

**Groups.** Like Cricut: drag things in and out of groups, mixed colours
allowed.

**Stitch type.** Chosen on the right side, from ZigZag's types.

**Fill (K).** Click any section to fill it with thread. Every line is a
boundary, like a paint bucket (this is "Boundaries").

**Satin helper.** Circles where satin can't work and says why. Auto-split
appears only there, and offers the fix: pink lines showing where to cut, one
press to make them walls she can still change.

**Cookie cut.** A shape can cut into the layer below, or sit on top. On top is
the default.

**Wall (Y).** Click a start point, click an end point: that is one wall, and the
tool lets go. Click on an existing wall's end to keep going. Every wall stays on
the shape, turns pink on hover, and can be switched between Wall and Slice.
Delete removes it and the shape heals.

**Slice (Shift+Y).** Same two clicks; the cut-off part becomes its own new
piece.

**Join (J).** Two sections of a shape lose the wall between them; separate
shapes become one.

**Align and Pathfinder.** All of Illustrator's.

**Angle (Z).** Picking a shape gives it a few handles (about 4) placed across
it, like little pen points, that she drags. The stitches blend between them.
She can click to add more. A slider on the right sets the overall angle.
Only her handles show, never ZigZag's internals, and nothing changes until she
drags. A handle only goes as far as ZigZag can sew.

**Views.** Thread, stitch lines, colour vector, outline.

**Quick sew.** Everything in one colour.

**Basic tools.** Inches or centimetres; W, H, X, Y; hoop and canvas size with
portrait or landscape; select (V), direct select (A), marquee, rotate, hand,
pen, rectangle, ellipse; Home goes back to 100%, centred.

**Border.** The bottom layer becomes an offset ring on top. Any shape can be
marked "This is a border", with a Width control like Cricut's offset.

**Delete.** The first press removes the stitching; the second removes the art.

**Everything added to a shape belongs to it.** Walls, cuts, angle handles and
start and end dots move and resize with the shape, and the stitches
recalculate.

**Esc.** Drops what she's doing (or what's picked) and keeps the tool in her
hand.

**Sewing.** Sew order follows the stack order (drag to reorder), with her
fabric preset (denim), automatic trims and lock stitches, and a stitch player
with the stitch count and time.

**Files.** DST export centred in the hoop, her own save file, a thread order
worksheet, a thread chart for her brand, and multi-hooping.

**Saved for later.** Smart sew order by closeness; inserting a piece in the
middle of a group.

## Never

- Never upload her designs to this repository: it is public. Her Nashville 1
  stays out of every commit.
- Never edit her original files; work on copies.
- Never push to repositories that aren't hers.
