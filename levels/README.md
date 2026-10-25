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
retained unchanged.

Campaign progress is version 3. Valid version-2 saves preserve progress for
`uvod` and `voda`, while the three replacement chapters start fresh. Version-1
saves validate against their original documents and migrate to fresh progress.
Browser storage uses `nelinka-campaign-v3`; native storage uses
`campaign-progress-v3.json`. Loading falls back to earlier saves, which remain
intact. Workshop storage is separate.

## Archived routes

The nine retired documents are retained unchanged in `old_levels/`.
The five original routes (`paseka`, `haj`, `reka`, `houby`, `slavnost`)
and the former `koruny`, `rokle`, `navrat` routes retain their real-input
playthrough regressions. These archived playthroughs do not establish
completion of the three new authored routes.

The original five routes were recreated from
`FilipKuncCom/games/nelinka/public/levels.mjs` at website commit
`4f50ce135bb2123d7bd65d24a76ebad19e0b72e6`, without a sibling checkout
dependency. The original puppy art and provenance remain unchanged.

## Burrow adventure (workshop example)

Open **Level → Burrow adventure** in the workshop, or open `burrow.json` from
this folder. Follow the descending soil ramp beneath the meadow, rescue two
ducklings, jump onto the rock shelves for an optional secret, and climb back to
home. The checkpoint is at the bottom of the entrance. This standalone example
does not change campaign progression.

Rock is solid by default; use its three terrain handles for sloping floors,
walls and ceilings. **Cave backdrop** is a resizable, non-colliding rear wall
that starts behind other items. Place it beneath a roof to hide the outdoor
scenery. Real tunnels need separate floors and solid roofs with an open space
between them; a backdrop does not cut holes in terrain. Use **Top only** only
for shelves that should allow jumping or dropping through.

The burrow now includes uneven hanging rock formations and three warm mine
lanterns. **Mine lamp** places a decorative hanging light at its ceiling anchor;
move or duplicate it to light another chamber. Cave walls have irregular mineral
layers, with no additional collision from their cosmetic relief.
