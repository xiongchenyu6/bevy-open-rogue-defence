# How the picture is made

One direction for everything: **six named gates on one long road, painted by hand in warm key light, with
modelled figures that carry the same paint, an ink line and the light of the place.** Enemies are dark
bodies with hot orange glow, ours are bright with one colour per class, what is called is cyan, loot is gold,
danger on the ground is red-orange. The interface is ink plates with a bronze line and painted tiles.

## Places (`assets/places/<gate>/`)

A place is a painting on one quad, seen from a fixed parallel camera (yaw 30°, pitch 42°). It is 33 × 20.6 m at
4096 × 2560 and writes real depth, so figures walk behind parapets and towers and cast their shadows on it.

| file | what |
| --- | --- |
| `plate.mips.webp` | the painting |
| `gate.mips.webp` | the gate cracked, broken and fallen, laid over the painting |
| `height.webp` | height of every pixel |
| `aux.webp` | what is water, what sways, what the painted sun reaches |
| `place.json` | camera, light, lamps, lairs, where the road is lit, what drifts through the air |

The layout is the same everywhere, because the rules are: road half as wide as 4.9 m, door at x −5.2, lairs at
x 2.2 / 7.3 / 12.4 behind the parapet, outer towers at x 17. `tools/world/fort.py` builds these shared parts,
`kit.py` holds stone, wood, plants and water, `places/<gate>.py` the place itself, `<gate>.json` its words and light.

```sh
blender -b -P tools/world/place.py -- <gate> <raw> --draft          # a quick look
blender -b -P tools/world/place.py -- <gate> <raw> --samples 64     # four states, colour and data
python tools/world/paint.py <gate> <raw> <work> --out <out>         # paints over the render, writes the files above
```

`paint.py` calls an image model through `$PAINTER` and an enlarger through `$ENLARGER` (FLUX.2 klein 4B and
Real-ESRGAN were used). It paints in tiles over the render, so that every edge stays where the rules have it.
Names in Blender carry meaning: `water…` flows, `water_fall…` falls, `tree`, `grass`, `reed`, `banner`, `tent` sway.

## Figures (`assets/figures/`)

`<name>.fig` holds mesh, skeleton and moves, `<name>.mips.webp` the skin; its transparency is what glows by itself.
All people share the moves of `human.clips`. Who looks and moves how is the table in `src/game/figures/cast.rs`.

1. A picture of the figure (`FLUX.2 klein 4B`), made into a model (`TRELLIS.2`).
2. People get a skeleton with weights, beasts one of their own; `tools/cast/props.py` builds the bolt thrower and the banner.
3. `tools/cast/fig.py figure <name> <body.glb> assets/figures` packs it: `--glow colour:reach` marks what shines,
   `--lift` brightens or darkens the skin, `--clips` takes the moves out of the file, `@seconds` is when a blow lands.

A horde figure has about 5 000 faces and a 512 px skin, heroes and lords 10 000 to 13 000 and 768 px. `src/game/figures`
moves the bones on the processor and hands them to the shader in one texture, so that hundreds share a draw call.

## Effects

`src/game/fx` draws everything short-lived as quads in one mesh (`Mote`) and small solids in another (`Chip`). Bursts,
splashes, smoke and fire are film sheets (`assets/fx/books.webp`, made by `tools/fx/books.py`). Recipes for a
hit, a blast, a shock ring or a warning on the ground are in `fx/recipes.rs`; a warning always has the shape of the blow.

## Interface

- `assets/ui/kit.webp` + `kit.json`: plates, buttons, bars and card frames, drawn by `tools/ui/kit.py`.
- `assets/ui/tiles.mips.webp` + `tiles.json`: every picture on a card or button, one square tile each. What is on
  them is in `tools/ui/tiles.json`; `tools/ui/tiles.py list` writes the prompts, `pack` puts the pictures on the sheet.
- `assets/ui/portraits/<hero>.webp`, `assets/ui/places/<gate>.webp`: commanders and gates.
- `assets/fonts/text.ttf`, `title.ttf`: cut down to the characters the game uses. Run `tools/ui/font.py` after
  changing what the player reads; a test names the missing characters.

## Looking at it

```sh
cargo run --bin viewer  -- out/ cast:stone_warden,rift_sapper 120 10            # figures, effects (`fx`, `warn`), `gate:2`
cargo run --bin capture -- out/ 'size 844x390; touch; auto; wait 60; shot one'  # the real game, played by itself
```

Both draw without a window. `capture` without arguments prints its words.
