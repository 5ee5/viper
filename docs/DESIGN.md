# Viper visual design

## Brief
Subject: a snake that grows as it eats, crossing a board that wraps at the edges.
Audience: one desktop player. The design's main job is to keep the head, the
direction it's heading, the body and the three pickups readable at a glance, at about
20 px a cell. Everything else stays secondary.

The look comes from the subject's own grid: **a Roman floor mosaic**. Every cell
is a stone tessera set in grout, and the snake is a mosaic serpent laid one stone
at a time across the panel (the *emblema*). The outer ring of the board is the
panel's meander border. The serpent slips under it to come out on the far side,
which is why the board wraps. Food never lands on it, as in the C++ game.

## Tokens

| Name | Hex | Role |
| --- | --- | --- |
| Floor | `#57534D` | Around the panel; carved text sits on it |
| Grout | `#6E6A64` | Between the stones; dims the panel behind pause and results |
| Carrara | `#D6D8D3` | Empty stones (cool marble, not cream); text on the floor |
| Slate | `#3D4950` | The serpent's back |
| Ochre | `#C38A2C` | The serpent's diamonds and eyes, gilding, corner stones |
| Brick | `#9E3F2B` | The meander border |
| Ink | `#26221F` | Text and edges on marble |

Each stone's tone, size and placement varies a little, from a stable hash of its
cell, as hand-cut stones do. Slate, brick and ink all reach at least 3:1 on Carrara,
and Carrara text on the floor reaches 4.5:1. Tests check both.

**Pickups** differ by silhouette first and colour second. Each has an ink edge,
because several colours are close to the marble in brightness. They are listed in
point order, with the same odds as the C++ foods they replace:

| Points | Pickup | Shape |
| --- | --- | --- |
| 1 | Egg | ivory upright oval |
| 3 | Fig | purple teardrop on a stem |
| 5 | Grapes | green inverted cluster |
| 7 | Pomegranate | red round with a pointed crown |
| 9 | Fish | blue, swimming left, forked tail |
| 11 | Amphora | terracotta vase with handles |
| 13 | Aureus | gold coin with a rim and bust |
| 15 | Laurel wreath | green ring of leaves, open at the base |

**Type:** Domitian, an open (OFL) cut of Palatino from URW's Palladio, the same
design as P052. Its capitals come from Roman inscriptions. It is built into the
game, so it looks the same on every system, phones included. Bold is for numbers,
headlines and the chosen menu item. Regular is for labels and key help. The scale is
18 / 24 / 36 / 48, relative to the cell size. Labels are in sentence case. The only
capitals are the tiles of the title. The speed level is shown in Roman numerals,
I to X, because it really is a 1 to 10 scale. Scores stay in Arabic figures, so
they're quick to read.

**Layout:** the panel is centred, with a carved strip on the floor underneath. On
the left of the strip are score, best, mode and speed in columns. On the right,
under a "Points" label, the eight pickups sit in one row, each with its value. The
drawings name the pickups, so the legend doesn't spell them out. (Spelled out,
"Laurel wreath 15" alone was wider than its slot.) There are no boxes or cards; text
is left-aligned on the floor.

**On a phone,** held upright, the panel is turned a quarter turn anticlockwise, so it
stands 22 stones wide and 50 tall, at nearly the same stone size as on a wide screen.
The floor is the same, only seen from another side: the serpent starts low and heads
up the phone. VIPER breaks over two lines, VIP and ER, as inscriptions broke words
wherever the line ran out. The strip takes two rows under the panel: the stats, then
the pickups. The pause stone sits above the panel's top-right corner. Shrinking the
wide panel to the phone's width would halve the stones; giving the phone its own
taller board would make it a different game.

```
 ┌~~~~~~~~~~~~~~~~~~~~~~~~ meander band ~~~~~~~~~~~~~~~~~~~~~~┐
 ┊ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ┊
 ┊ ▫ ▫ ▪◆▪◆▪◆▪◆▶ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ 🍐 ▫ ▫ ▫ ▫ ▫ ▫ ▫ ┊
 ┊ ▫ ▫ ◆ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ┊
 ┊ ▫ ▫ ▪◆▪ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ▫ ┊
 └~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~┘
  Score   Best   Mode     Speed       Points
  42      58     Normal   IV          ◯1  ◯3  ◯5  ◯7  ◯9  ◯11  ◯13  ◯15
```

## Principles
- **The serpent is the one bold element.**
  - Its head is a separate spade-shaped stone, narrow at the neck and broad across
    the jaw. An ochre chevron points the way it's going, and it has two ochre eyes.
  - Every other body stone carries an ochre diamond. A stone id from the core keeps
    the markings fixed to the body as it moves, so they don't crawl.
  - The last three stones taper to the tail.
  - Everything else is quiet stone.
- **Structure carries information.**
  - The border is the wrap. The meander is drawn again over the serpent, so it
    visibly passes under the frame.
  - The speed numeral glows ochre for a moment when it goes up.
- **Motion answers actions.**
  - The head slides from the neck into each new cell, and the tail stone shrinks
    out of the cell it left.
  - Eating knocks a ring of stone chips out of the floor, and a small "+points"
    rises where the food lay.
  - On death a crack runs out from the collision across the stones, with a short
    shake. The death frame holds before the results.
  - There is no ambient motion.
- **The title is the one choreographed moment.** On launch, VIPER is laid in
  slate tiles across the empty panel in a quick left-to-right ripple. Each stone
  presses in proud and then settles. After that, the choices fade in below it,
  marked by the serpent's head.
- **Results are a tabula ansata,** a marble plaque with dovetail handles and fixing
  holes. It rises onto the dimmed floor with an incised double border and ruled
  guide lines. The rows are score, best, length, finds, best find (with its
  drawing), time and mode. A new best is picked out in gilt, as the letters of a
  dedication were.
- **Plain copy.** "The floor cracked", "Floor complete", "Press R to play again".
- Reduced motion (a menu switch, or `VIPER_REDUCED_MOTION=1`) turns off the shake,
  the head and tail slides, the title ripple and the slab's rise.

## Sound
The sound comes from the same courtyard. Everything is synthesized in code.
- **Music:** an original dance in D Dorian, 3/4 at 120, sixteen bars.
  - A lyre plucks arpeggios through Dm, C, G, F and Am. The B natural in G is the
    Dorian colour.
  - An aulos (two slightly detuned reeds with breath) carries the tune.
  - A frame drum plays a low "dum" on one and "tek" slaps after.
  - A sistrum shimmers on the eighths.
  - The layers build with the speed level: lyre from the start, aulos from II, drum
    from IV, sistrum from VII. Pausing or ending a run falls back to the lyre alone.
  - The tune ends each loop on a held note and a breath. The loop point sits inside
    that rest, because macroquad's mixer misplaces about 93 ms each time a loop
    wraps.
- **Effects** are stone and courtyard:
  - A stone tap for each turn. A step would be too busy at 55 ms.
  - A lyre pluck for each find, pitched up the Dorian scale from egg to laurel.
  - A buccina call for the laurel, a sistrum shake for a speed-up.
  - A crack with splinters over a frame drum for death, and a thud as the plaque
    lands.

## Rejected
- "Neon snake across a wrapped arena", the C++ game's tagline. Neon on black is
  the dark-plus-one-bright-accent default.
- Cream papyrus with a terracotta accent. It's the most common generated "ancient"
  look.
- Card-style HUD panels, and all-caps labels in Roman capitals. The capitals stay
  in the title tiles, where they're part of the mosaic.
- Letting the snake die at the border, which would make the frame a wall. The C++
  rule is that edges wrap, and the design shows why instead of changing it.
