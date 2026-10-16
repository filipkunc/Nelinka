Vendored from the published egui-macroquad 0.17.3 crate. Original MIT and Apache
licenses are retained. Only src/lib.rs differs: char_event synchronizes egui's
modifier state from the character event before forwarding text. This fixes the
first typed character disappearing after Ctrl+A on Miniquad's X11 backend.
The original CRLF source was normalized to LF. No other behavior changed.
