/// Embedded PNG icon encoded to base64 at runtime (zero external crates).
fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

const SPLASH_ICON_PNG: &[u8] = include_bytes!("../assets/phoenix-128.png");

/// Instant zero-network Phoenix splash HTML (embedded logo + Google-style shimmer bar).
pub fn splash_html() -> String {
    let b64 = base64_encode(SPLASH_ICON_PNG);
    format!(
        r#"<!doctype html>
<html><head><meta charset="utf-8"><style>
*{{box-sizing:border-box;margin:0;padding:0;user-select:none}}
html,body{{width:100%;height:100%;overflow:hidden;background:#0a0a0f;color:#f5f6fb;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",system-ui,sans-serif;display:grid;place-items:center}}
.wrap{{width:100%;height:100%;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:14px;background:radial-gradient(280px 200px at 20% 10%,rgba(88,101,242,.28),transparent 70%),radial-gradient(280px 200px at 85% 95%,rgba(250,30,78,.22),transparent 70%),#0a0a0f;border:1px solid rgba(255,255,255,.09)}}
.logo{{width:82px;height:82px;border-radius:20px;box-shadow:0 14px 36px rgba(88,101,242,.42);animation:pulse 2.2s ease-in-out infinite}}
@keyframes pulse{{0%,100%{{transform:scale(1)}}50%{{transform:scale(1.045)}}}}
h1{{font-size:19px;font-weight:700;letter-spacing:-.02em}}
.sub{{font-size:11.5px;color:#98a0b8;margin-top:-8px}}
.track{{position:relative;width:186px;height:4px;border-radius:99px;background:rgba(255,255,255,.11);overflow:hidden;margin-top:4px}}
.seg{{position:absolute;top:0;bottom:0;border-radius:99px;background:linear-gradient(90deg,#5865f2,#a855f7,#fa1e4e);box-shadow:0 0 10px rgba(168,85,247,.6)}}
.a{{animation:ia 1.9s cubic-bezier(.65,.815,.735,.395) infinite}}
.b{{animation:ib 1.9s cubic-bezier(.165,.84,.44,1) 1.05s infinite}}
@keyframes ia{{0%{{left:-35%;right:100%}}60%{{left:100%;right:-90%}}100%{{left:100%;right:-90%}}}}
@keyframes ib{{0%{{left:-200%;right:100%}}60%{{left:107%;right:-8%}}100%{{left:107%;right:-8%}}}}
</style></head><body><div class="wrap">
<img class="logo" src="data:image/png;base64,{b64}" alt="Phoenix Discord">
<h1>Phoenix Discord</h1>
<div class="sub">Starting native Rust shell…</div>
<div class="track"><div class="seg a"></div><div class="seg b"></div></div>
</div></body></html>"#
    )
}
