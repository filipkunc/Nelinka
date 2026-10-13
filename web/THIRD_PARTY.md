# Vendored web loader

`mq_js_bundle.js` is vendored from the published Macroquad 0.4.16 crate
(upstream commit `5e9b5ca912ac65962c05c0da842a4a70eaae34b9`). Upstream:
https://github.com/not-fl3/macroquad/tree/5e9b5ca912ac65962c05c0da842a4a70eaae34b9/js

The crate's `LICENSE-MIT` and `LICENSE-APACHE` are retained alongside it.
The loader matches the Rust dependency pinned in Cargo.toml / Cargo.lock.

One local correction in the quad_net registration closure: declare the local
`register_plugin` with `var` and terminate that declaration with a semicolon
before calling `miniquad_add_plugin`. The published minified bundle otherwise
assigns an undeclared identifier under strict mode, causing a ReferenceError.
No networking plugin is used by Nelinka.
