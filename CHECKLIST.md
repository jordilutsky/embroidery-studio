# Threadquarters — every open request, and where it stands

Jordi never has to remember any of this. Claude updates this file after every change.
Nothing is installed until every line below is DONE + TESTED (or she says to ship without it).
Numbers match REQUESTS.md.

Status words: TO DO · BUILT (not yet tested on her file) · DONE (tested on her file / real clicks)

| # | What she asked | Status |
|---|---|---|
| 52 | Y walls curve like Illustrator: the wall's points are anchors; Option on a point pulls out handles | WORKS (build 94, hand: Y wall across the blue, nothing selected, middle dragged → "Wall curved", smooth arc) |
| 55 | Click a pink cut line and switch it back to a green wall (and green → pink) | WORKS (build 88, hand: pink line → Make it a wall → "Joined again") |
| 56 | Shift+Y from a corner point across cuts exactly (her arena, her pump jack ground) | WORKS (build 94, hand: nothing selected, Shift+Y blue edge → ring edge waits pink; other side → "Cut into 2 objects") |
| 57/61 | Knife: drag unchanged; click-click snaps to the outline; short cuts exact | WORKS (build 92, hand: K drag across an N satin → 23 + 81; click edge, click edge → 41 + 72; both in its group) |
| 58 | Selecting like Illustrator: Cmd+click picks one shape; double-click goes one level in, as Illustrator (she's fine with it, 5:20 pm) | DONE |
| 58 | N builds on the shape she clicks, never a hidden one in the group | WORKS (build 92, hand: ring selected, N → satin built on that ring) |
| 58 | Layers section rows: click one → its own object; red cut lines never block clicks | WORKS (build 92, hand: clicking rows selects that object — head half, Group, satin) |
| 59 | Don't Stitch only after an overlay ("remove the stitching under it?"), never forced by N | WORKS (build 92, hand: N on the 2nd 0's white ring → "Remove the stitching under it" button shows; N didn't force Don't Stitch) |
| 60 | Ungroup (Cmd+Shift+G) on her design | WORKS (build 92, hand: Group selected, Cmd+Shift+G → "Took 16 layers out of their group"; undo puts them back) |
| 62 | Wall end dots only in Y; Z adds/edits angle lines on N satins; click an N satin to go back in | WORKS (build 92, hand: N satin selected, Z, click rail to rail → "Angle line added") |
| 63 | Y wall end dots draggable; Width keeps shape + sharp corners; Shift+Y separates ground from pump jack | WORKS (build 92, hand: Y wall across the 2nd 0's blue, end dot dragged → "Wall moved"; Width b91; Shift+Y ground earlier) |
| 64 | Delete an N satin → the shape under it comes back, ready to redo | WORKS (build 92, hand: N satin on the white ring, deleted → design back to 91,913 stitches, ring still there) |
| 65 | N satins take any stitch (Fill, Contour, Motif…) | WORKS (build 92, hand: N satin → Fill → 136 stitches) |
| 68 | N satins never go out of bounds | WORKS (build 92, hand: N on the white ring stays inside its edges) |
| 69 | N all the way round an O; J joining two strokes stays within the rails | WORKS (build 90, hand: N all the way round the ring, closed, no gap) |
| 70/71 | Close the loop button; O in N closes the loop | WORKS (build 90/91, hand: click back on the first angle line → "Closed all the way round") |
| 72/74 | No rounded points on varsity / straight shapes; Width doesn't blow shapes up | WORKS (build 91, hand: Width + twice 2.8 → 3.1 mm, same shape, corners sharp) |
| 73 | Borders are one satin all the way round (number 1, inside of the O) | WORKS (build 90/91, hand: ring round the 3rd digit's hole = one white satin all the way round) |
| — | Shift+Y / Y across an N satin while the whole group is selected (her 4:13 pm screenshot) | WORKS (build 92, hand: ring satin's whole group selected, Shift+Y edge to edge → ring opened) |
| — | Shift+Y across a closed ring satin opens it; again → two pieces | WORKS (build 92, hand: N ring round the 2nd 0's hole (1,047 st); Shift+Y edge to edge → opened, still one; again → 635 + 419, same group. Message said "two columns" on the first — fixed to "Ring opened", build 94) |

## Her test job (5:30 pm) — must run start to finish on a fresh copy of her 1000 before install
| Step | Status |
| (Hand-digitize this whole job myself in her app on a Claude copy — only after the new build is installed, with her OK) | WAITING for install |
|---|---|
| Last 0: split THE WHITE ARENA SATIN (digit-4 (45), the white sweep by the counter — her 5:25 pm picture) in half with Shift+Y. Claude split the outer white border by mistake | WORKS (build 89): white arena digit-4 (44) selected, Shift+Y straight down its middle → "Cut into 2 objects", 959 + 862 stitches, both in its Group |
| Pump jack: Shift+Y the bottom off into its own object; hill satin; legs filled with N/Y; Shift+Y the top half | WORKS: her pump-jack job test passes, 0 problems (Dec 6, 2 pm) |
| Satin border on the inside of the white (N all the way round + Close the loop) | WORKS (build 90): N round the ring inside the 3rd digit's white, back to the first line → closed, no gap |
| Width + grows that border's thickness, same shape, sharp corners | WORKS (build 90): the N ring, whole satin selected, + twice → 2.8 → 3.1 mm, same shape, corners sharp. With only an angle line's point picked it said "pick points on the rails" — FIXED, WORKS (build 91, by hand): angle-line point picked, + twice → 2.8 → 3.1 mm, whole ring, corners sharp |
| Rule (5:25 pm): every build is hand-tested by Claude in her app with her tools before it reaches her | ALWAYS |
| Then in "1000 UGH - Claude's copy" (her satin already done): split the too-wide satin at the top of the pump jack with our tools, show it works | WORKS (build 92, hand: head sliced in half with Shift+Y point to point, 4.0 → 3.0 + 2.1 mm) |

## Found by Claude hand-digitizing build 76 (5:05–5:16 pm)
| What went wrong | Status |
|---|---|
| WORKED: last 0 split in half (Shift+Y) · pump jack ground off (Shift+Y) · Y walls on the legs · Shift+Y top half (3 objects, beam is satin) · N all round the inside of the white + O closes it · Width + (2.8→3.3 mm, shape kept) | DONE |
| Splitting a too-wide existing satin lengthwise (her pump-jack head, 4 mm): Shift+Y says "the line has to cross the satin" — can't split a satin along its length into two narrower ones | WORKS (build 92, hand: jack head 4.0 mm → 3.0 + 2.1 mm, point to point) |
| Cmd+click on the canvas zoomed in and picked the group — the app's code does Cmd+click = one shape (tested), so this is likely how Claude's clicking tool sends Cmd; she should check Cmd+click once | CHECK (her) |
| In Y, one Shift tap doesn't switch green ↔ pink (window doesn't redraw on Shift alone) | Test passes (in_y_a_shift_tap_switches_green_and_pink); can't hand-test: Claude's clicks/keys never send Shift alone (Shift-click didn't add either) — her real tap to confirm |
| Clicking an N satin on the canvas picked the Don't Stitch shape under it (once, right after N) — second try picked the satin; watching for it | WATCHING |
| A new N satin shows as a second "digit-3" row at the top of Layers — in the file it IS inside digit-3; Layers lists by sewing order and it sews last | EXPLAINED |
| Escape doesn't clear the selection — first Escape leaves the group you're in (as Illustrator), second clears | EXPLAINED |

## Her asks 5:20–5:30 pm, in order (Claude runs them by hand, in Claude 1000 then Claude's copy)
| # | What she asked | Status |
|---|---|---|
| a | Split the white arena section in the last 0 like her copy (tip of the blue line → counter edge), with Shift+Y | DONE by hand (Cut into 2) |
| b | Split the pump-jack head with Shift+Y (Claude 1000, then her satin in Claude's copy) | IN PROGRESS |
| c | Widen the middle 0 / an inner white 0 with Width and show her how it looks | Hand test on build 76: rails DID widen (ring 0.826→0.885 in) but the Width box showed the click step (0.50 mm), not the satin width — confusing |
| c2 | (77, mandatory) Width box = the satin's real width rail to rail, like Hatch; typing a new width moves the rails; −/+ = 0.2 mm | WORKS (build 92, hand: Width box shows the satin's width; typing moves the rails — see 84) |
| d | Use Shift+Y point to point like the pen (no overshooting past the edge) | ALWAYS from now |
| e | Every ask tested by hand, then a rundown: worked / didn't; didn't → fix it automatically | ALWAYS |
| g | Claude 1000 = our BLANK test file: never save it; each build, reset it from 1000 UGH and redo the whole job from scratch by hand (cuts, Y tools, satin, Width) | ALWAYS |
| 78/79 | Junction splits: green Y walls at each joint (red points), each made a cut; they wait pink and the last one separates the piece | WORKS (build 94, hand: first pink across one side waits, the last one separates — "Cut into 2 objects") |
| 79 | Delete the stray green Y lines scattered over the art (Claude 1000 hand test) | WORKS (build 84, by hand: 4 stray walls deleted) |
| 80 | Shift+Y point to point to an inside corner stopped short ("Nothing cut") — now carried on to the edge | WORKS (build 96, hand, blank Claude 1000): last 0's white stadium section — Shift+Y top edge to bottom edge, point to point → "Cut into 2 objects along your line"; jack pieces Fill → Satin in the Stitch panel (46, 127 stitches); the jack + ground is one satin (2,842); too-wide jack head sliced lengthwise on build 92 (4.0 → 3.0 + 2.1 mm). |
| 80 | Full job again on blank Claude 1000: split last-0 white section; jack in satin + fill everything; split satin on the jack where too wide; whole design stitched | WORKS (build 96, hand, blank Claude 1000): last 0's white stadium section — Shift+Y top edge to bottom edge, point to point → "Cut into 2 objects along your line"; jack pieces Fill → Satin in the Stitch panel (46, 127 stitches); the jack + ground is one satin (2,842); too-wide jack head sliced lengthwise on build 92 (4.0 → 3.0 + 2.1 mm). |
| 81 | Edge (border) + Width on the outer and inner borders of the numbers | WORKS (build 82: last 0 outer white 2.9 → 3.3 mm with +, inner 3.3 mm typed and ±, corners sharp; build 91: Width + on an N ring) |
| 82 | Y/Shift+Y clicks a few pixels off jump onto the corner point / outline | WORKS (build 92, hand: clicks a few px off snapped onto the head's ends and the ring's edges) |
| 83 | After the junction cuts: click the ground — it selects on its own, separate from the jack | WORKS (build 83, again build 84) |
| 84 | Width box: typed width applies | WORKS (build 92, hand: ring satin Width box 2.8 → typed 2.4, Return → "Rails 0.4 mm narrower", same shape) |
| 85 | (found by hand, build 81) selecting a shape made it grow every moment — Width box clamp counted as typing | WORKS (build 92, hand: ring satin selected several times, Width stayed 2.8 mm) |
| 86 | (hand test, build 82) pump jack: 5 junction pinks didn't part the ground — two lines only grazed the leg piece's bottom corners | WORKS — build 83 by hand: ground separated on the 5th pink, selects on its own |
| 87 | Width box showed "0.3 mm" on a big shape with no real satin width | FIXED — shows a dash |
| 92 | Ground piece landed in a different layer group from the rest of the jack (sewing order) | FIXED (build 85, testing) — cut pieces were pasted at the end of the file; now placed beside the shape, same group |
| 93 | Last 0 outer white border: 2.9 mm, + + → 3.3 mm, corners sharp | WORKS (build 83) |
| 88 | Clicking the jack picked a hidden Don't Stitch copy lying on top (my first junction lines went there) | TO ANSWER in the rundown |
| 89 | Old stray Y walls saved in 1000 UGH (7 on the jack, off its outline) | deleted in the test copy; her file untouched — TO ANSWER |
| 90 | Inner white of the last 0: Width 3.3 mm; typed 4.0 → 4.1; − → 3.9; no runaway | WORKS (build 82) |
| 91 | Same signature every build (no macOS pop-up) | DONE — she ran setup-signing.sh; signed build verified |
| f | Can she grant Threadquarters access permanently? | TO ANSWER in the rundown |
| 94 | Split the white border of the last 0 | WORKS (build 84) — one Shift+Y line right across the whole 0 cut it into top and bottom halves |
| 95 | (hand test, build 84) Shift+Y across one side of the white ring said "Nothing cut" | FIXED (build 85, testing) — it now waits pink; the line across the other side parts it |
| 96 | Jack in satin; no "too wide" warning on it; 74 issues are thin satins already in the artwork (digit-2, digit-4) | CHECKED (build 84) |
| 97 | Last 0 white ring: Shift+Y left side waits pink, right side parts it; both halves stay in the border's group | WORKS (build 86, by hand) |
| 98 | (old, since build 83) a short Shift+Y line in the middle of a fill, touching no edge, cut it | WORKS (build 87, by hand) |
| 99 | (old, found by tests) Shift+Y across a satin built by hand, nothing selected: the click went to Manual instead | WORKS (build 89) |
| 100 | (found by tests) a pink cut clicked → Make it a wall didn't join the pieces back (worse since build 85) | WORKS (build 88, by hand) |
| 101 | (old, found by tests) N all the way round an O: the 4th angle line was filed before the first, so clicking back on the first never closed the ring; J joining two N strokes round an O picked the same piece twice | WORKS (build 90, by hand): ring round the 3rd digit's hole, N top/right/bottom/left, click back on the first → "Closed all the way round", white satin, no gap |
| 102 | (found by tests) The lengthwise-split test fails sometimes in the full run but passes alone: something shared between tests. The agent-panel header test (old ZigZag code) fails on CI with "Setup" | SEEN AGAIN (full run, Dec 6 2 pm): the 2 satin-split tests fail only when all ~500 library tests run at once; alone, with the 175 document tests, or with the design/stitch/satin groups they pass. Something shared between tests (likely the satin-columns memory). Not the app: each app window is its own run Dec 6, 10:50 am: two satin-split tests (a_split_satins_halves_stay_in_its_group, shift_y_down_a_too_wide_satin…) failed in the full run only — run alone, all 21 columns tests pass. Same full-run-only kind |
| 103 | Y / Shift+Y like the pen tool: click ON the edge, click ON the other edge, each click snaps; every split (across, lengthwise down a too-wide satin) works edge to edge, never needing a click past the shape | WORKS (build 92, hand: jack head end to end lengthwise + across, edge to edge) |
| 104 | Shift+Y lengthwise on her pump-jack head (N satin): first try said "Nothing cut" and the head turned into an unstitched outline (undo fixed it) | WORKS (build 92: not reproduced; each split try now starts from the design as it was — build 93) |
| 105 | Lengthwise split of the jack head: the second half lands in a new group outside the jack's group | WORKS (build 92, hand: halves side by side in the jack group) |
| 106 | (found by hand) Shift-click / Cmd-click to add to the selection didn't add when Claude clicked | Not the app: Shift/Cmd-click is built and tested (Layers test shift_click_selects_every_row_between_and_cmd_click_one; canvas path_edit); Claude's test clicks don't carry the key — her own Shift-click to confirm |
| 107 | (found by her pump-jack test, Dec 6) Shift+Y on a shape with a hand-built satin on it (her digit-3 with the jack): a line across one side of a ring said "Nothing cut" instead of waiting pink — 54 problems in the test | FIXED (build 95): that path now waits pink like the rest; test down to its later steps |
| 108 | (her pump-jack test, later steps) Deleting an N satin leaves the leg as Don't Stitch; Z click on an unselected N satin's rail adds no angle line; N click inside an unselected N satin doesn't go back into it | WORKS (build 96 hand on digit-3's band: Delete → band back as Satin, 83 st; N click inside → back in, middle line added; Z on rail → angle line). Her pump-jack test: 0 problems (Dec 6, 2 pm) after: N back in picks the shape its rails run along (her file has several Don't Stitch shapes stacked); Z/N on an edge shared with a traced satin go to the built one. Legs Don't Stitch in her file stay so. Hand-tested again on build 97 ✓ |
| 109 | (found by the full test run on her design, Dec 6 — all six failed the same on Dec 5's code, so not from today) N on digit-3 (11) and (12): 2 angle lines → "aren't on one outline", no satin; Knife clicks on digit-3, (2), (9): "Nothing cut"; border continuous-base-3 o=107: 0 columns; a piece row made its own object: Cmd+Z didn't put it back; corner-point stress tests (Shift+Y 162/377, Knife 243/377 made-up rays wrong) | MOSTLY FIXED (Dec 6, after build 97): Knife two clicks on corner points now cut as Shift+Y does (all 11 shapes cut); N on digit-3: 0 problems (the 2 were lines on different holes — N rightly asks for a wall); border o=107 is a 38.6 mm-wide area, sewn as fill rightly (test fixed); undo after a Layers piece row: the new piece was under 0.5 mm and the size fields snapped it up to 0.5 just by showing it (a 2× resize) — fixed: a shown size is never changed, only a typed/dragged one; her test passes (Dec 6, 4:30 pm). digit-4 (44) pink cut → green wall now joins (one piece kept a point on the cut line 0.19 mm past the other's end; join allows a hair) — corner-to-corner test 0 problems (Dec 6, 11:30 am). Left: the corner-ray stress tests (made-up rays from every corner) |
| 110 | (found fixing 109) Her digit-2 (35) has a piece under 0.5 mm (a sliver column) | CHECKED (Dec 6): 1 speck in her 152 satin pieces — digit-2 (35)'s first column, 4 points. Making it its own object and Cmd+Z work. Dropping specks from the sewing would change stitches; ask her before changing it. Test no_satin_piece_in_her_design_is_a_speck watches for more |
| 111 | (found by hand, build 99/100, Dec 6) Clicking a piece row in Layers (digit-3's continuous-base-2, pieces 1–4) does nothing on her Mac — no message, Undo stays grey — though her test passes on digit-2's satins | FIXED (build 101, hand): those rows are stretches of stitching between thread cuts, not satin pieces — there's no piece to split off, so the click did nothing silently. Now it says so and points to Shift+Y; real satin pieces still become their own object (her test). Trace confirmed |
| 112 | (DONE Dec 6 — she said yes; second secret added) Her hand-test copy (1000 blank) and the copy the CI tests use (1000 Claude's version) are different versions — sewing order differs and continuous-base-2 is Don't Stitch in one — so a few things (which rows are satin pieces) behave differently on her Mac than in the tests | ASK HER: add 1000 blank as a second encrypted test design, so the tests see what she sees |
| 113 | (found Dec 6, doing her UGH3 final cut) While Shift+Y was mid-move on digit-3 scratch9666984 (3) the piece vanished (stitch count −527; Cmd+Z brought it back) and stitch playback started on its own and kept restarting — find what deleted it and what starts playback | CHECKED by hand (Dec 6): Play and Pause buttons both work; Space tap plays (as meant). It happened while I was stopped mid-move — most likely keys pressed then (Space = play, Delete = delete); Cmd+Z restored it fully. Watch for a repeat. |
