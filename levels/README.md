# Five forest adventures

The campaign follows the authored documents in this order:

| Chapter | Document | Rescue objective |
| --- | --- | --- |
| První tlapky | `uvod.json` | Two ducklings |
| Za vodou | `voda.json` | Three ducklings |
| Skoky | `skoky.json` | One duckling |
| Začátek | `zacatek.json` | Three ducklings; return home to the left |
| Poslední výprava | `posledni.json` | Three ducklings |

`campaign.json` controls presentation and order. All five documents are validated
by the headless campaign tests. The authored geometry and stable object IDs are
retained. The burrow remains a standalone workshop adventure.

Campaign progress is version 5. Valid version-4 saves preserve the first five
chapters and redirect the retired burrow chapter to the finale. Version-3 saves
preserve all five chapters. Retired duckling and gate references from the previous
finale are removed after validation against `old_levels/posledni.json`.
Valid version-2 saves preserve progress for
`uvod` and `voda`, while the three replacement chapters start fresh. Version-1
saves validate against their original documents and migrate to fresh progress.
Browser storage uses `nelinka-campaign-v5`; native storage uses
`campaign-progress-v5.json`. Loading falls back to earlier saves, which remain
intact. Workshop storage is separate.

## Stopy ve sněhu · Tracks in the Snow

Choose **Level → Stopy ve sněhu** in the workshop and press **Tab** to play.
Start beside the doghouse and walk right. Three-toed duckling tracks descend
into the hollow. Nelinka leaves smaller, round pawprints in the powder as she
walks. Jump onto the timber crossing for an optional biscuit. Bring the
duckling back to the doghouse to finish.

Choose **Tileset → Winter snow** for a winter field and
Nelinka's warm coat. Grass holds deep snow, and exposed wood and rock ledges
catch patches of powder. Loose rocks, stepping stones, moving logs and the
doghouse roof also collect snow. Soil serves as a cleared path.
Place **Duck track** from the terrain palette and
use **Flip horizontally** to point it along the route. Version 9 stores the
season and track objects. Older documents open in the meadow with their IDs
and campaign progress preserved.

## Podzimní přeháňka · Autumn Shower

Choose **Level → Podzimní přeháňka** and press **Tab** to play. Walk right in
the yellow slicker and jump across the three wet stones. The duckling is
sheltering under a curled oak leaf on the far bank. On the way home, jump
left onto the low end of the fallen branch to reach the optional biscuit.

**Tileset → Autumn night** applies the moonlit marsh, driving rain, leaf-covered
banks, wet stones and yellow jacket to the open level. The palette previews the
current tileset. Select terrain and open **Inspector → Material** to change an
individual shape to grass, soil, rock or wood. Add a **Leaf shelter**
from the terrain palette and use its handles to fit it over a duckling.
Version 10 adds the autumn season and shelter. Existing winter documents
keep their scenery and object IDs when opened and saved.

## Campaign export update — 2026-11-01

`Skoky` incorporates the latest `My-Nelinka-campaign (1).json` export from the
workshop (SHA-256 `b124cbb872bad1719835b5db0d6c7cfcb7060822ea773ae3e79fd724fd23278f`).
It adds four platforms and one treat, adjusts the waterfall and stepping stones,
and moves three existing treats. The other four chapters match the export after
normal level migration and chapter-title normalization, so their files are unchanged.
Existing IDs and checkpoint references are preserved. Version-5 campaign progress
remains compatible; the new treat starts uncollected. The level uses the existing
version-8 document format, with no new schema semantics.

## Archived routes

The ten retired documents are retained unchanged in `old_levels/`.
The five original routes (`paseka`, `haj`, `reka`, `houby`, `slavnost`)
and the former `koruny`, `rokle`, `navrat` routes retain their real-input
playthrough regressions. These archived playthroughs do not establish
completion of the three new authored routes.

The original five routes were recreated from
`FilipKuncCom/games/nelinka/public/levels.mjs` at website commit
`4f50ce135bb2123d7bd65d24a76ebad19e0b72e6`, without a sibling checkout
dependency. The original puppy art and provenance remain unchanged.

## Burrow adventure / Pod zemí

Open **Level → Burrow adventure** in the workshop, or open `burrow.json` from
this folder, or select **Pod zemí** in the campaign. Descend beneath the meadow,
calm the frog with E, and climb the two tiers of rock shelves for the key and an
optional secret. Cross the waterfall pool using the shelves or moving log, rescue
the second duckling above the far bank, and unlock the gate. A third duckling
waits on a ledge along the climb home. Checkpoints before the cave challenges
and beside the gate keep retries short. Czech signs and treats guide the route.

Rock is solid by default; use its three terrain handles for sloping floors,
walls and ceilings. **Cave backdrop** is a resizable, non-colliding rear wall
that starts behind other items. Place it beneath a roof to hide the outdoor
scenery. Real tunnels need separate floors and solid roofs with an open space
between them; a backdrop does not cut holes in terrain. Use **Top only** only
for shelves that should allow jumping or dropping through.

Build the mouth with separate **Cave rock edge**, **Hanging vines**, **Loose rock**
and **Grass tuft** objects. Resize them with their handles and mirror them with
**Flip horizontally** in the inspector. Version 8 converts older caves' automatic
mouth details into these editable pieces; new backdrops contain only the rear wall.

The burrow now includes uneven hanging rock formations and three warm mine
lanterns. **Mine lamp** places a decorative hanging light at its ceiling anchor;
move or duplicate it to light another chamber. Cave walls have irregular mineral
layers, with no additional collision from their cosmetic relief.
