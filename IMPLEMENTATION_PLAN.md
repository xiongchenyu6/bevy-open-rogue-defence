# Upgrade to a game that looks and plays like a finished one

Direction: six named gates on one long road. Each is a painting of a real place, seen from one fixed
angle, that knows its own heights; heroes, summons and monsters are 3D figures with painted skin, an
ink line and the light of the painting. What the picture shows is what the rules do.

## Stage 1: One slice at final quality
**Goal**: Chapter 1 (the mountain pass) with one hero (storm savant), three enemies, the gate in four states, the new effects, the core of the HUD and sound.
**Success Criteria**: At 1280x720 the painting fills the frame; hero and enemies are at least 11% of the picture height; every blow lands where and when it is seen; killed enemies fall and dissolve; the fallen gate matters; 300 figures and 1000 effects stay under 8 ms a frame on the CPU.
**Tests**: camera never shows the edge of the painting and never loses the hero; a blow lands at the moment the rules say; figures walk as fast as they move; bounds of the hero agree with the painted walls; gate hits are single blows of the same strength per second as before.
**Status**: In Progress (figures, painting, effects and interface are in the game; open: measured frame time, sound)

## Stage 2: The whole cast
**Goal**: 12 heroes, 12 enemies, 5 bosses, 3 camp leaders, 5 summons as figures of one family with their own moves; every skill, relic and boss attack drawn by the new effects; loot that flies to the hero.
**Success Criteria**: Nothing of the old models, pose formulas and effect meshes is left; a class is recognised by silhouette alone; danger is shown on the ground before it hurts.
**Tests**: every look, clip and skin named in the code exists and loads; every skill and boss action leaves a visible effect in the capture scenarios.
**Status**: In Progress (13 of 35 bodies are own, the others wait for the graphics card)

## Stage 3: Six places and one interface
**Goal**: A painted place per chapter with its own light; campaign map, hero draft, cards, bonds, equipment, camp and shop panels, settings, victory and defeat in one style; phone layout.
**Success Criteria**: No text over text, nothing covers the fight, every control has a tooltip or a preview, touch targets of 44 px or more, one language per screen.
**Tests**: layout checks at 1280x720, 2560x1080, 844x390 and 390x844; localisation tests.
**Status**: In Progress (interface done, 3 of 6 places painted)

## Stage 4: Rules and balance
**Goal**: Spawns and pacing that make a fight; win rates against a target curve; useless and overpowered cards fixed.
**Success Criteria**: A player who acts (the pilot in `src/game/pilot.rs`) and trains with what he earned wins gate 1 in about 90%, gates 2 to 5 in 60% to 80%, gate 6 in about 50% of the battles; no commander is more than 15 points off; whoever only stands there loses from gate 2 on; battles are lost at any time, not only in the first third.
**Before**: 72 battles of the old game with its own greedy bot: gates 1 to 4 6 of 6 alive after 24 minutes with 0 to 0.2 lives lost, gate 5 3 of 6 lost at 13 minutes, gate 6 3 of 6 lost between 6 and 13 minutes; who was alive after the twelfth wave could not lose any more. Standing still lost everywhere, after 1 to 6 minutes.
**Tests**: `tools/balance.py` over seeds, commanders and gates; unit tests for each changed rule.
**Status**: In Progress (foes and wall follow a measured curve; the full sweep is open)

## Stage 5: Review and second pass
**Goal**: An independent critic judges recordings and play; its findings are fixed; documents, licences and checks describe the new state.
**Success Criteria**: Every finding is fixed or named as open; `cargo test`, clippy and fmt are clean; no unused asset or document is left.
**Tests**: full test suite, wasm build, asset checks in `tools/`.
**Status**: Not Started
