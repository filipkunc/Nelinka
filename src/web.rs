//! Typed browser bridge. Strings cross through wasm-bindgen, never raw WASM pointers.
use wasm_bindgen::prelude::*;
#[wasm_bindgen(inline_js = r#"
export function workshop_zoom(zoom) { document.querySelector('#glcanvas').dataset.zoom = String(zoom); }
export function workshop_saved(text) { return window.nelinkaWorkshop?.saved(JSON.parse(text)) ?? true; }
export function workshop_tabs(text) { window.nelinkaWorkshop?.tabs(JSON.parse(text)); }
export function workshop_request() { return window.nelinkaWorkshop?.requests.shift() || ''; }
export function workshop_reply(text) { window.nelinkaWorkshop?.reply(JSON.parse(text)); }
export function custom_campaign() { if (!new URLSearchParams(location.search).has('custom')) return ''; try { return sessionStorage.getItem('nelinka-custom-play') || ''; } catch { return ''; } }
export function ready() { document.querySelector('#glcanvas').dataset.ready = 'true'; }
export function frame() { const c=document.querySelector('#glcanvas'); c.dataset.frame=String(Number(c.dataset.frame || 0)+1); }
export function load(key) { try { return localStorage.getItem(key) || ''; } catch { return ''; } }
export function save(key,text) { try { localStorage.setItem(key,text);return true; } catch { return false; } }
export function player_mode() { return !!window.nelinkaCampaign; }
export function player_action() { return window.nelinkaCampaign?.actions.shift() || 0; }
export function player_input() { const p=window.nelinkaCampaign;return (p?.bits || 0)|(p?.latched || 0)|(p?.muted?16:0); }
export function player_consumed() { if(window.nelinkaCampaign)window.nelinkaCampaign.latched=0; }
export function publish(text) { window.nelinkaCampaign?.update(JSON.parse(text)); }
export function storage_error() { window.nelinkaCampaign?.storageError(); }
"#)]
extern "C" {
    pub fn workshop_zoom(zoom: f32);
    pub fn workshop_saved(text: &str) -> bool;
    pub fn workshop_tabs(text: &str);
    pub fn workshop_request() -> String;
    pub fn workshop_reply(text: &str);
    pub fn custom_campaign() -> String;
    pub fn ready();
    pub fn frame();
    pub fn load(key: &str) -> String;
    pub fn save(key: &str, text: &str) -> bool;
    pub fn player_mode() -> bool;
    pub fn player_action() -> i32;
    pub fn player_input() -> i32;
    pub fn player_consumed();
    pub fn publish(text: &str);
    pub fn storage_error();
}
