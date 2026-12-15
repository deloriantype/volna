//! Spotify web-player token refresh without a browser window.
//!
//! The web player mints its bearer token with
//! `GET https://open.spotify.com/api/token?reason=init&productType=web_player&totp=<code>&totpVer=<ver>`
//! authenticated only by the `sp_dc` login cookie. The `totp` code is a standard
//! RFC 6238 code (SHA-1, 30 s, 6 digits) computed over a secret that ships inside
//! the web player JS bundle — obfuscated per character with `c ^ ((i % 33) + 9)`.
//!
//! Consequence: after a single login (done once through the auth window, which
//! may need a VPN/proxy from geo-blocked regions) the token can be renewed
//! forever from a direct request — no window, no VPN, no proxy — as long as the
//! saved `sp_dc` cookie stays valid. Everything here is unofficial and tied to
//! the current web player build; every function fails soft so callers can fall
//! back to the hidden re-login window.

use anyhow::{anyhow, Result};
use serde_json::Value;
use std::time::Duration;

const TOKEN_ENDPOINT: &str = "https://open.spotify.com/api/token";
const WEB_PLAYER_HOME: &str = "https://open.spotify.com/";
const CDN_PREFIX: &str = "https://open.spotifycdn.com/";

// ---------------------------------------------------------------------------
// SHA-1 / HMAC-SHA1 / TOTP (self-contained so no extra crates are needed)
// ---------------------------------------------------------------------------

pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }

    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

pub fn hmac_sha1(key: &[u8], msg: &[u8]) -> [u8; 20] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..20].copy_from_slice(&sha1(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut inner = Vec::with_capacity(64 + msg.len());
    let mut outer = Vec::with_capacity(84);
    for &b in k.iter() {
        inner.push(b ^ 0x36);
        outer.push(b ^ 0x5c);
    }
    inner.extend_from_slice(msg);
    let ih = sha1(&inner);
    outer.extend_from_slice(&ih);
    sha1(&outer)
}

/// RFC 6238 TOTP code for a raw (already de-obfuscated) secret.
pub fn totp_code(secret: &[u8], unix_secs: u64, period: u64, digits: u32) -> String {
    let counter = (unix_secs / period).to_be_bytes();
    let mac = hmac_sha1(secret, &counter);
    let off = (mac[19] & 0x0f) as usize;
    let bin: u32 = ((mac[off] as u32 & 0x7f) << 24)
        | ((mac[off + 1] as u32) << 16)
        | ((mac[off + 2] as u32) << 8)
        | (mac[off + 3] as u32);
    let modulus = 10u32.pow(digits);
    format!("{:0width$}", bin % modulus, width = digits as usize)
}

/// De-obfuscates a secret string from the web player bundle.
///
/// The bundle does `str.split("").map((c, i) => c.charCodeAt(0) ^ (i % 33 + 9))`
/// and then `Buffer.from(arr.join(""), "utf8")` — note `Array.join("")` turns each
/// XOR result into its **decimal string** (e.g. `37` → "37"), so the HMAC key is
/// the UTF-8 bytes of that concatenated digit string, not the raw XOR bytes.
pub fn deobfuscate_secret(obfuscated: &str) -> Vec<u8> {
    let mut out = String::new();
    for (i, c) in obfuscated.chars().enumerate() {
        let v = (c as u32) ^ (((i % 33) + 9) as u32);
        out.push_str(&v.to_string());
    }
    out.into_bytes()
}

// ---------------------------------------------------------------------------
// Web player bundle: secrets + URL discovery
// ---------------------------------------------------------------------------

/// Extracts every `{secret:'…',version:NN}` pair from the web player bundle JS,
/// newest version first. Handles the JS string escapes Spotify uses (`\"`, `\\`).
pub fn parse_bundle_secrets(bundle: &str) -> Vec<(u32, Vec<u8>)> {
    let mut out: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut search = 0usize;
    loop {
        let a = bundle[search..].find("{secret:'").map(|i| search + i);
        let b = bundle[search..].find("{secret:\"").map(|i| search + i);
        let (start, quote) = match (a, b) {
            (None, None) => break,
            (Some(x), None) => (x, '\''),
            (None, Some(y)) => (y, '"'),
            (Some(x), Some(y)) => {
                if x <= y {
                    (x, '\'')
                } else {
                    (y, '"')
                }
            }
        };
        let after = start + "{secret:".len() + 1; // skip opening quote
        let mut secret = String::new();
        let mut chars = bundle[after..].char_indices();
        let mut end_pos = after;
        while let Some((di, ch)) = chars.next() {
            if ch == '\\' {
                if let Some((_, esc)) = chars.next() {
                    match esc {
                        'n' => secret.push('\n'),
                        't' => secret.push('\t'),
                        other => secret.push(other),
                    }
                }
                continue;
            }
            if ch == quote {
                end_pos = after + di + ch.len_utf8();
                break;
            }
            secret.push(ch);
        }
        if end_pos == after {
            // Unterminated string — stop.
            break;
        }
        let version_rel = bundle[end_pos..].find(",version:");
        if let Some(rel) = version_rel {
            let vstart = end_pos + rel + ",version:".len();
            let digits: String = bundle[vstart..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(ver) = digits.parse::<u32>() {
                if !secret.is_empty() {
                    out.push((ver, deobfuscate_secret(&secret)));
                    search = vstart + digits.len();
                    continue;
                }
            }
        }
        search = end_pos;
    }
    out.sort_by(|x, y| y.0.cmp(&x.0));
    out
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for i in (0..bytes.len()).step_by(2) {
        let hi = (bytes[i] as char).to_digit(16)?;
        let lo = (bytes[i + 1] as char).to_digit(16)?;
        out.push((hi * 16 + lo) as u8);
    }
    Some(out)
}

/// Cached secrets format stored in settings: `61:<hex>;60:<hex>;59:<hex>`.
pub fn format_secrets_cache(items: &[(u32, Vec<u8>)]) -> String {
    items
        .iter()
        .map(|(v, secret)| format!("{v}:{}", hex_encode(secret)))
        .collect::<Vec<_>>()
        .join(";")
}

pub fn parse_secrets_cache(cached: &str) -> Vec<(u32, Vec<u8>)> {
    let mut out = Vec::new();
    for part in cached.split(';') {
        if let Some((ver, hex)) = part.split_once(':') {
            if let (Ok(v), Some(secret)) = (ver.trim().parse::<u32>(), hex_decode(hex.trim())) {
                if !secret.is_empty() {
                    out.push((v, secret));
                }
            }
        }
    }
    out.sort_by(|x, y| y.0.cmp(&x.0));
    out
}

/// Finds the current web player JS bundle URL inside the open.spotify.com HTML.
pub fn extract_bundle_url(html: &str) -> Option<String> {
    let marker = "open.spotifycdn.com/cdn/build/web-player/";
    let idx = html.find(marker)?;
    let tail = &html[idx..];
    let end = tail.find(".js")? + 3;
    let url = format!("https://{}", &tail[..end]);
    if !url.starts_with(CDN_PREFIX) {
        return None;
    }
    Some(url)
}

pub async fn download_bundle(client: &reqwest::Client, url: &str) -> Result<String, String> {
    let resp = client
        .get(url)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("bundle download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("bundle HTTP {}", resp.status().as_u16()));
    }
    resp.text().await.map_err(|e| format!("bundle body failed: {e}"))
}

/// Loads open.spotify.com through `client` (needs a proxy from RU) and extracts
/// the current web player bundle URL.
pub async fn discover_bundle_url(client: &reqwest::Client) -> Result<String, String> {
    let resp = client
        .get(WEB_PLAYER_HOME)
        .header("Accept", "text/html,application/xhtml+xml")
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(|e| format!("open.spotify.com fetch failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("open.spotify.com HTTP {}", resp.status().as_u16()));
    }
    let html = resp.text().await.map_err(|e| format!("open.spotify.com body: {e}"))?;
    extract_bundle_url(&html).ok_or_else(|| "bundle URL not found in page".to_string())
}

// ---------------------------------------------------------------------------
// Token request
// ---------------------------------------------------------------------------

/// Calls `open.spotify.com/api/token` with the given cookie and TOTP secrets.
/// Returns `(access_token, expires_at_unix_secs)`. Tries every secret (newest
/// version first) and returns the first non-anonymous token.
pub async fn fetch_token(
    client: &reqwest::Client,
    cookies: &str,
    secrets: &[(u32, Vec<u8>)],
    now_secs: u64,
) -> Result<(String, i64), String> {
    if secrets.is_empty() {
        return Err("no TOTP secrets".to_string());
    }
    let cookie = cookies.trim().to_string();
    if cookie.is_empty() {
        return Err("no cookies".to_string());
    }
    let mut last_err = String::from("no secrets tried");
    for (version, secret) in secrets {
        let code = totp_code(secret, now_secs, 30, 6);
        let ver_s = version.to_string();
        let resp = client
            .get(TOKEN_ENDPOINT)
            .query(&[
                ("reason", "init"),
                ("productType", "web_player"),
                ("totp", code.as_str()),
                ("totpServer", code.as_str()),
                ("totpVer", ver_s.as_str()),
            ])
            .header("Accept", "application/json")
            .header("App-Platform", "WebPlayer")
            .header("Origin", "https://open.spotify.com")
            .header("Referer", "https://open.spotify.com/")
            .header("Cookie", cookie.as_str())
            .timeout(Duration::from_secs(12))
            .send()
            .await
            .map_err(|e| format!("token request failed: {e}"))?;

        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            let short: String = text.chars().take(160).collect();
            last_err = format!("ver {version}: HTTP {} {}", status.as_u16(), short.trim());
            continue;
        }
        let v: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                last_err = format!("ver {version}: bad json: {e}");
                continue;
            }
        };
        let token = v
            .get("accessToken")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let anonymous = v.get("isAnonymous").and_then(|x| x.as_bool()).unwrap_or(false);
        if anonymous || token.is_empty() {
            last_err = format!("ver {version}: anonymous or empty token");
            continue;
        }
        let exp_ms = v
            .get("accessTokenExpirationTimestampMs")
            .and_then(|x| x.as_i64())
            .unwrap_or(0);
        let expires_at = if exp_ms > 0 {
            exp_ms / 1000
        } else {
            now_secs as i64 + 3300
        };
        return Ok((token, expires_at));
    }
    Err(anyhow!("web token failed: {last_err}").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_known_vectors() {
        // RFC 3174 test vectors
        assert_eq!(
            hex_encode(&sha1(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            hex_encode(&sha1(b"")),
            "da39a3ee5e6b4b0d3255bfef95601890afd80709"
        );
        assert_eq!(
            hex_encode(&sha1(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
    }

    #[test]
    fn hmac_sha1_rfc2202_vector() {
        // RFC 2202 test case 2
        assert_eq!(
            hex_encode(&hmac_sha1(b"Jefe", b"what do ya want for nothing?")),
            "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79"
        );
    }

    #[test]
    fn totp_rfc6238_vectors_sha1() {
        let secret = b"12345678901234567890";
        // RFC 6238 appendix B (SHA-1), 8 digits
        assert_eq!(totp_code(secret, 59, 30, 8), "94287082");
        assert_eq!(totp_code(secret, 1111111109, 30, 8), "07081804");
        assert_eq!(totp_code(secret, 1234567890, 30, 8), "89005924");
        // ...and truncated to 6 digits
        assert_eq!(totp_code(secret, 59, 30, 6), "287082");
    }

    #[test]
    fn deobfuscate_secret_matches_bundle_version_61() {
        // Secret literal from web player bundle: {secret:',7/*F("rLJ2oxaKL^f+E1xvP@N',version:61}
        // The HMAC key is the utf8 bytes of the decimal-string-joined XOR values.
        let raw = deobfuscate_secret(",7/*F(\"rLJ2oxaKL^f+E1xvP@N");
        assert_eq!(
            std::str::from_utf8(&raw).unwrap(),
            "376136387538459893883312310911992847112448894410210511297108"
        );
        assert_eq!(raw.len(), 60);
    }

    #[test]
    fn parse_bundle_secrets_finds_all_versions_newest_first() {
        let bundle = r#"xxx{secret:',7/*F("rLJ2oxaKL^f+E1xvP@N',version:61},yy{secret:'OmE{ZA.J^\":0FG\\Uz?[@WW',version:60},zz{secret:"{iOFn;4}<1PFYKPV?5{%u14]M>/V0hDH",version:59}]"#;
        let parsed = parse_bundle_secrets(bundle);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].0, 61);
        assert_eq!(parsed[1].0, 60);
        assert_eq!(parsed[2].0, 59);
        assert_eq!(
            std::str::from_utf8(&parsed[0].1).unwrap(),
            "376136387538459893883312310911992847112448894410210511297108"
        );
        // v60 had escaped quote and backslash in the JS source
        assert!(parsed[1].1.len() > 20);
    }

    #[test]
    fn secret_cache_roundtrip() {
        let items = parse_bundle_secrets(
            r#"{secret:',7/*F("rLJ2oxaKL^f+E1xvP@N',version:61},{secret:"{iOFn;4}<1PFYKPV?5{%u14]M>/V0hDH",version:59}"#,
        );
        let cache = format_secrets_cache(&items);
        let back = parse_secrets_cache(&cache);
        assert_eq!(items, back);
    }

    #[test]
    fn extract_bundle_url_from_html() {
        let html = r#"<html><script src="https://open.spotifycdn.com/cdn/build/web-player/web-player.a7dfa184.js"></script></html>"#;
        assert_eq!(
            extract_bundle_url(html).as_deref(),
            Some("https://open.spotifycdn.com/cdn/build/web-player/web-player.a7dfa184.js")
        );
        assert!(extract_bundle_url("<html>nope</html>").is_none());
    }
}
