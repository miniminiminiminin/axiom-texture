# The gene language

One material is one text file, `NAME.gene`. A line is a gene, and genes are expressed from top to bottom: the card runs each of them in every cell of the
sheet before it goes on to the next. Colour, height, roughness, metal and the rest come out **together**, so they agree. Lengths are millimetres of the
real thing, angles are degrees, colours are `#rrggbb` as a screen shows them.

```
# Sand on a slab. A line that begins with this sign is a comment, and so is what follows one further on.
ground colour #8d8577 rough .8                       # what every cell is born with
gene damp noise 60 oct 5 curve .45 .60               # a cloud 60 mm wide, sharpened; `damp` is now a signal
gene dark is damp stain #6b6257 rough .4             # read it again: darker and glossier where it is damp
gene sand cells 1.2 dome share .4 when damp .5 .1    # round grains, only where it is dry
  height .3 colour #b9a27c to #e0cfa8 by piece       # an indented line goes on with the one before it
with dust .5                                         # the genes of dust.gene at half strength
```

## Lines

| Line | What it does |
|---|---|
| `from OTHER` | Begin as another genome. A gene of the same name written again replaces it |
| `ground ...` | The state every cell is born with; only products (below) |
| `gene NAME PROCESS SIZE ... words` | A gene |
| `with POOL [amount]` | Take in all genes of another genome, turned to that strength. Written for it: `dust scratched grimy lichened mossy seamed frayed` |
| `without GENE` | Leave one out |
| `without aged` | Every genome gets the genes of `aged` by itself: fine grain, dirt in the lows, wear on the highs. This keeps them off, for what is new, liquid or shines |

Read but not grown into maps, for a renderer or a mesh: `form ...`, `bears ...` (things that stand on the surface), `clear INDEX r g b [parts]` (glass),
`waves ...`, `relief pits|facets|fibres WIDTH SLOPE`, `hair ...`. A program finds them in the `Genome`.

A gene's name is a **signal** from 0 to 1. Later genes read it with `when NAME a b` (switched on between a and b), `is NAME`, `by NAME`. A signal has to be made
before it is read. A name can also be a **dial**: `rust dust=0.4 pit=0` turns a gene or a pool up, down or off from outside.

## Processes

| Process | Pattern, 0 to 1 |
|---|---|
| `fill` | 1 everywhere; for use with `when` |
| `noise X [Y Z]` | Clouds. `oct 7` how many widths, `gain .62` how strong the fine ones are (.5 soft, .75 rough), `ridge 1` crests |
| `cells X [Y Z]` | One body to a seed: `dome` round dots (the default), `border` distance to the border, `number` a number to each piece, `facet` leaning faces, `scoop` hollows, `plane` the sharp faces of broken stone. `oct` breaks pieces again, `share` how many there are, `vary` how different in size, `gather` how much they crowd (.8), `jitter` |
| `rings X`, `layers X`, `wave X` | Growth rings round the upright axis, layers, an even wave. `vary` differing widths |
| `weave X Y` | Threads. `over 1 1 1` plain, `over 2 2 1` twill, `over 4 1 2` satin; a fourth number turns the slant round (herringbone). `twist` the strands |
| `strokes X` | Scratches and fibres. `wide` mm, `way` degrees, `loose` 0 to 1, `share`, `vary`, `bend` |
| `split X` | Cracks as things break: in two, and each part again. `wide deep loose` |
| `bloom X Y R` | Flowers laid out with a compass, one every X by Y mm (0: a single one), R mm to the tips. `petals N depth`, `way`, `over .5` offsets every other row, `bend` |
| `grow X [Y] KIND` | **Nobody draws it.** Cells settle it among themselves; see below |
| `is S` | A signal again, through another curve |
| `outline S LEVEL WIDTH` | A band so many mm wide along the line where S passes that level. Copy a live channel first: `gene old is height` |
| `blur S MM` | A signal smoothed |
| `stands S MM HEIGHT` | Over .5 where S is higher than all round it, below where it is lower. `stands height 4 .4` finds rims and hollows |
| `run S MM` | What a signal leaves as it is carried along `way`; `sway` |
| `spread S MM [through T] ragged R` | What creeps from where S is, fast through some ground and slow through other: rust, moss, a stain |

Most of them also take `warp STRENGTH SIZE` (pushed about), `tilt A B`, `at X Y Z`, `seed N` (the same seed, the same pattern), `flat` or `solid` (drawn on the sheet
or cut out of a volume), `coil P`, `fan N`, `folded`, and `deflect S X Y Z`: read the pattern where S pushes it, by so many mm. Give two layers of a finish the
same `deflect` and they bend together, as rings and pores do round a knot.

### `grow`: patterns neighbours agree on

A formula knows only its own place. What grows makes room, forks, ends and meets. Keep broad patches to `noise` and `cells`, and grow the grain that has to fit.

| Kind | Grows | The signal is 1 |
|---|---|---|
| `lines` | grain of leather, ripples, fingerprints | on the crests |
| `spots` | pores, knobs, blisters | on top of each |
| `net` | a soft net | on its threads |
| `furrows` | sharp straight furrows where settled cells meet: hide, scales | in the furrow |
| `cracks` … `wide MM` | mud and glaze that shrink and tear. Old cracks are long and wide, young ones stop at them. X is the size of a plate | in the crack |

`X` is the width of the pattern, `Y` stretches it along `way`. `loose` 0 to 1 how far the way wanders (.25), `vary` how different in size (.35), `jitter`, `turns N`
(36; 60 for cracks), `seed N`. `oct N gain G` grows it again at half the width and G of the strength, lying as the first lies: no real surface has one width only.

Earlier signals shape it: `wider S 2.5`, `along S`, `across S`, `when S a b`. `near S k` and `avoid S k` draw it to a signal or keep it off; `noise`, `cells`, `rings`,
`layers`, `wave`, `weave`, `strokes` and `split` know those two as well.

A pattern needs at least 2.5 texels to its width, and a further generation 3.5. What is finer is left out and named: `Maps::left_out`, or `left out` on the command line.

## From pattern to surface

- **Curve.** `curve A B` goes from 0 at A to 1 at B, soft at both ends; A above B turns it over. `ramp A B` is straight. `steps N curl` makes sheets on sheets.
  `waves N`, `power P`, `much M` (strength). `ragged 0..1` ends it in grains instead of mist, and covers as much as before. `is`, `stands` and a `noise` that changes colour or gloss have .5
  by themselves: write `ragged 0` for a smooth slope, a glaze or a liquid.
- **Switch.** `when S a b`, up to three.
- **Colour.** `colour #` covers, `stain #` multiplies (most stains on pale things). `to # by S` picks between two colours by a signal, `by piece` by the piece.
- **Shape.** `height MM` adds, `level MM` fills up to a height, `hole 1` cuts through.
- **Surface.** `rough`, `metal`, `soft` (light spreads in it), `coat` and `coat_rough` (varnish, glaze, wet), `fuzz` (short fibres), `brushed` (-1 to 1), all 0 to 1.
- **Light.** `film NM` (a thin film's colours), `glow N` (times brighter than white paper), `deep MM` (how far light goes inside), `through` (how clear, of clear things).

**Signals that are there from the start:** `height red rough metal soft coat fuzz film glow` (how the cell is now), `x y z` and `across along` (0 to 1 over the sheet), `off` (from its middle
line), `rim` (cm to the border), `axis` (from the middle), `up` and `edge` (1 and 0 on a flat sheet).

## Learned the expensive way

- Colour needs a cause. Marks strewn evenly read as noise at once: crowd them in lows, on crests, under drips, and leave the rest quiet.
- One width reads as worms or beads. Give `grow` generations and `noise` many octaves.
- Furrows that are all as deep are a net drawn over plastic. Let `vary` thin them out.
- Wear takes finish and grain together, in ragged flakes on the crests. Use `near` and `avoid` for dirt and dye more than for wear.
- The largest and the smallest shape should be twenty times apart, with a sharp edge beside a worn one.
