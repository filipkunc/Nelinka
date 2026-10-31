# Working on Nelinka

- This is an independent Rust repository. Do not add runtime or build dependencies
  on a sibling checkout of FilipKuncCom or IronJump.
- Keep document, geometry, editor transactions and simulation usable without a
  window or GPU. The Macroquad backend belongs in the binary modules.
- Playtests must own a snapshot; gameplay must never mutate the authored level or
  its undo history. Dragging and painting are single undo transactions.
- Use shared authored geometry for collision and rendering. Keep cosmetic mesh
  deformation independent unless a feature explicitly changes the physical shape.
- Preserve stable object IDs and validate imported documents. Bump the schema
  version and provide migration when changing persisted semantics.
- Run cargo fmt, clippy with warnings denied, relevant headless tests, and a web
  build for backend changes. Exercise the browser smoke test for editor/input work.
- The original puppy art has retained provenance. Do not replace it or assign a
  new license to it as part of an unrelated code change.
- No deployment is automatic from this checkout. Website integration should pin a
  built artifact, rather than introduce a machine-specific symlink.
- Prefer Rust for application state and domain logic. Use strict TypeScript for
  browser-only code where Rust is impractical; keep JavaScript bridge glue small
  and generate workshop JavaScript from TypeScript rather than editing it by hand.
