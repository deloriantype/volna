//! Fuzzy matching between a wanted track (e.g. a Spotify search result) and
//! candidates returned by fallback sources (Yandex Music, SoundCloud).
//!
//! Spotify's Web API no longer exposes full-length audio streams, so Volna
//! resolves playback through Yandex / SoundCloud by artist + title. Picking the
//! first search hit played wrong songs (remixes, covers, live versions), so we
//! score every candidate by title, artist and duration instead.

use crate::models::Track;
use std::collections::HashSet;

/// Lowercase, strip bracketed suffixes like "(Remastered 2011)" / "[feat. X]",
/// drop trailing "- ..." decorations and collapse punctuation to spaces.
pub fn normalize_text(input: &str) -> String {
    let lower = input.to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut depth = 0i32;
    for ch in lower.chars() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            _ if depth > 0 => {}
            _ => out.push(ch),
        }
    }
    // Cut decoration tails: "song - remastered", "song — live", "song - radio edit"
    let cut_markers = [
        " - remaster",
        "- remaster",
        " - live",
        " - radio",
        " - mono",
        " - stereo",
        " - edit",
        " - version",
        " - sped up",
        " - slowed",
        " - bonus",
        " - deluxe",
        " / ",
    ];
    let mut cut = out.len();
    for m in cut_markers {
        if let Some(pos) = out.find(m) {
            if pos > 0 && pos < cut {
                cut = pos;
            }
        }
    }
    out.truncate(cut);

    let cleaned: String = out
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tokens(s: &str) -> HashSet<&str> {
    s.split_whitespace().filter(|t| !t.is_empty()).collect()
}

/// Similarity of two normalized strings in [0, 1].
/// Mixes Jaccard overlap with containment (all query words present in candidate).
pub fn similarity(a: &str, b: &str) -> f32 {
    let ta = tokens(a);
    let tb = tokens(b);
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let inter = ta.intersection(&tb).count() as f32;
    let union = ta.union(&tb).count() as f32;
    let jaccard = inter / union.max(1.0);
    // Containment in either direction: a query like "nghtmre arcando inhale"
    // (SoundCloud titles often look like "Artist - Title") still strongly
    // matches a candidate titled just "inhale", and vice versa.
    let containment = (inter / ta.len() as f32).max(inter / tb.len() as f32);
    0.5 * jaccard + 0.5 * containment
}

/// Variant markers (cover / karaoke / remix / live ...). A candidate must carry
/// exactly the same markers as the wanted track: a "(Cover)" or "(Live)" upload
/// must never stand in for the studio original, and vice versa.
const VARIANT_TOKENS: &[(&str, u32)] = &[
    ("cover", 1),
    ("covers", 1),
    ("кавер", 1),
    ("каверы", 1),
    ("karaoke", 2),
    ("караоке", 2),
    ("tribute", 4),
    ("instrumental", 8),
    ("инструментал", 8),
    ("acoustic", 16),
    ("акустика", 16),
    ("remix", 32),
    ("ремикс", 32),
    ("bootleg", 32),
    ("mashup", 32),
    ("live", 64),
    ("slowed", 128),
    ("sped", 128),
    ("nightcore", 256),
    ("8d", 512),
    ("reverb", 1024),
    ("orchestral", 2048),
    ("acapella", 4096),
    ("cappella", 4096),
    ("tutorial", 8192),
    ("reaction", 16384),
    ("parody", 32768),
    ("snippet", 65536),
    ("teaser", 65536),
    ("trailer", 65536),
    ("concert", 64),
    ("lesson", 8192),
    ("gameplay", 131072),
    ("cutscene", 131072),
    ("walkthrough", 131072),
    ("playthrough", 131072),
    ("gamerip", 131072),
    ("sfx", 131072),
    ("amv", 131072),
    ("pv", 131072),
];

const VARIANT_PHRASES: &[(&str, u32)] = &[
    ("originally performed", 1),
    ("made famous", 1),
    ("in the style of", 1),
    ("speed up", 128),
    ("piano version", 2048),
    ("type beat", 8192),
    ("1 hour", 128),
    ("slowed + reverb", 128),
    ("game rip", 131072),
    ("game version", 131072),
    ("sound effects", 131072),
    ("with sfx", 131072),
    ("in-game", 131072),
    ("in game", 131072),
];

fn variant_flags(s: &str) -> u32 {
    let lower = s.to_lowercase();
    let mut flags = 0u32;
    for tok in lower.split(|c: char| !c.is_alphanumeric()) {
        for (w, f) in VARIANT_TOKENS {
            if tok == *w {
                flags |= f;
            }
        }
    }
    for (p, f) in VARIANT_PHRASES {
        if lower.contains(p) {
            flags |= f;
        }
    }
    flags
}

/// Maximum allowed difference between the wanted and candidate durations.
const MAX_DURATION_DELTA_SEC: f64 = 8.0;

/// Combined score of a candidate against the wanted title/artist/duration.
///
/// Strict on purpose: streaming a wrong song is worse than finding nothing.
/// A candidate is rejected outright when
///   * the title similarity is below 0.5,
///   * the artist does not match at all (similarity < 0.34) — e.g. "Ice Peak"
///     by another artist must never stand in for "Ice Peak" by Taxodus,
///   * it is a different version (cover, karaoke, remix, live, slowed ...),
///   * the duration differs by more than 8 seconds.
/// All artists of the candidate are compared (a track credited to
/// "Taxodus, KAGEBUNNY" matches a query for just "Taxodus").
pub fn candidate_score(candidate: &Track, title: &str, artist: &str, duration_ms: u64) -> f32 {
    let wanted_flags = variant_flags(title) | variant_flags(artist);
    let cand_flags = variant_flags(&candidate.title)
        | variant_flags(candidate.version.as_deref().unwrap_or(""))
        | variant_flags(
            &candidate
                .artists
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        );
    if wanted_flags != cand_flags {
        return 0.0;
    }

    let q_title = normalize_text(title);
    let q_artist = normalize_text(artist);
    let c_title = normalize_text(&candidate.title);
    let cand_artists = candidate
        .artists
        .iter()
        .map(|a| a.name.clone())
        .collect::<Vec<_>>()
        .join(" ");
    let c_artist = normalize_text(&cand_artists);

    let calc_title_sim = |qt: &str, ct: &str| -> f32 {
        let ta = tokens(qt);
        let tb = tokens(ct);
        if ta.is_empty() || tb.is_empty() {
            return 0.0;
        }
        let inter = ta.intersection(&tb).count() as f32;
        let union = ta.union(&tb).count() as f32;
        0.65 * (inter / union.max(1.0)) + 0.35 * (inter / ta.len() as f32)
    };

    let collect_variants = |raw: &str, base_norm: &str| -> Vec<String> {
        let mut vars = Vec::new();
        if !base_norm.is_empty() {
            vars.push(base_norm.to_string());
        }
        for sep in [" - ", " — "] {
            if let Some((left, right)) = raw.split_once(sep) {
                let nl = normalize_text(left);
                if !nl.is_empty() && !vars.contains(&nl) {
                    vars.push(nl);
                }
                if variant_flags(right) == 0 {
                    let nr = normalize_text(right);
                    if !nr.is_empty() && !vars.contains(&nr) {
                        vars.push(nr);
                    }
                }
            }
        }
        vars
    };

    let q_variants = collect_variants(title, &q_title);
    let c_variants = collect_variants(&candidate.title, &c_title);

    let mut title_sim = 0.0f32;
    let art_toks = tokens(&q_artist);
    for qv in &q_variants {
        let q_toks = tokens(qv);
        for cv in &c_variants {
            title_sim = title_sim.max(calc_title_sim(qv, cv));
            if !art_toks.is_empty() {
                let stripped: Vec<&str> = cv
                    .split_whitespace()
                    .filter(|w| !art_toks.contains(w) || q_toks.contains(w))
                    .collect();
                if !stripped.is_empty() && stripped.len() < cv.split_whitespace().count() {
                    let stripped_str = stripped.join(" ");
                    title_sim = title_sim.max(calc_title_sim(qv, &stripped_str));
                }
            }
        }
    }
    if title_sim < 0.65 {
        return 0.0;
    }
    let artist_sim = if q_artist.is_empty() {
        0.5
    } else {
        let direct = similarity(&q_artist, &c_artist);
        if direct >= 0.34 {
            direct
        } else {
            // SoundCloud / YouTube tracks are often uploaded by record labels
            // ("STMPD RCRDS", "Monstercat", etc.) with the actual artist in the title.
            let raw_title_tokens: String = candidate
                .title
                .to_lowercase()
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { ' ' })
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let combined = format!("{c_artist} {raw_title_tokens}");
            direct.max(similarity(&q_artist, &combined))
        }
    };
    if !q_artist.is_empty() && artist_sim < 0.34 {
        return 0.0;
    }
    let dur_sim = if duration_ms > 0 && candidate.duration_ms > 0 {
        let delta_sec = (duration_ms as f64 - candidate.duration_ms as f64).abs() / 1000.0;
        if delta_sec > MAX_DURATION_DELTA_SEC {
            return 0.0;
        }
        (1.0 - delta_sec / MAX_DURATION_DELTA_SEC).clamp(0.0, 1.0) as f32
    } else {
        0.5
    };

    let mut score = 0.55 * title_sim + 0.33 * artist_sim + 0.12 * dur_sim;
    let q_lower = title.to_lowercase();
    let cand_lower = candidate.title.to_lowercase();
    let cand_art_lower = cand_artists.to_lowercase();
    let is_mv = ["music video", "official video", "official mv", "video clip", "(mv)", "[mv]"]
        .iter()
        .any(|m| cand_lower.contains(m) && !q_lower.contains(m));
    if is_mv {
        score -= 0.22;
    }
    let is_fan_lyrics = [
        "(lyrics)",
        "[lyrics]",
        "lyric video",
        "lyrics video",
        "sub español",
        "theme song",
        "リリックビデオ",
        "歌詞",
    ]
    .iter()
    .any(|m| cand_lower.contains(m) && !q_lower.contains(m));
    if is_fan_lyrics {
        score -= 0.16;
    }
    if cand_art_lower.contains("- topic") {
        score += 0.15;
    } else if cand_lower.contains("official audio") {
        score += 0.10;
    }
    score.max(0.0)
}

/// Returns indices of all matching available candidates (score >= 0.62) sorted best-first.
pub fn rank_matches(
    candidates: &[Track],
    title: &str,
    artist: &str,
    duration_ms: u64,
) -> Vec<usize> {
    let mut scored: Vec<(usize, f32)> = candidates
        .iter()
        .enumerate()
        .filter(|(_, c)| c.available)
        .filter_map(|(i, c)| {
            let score = candidate_score(c, title, artist, duration_ms);
            if score >= 0.62 {
                Some((i, score))
            } else {
                None
            }
        })
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    scored.into_iter().map(|(i, _)| i).collect()
}

/// Returns the index of the best matching available candidate, if any is good enough.
pub fn pick_best_match(
    candidates: &[Track],
    title: &str,
    artist: &str,
    duration_ms: u64,
) -> Option<usize> {
    rank_matches(candidates, title, artist, duration_ms).into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Artist, TrackSource};

    fn track(title: &str, artist: &str, duration_ms: u64) -> Track {
        Track {
            id: "t".into(),
            source: TrackSource::Yandex,
            title: title.into(),
            version: None,
            artists: vec![Artist { id: "a".into(), name: artist.into(), cover_url: None }],
            album: None,
            cover_url: None,
            duration_ms,
            explicit: false,
            available: true,
            bitrate: None,
            codec: None,
            stream_url: None,
            background_video_url: None,
            share_url: None,
            play_count: None,
            fckcensor_applied: false,
            slopless: None,
        }
    }

    #[test]
    fn normalize_strips_decorations() {
        assert_eq!(normalize_text("Blinding Lights (Remastered 2011)"), "blinding lights");
        assert_eq!(normalize_text("Song [feat. Someone]"), "song");
        assert_eq!(normalize_text("Track - Live at Wembley"), "track");
        assert_eq!(normalize_text("  Hello,   World! "), "hello world");
    }

    #[test]
    fn picks_closest_duration_and_artist() {
        let candidates = vec![
            track("Blinding Lights (Live)", "Some Cover Band", 210_000),
            track("Blinding Lights", "The Weeknd", 200_040),
            track("Blinding Lights", "Karaoke Hits", 199_000),
        ];
        let idx = pick_best_match(&candidates, "Blinding Lights", "The Weeknd", 200_040).unwrap();
        assert_eq!(idx, 1);
    }

    #[test]
    fn soundcloud_artist_prefix_title_still_matches() {
        let candidates = vec![
            track("Inhale", "NGHTMRE", 215_172),
            track("Something Else", "Other", 200_000),
        ];
        let idx = pick_best_match(
            &candidates,
            "NGHTMRE & Arcando - Inhale (feat. Mougleta)",
            "NGHTMRE",
            215_218,
        );
        assert_eq!(idx, Some(0));
    }

    #[test]
    fn rejects_same_title_by_wrong_artist() {
        // SoundCloud search for "Taxodus Ice Peak" returns other people's "Ice Peak"
        let candidates = vec![track("Ice Peak", "SILLYDUFFER", 208_771)];
        assert_eq!(
            pick_best_match(&candidates, "Ice Peak", "Taxodus, KAGEBUNNY, Solvein", 272_000),
            None
        );
    }

    #[test]
    fn matches_when_one_of_several_artists_coincides() {
        let candidates = vec![track("Ice Peak", "Taxodus, KAGEBUNNY, Solvein", 272_870)];
        assert_eq!(
            pick_best_match(&candidates, "Ice Peak", "Taxodus", 272_000),
            Some(0)
        );
    }

    #[test]
    fn rejects_far_duration() {
        let candidates = vec![track("Atomic", "Taxodus", 420_000)];
        assert_eq!(pick_best_match(&candidates, "Atomic", "Taxodus", 138_000), None);
    }

    #[test]
    fn rejects_unrelated_tracks() {
        let candidates = vec![
            track("Completely Different Song", "Nobody", 180_000),
            track("Another Track", "The Weeknd", 200_000),
        ];
        assert_eq!(pick_best_match(&candidates, "Blinding Lights", "The Weeknd", 200_040), None);
    }

    #[test]
    fn matches_label_upload_with_artist_in_title() {
        let candidates = vec![track(
            "Martin Garrix & Mesto - Breakaway (feat. WILHELM)",
            "STMPD RCRDS",
            165_000,
        )];
        assert_eq!(
            pick_best_match(&candidates, "Breakaway", "Martin Garrix, Mesto, WILHELM", 165_000),
            Some(0)
        );
    }

    #[test]
    fn skips_unavailable() {
        let mut c = track("Song", "Artist", 200_000);
        c.available = false;
        assert_eq!(pick_best_match(&[c], "Song", "Artist", 200_000), None);
    }

    #[test]
    fn rejects_cover_with_original_artist_in_title() {
        // YouTube cover uploads put the original artist in the title.
        let candidates = vec![track(
            "The Weeknd - Blinding Lights (Cover by Someone)",
            "Someone",
            200_000,
        )];
        assert_eq!(pick_best_match(&candidates, "Blinding Lights", "The Weeknd", 200_040), None);
    }

    #[test]
    fn rejects_remix_and_live_for_studio_original() {
        let candidates = vec![
            track("Blinding Lights (Remix)", "The Weeknd", 200_000),
            track("Blinding Lights - Live", "The Weeknd", 200_000),
            track("Blinding Lights (Slowed)", "The Weeknd", 200_000),
        ];
        assert_eq!(pick_best_match(&candidates, "Blinding Lights", "The Weeknd", 200_040), None);
    }

    #[test]
    fn keeps_remix_when_remix_is_wanted() {
        let candidates = vec![
            track("Song", "Artist", 200_000),
            track("Song (Club Remix)", "Artist", 200_000),
        ];
        assert_eq!(pick_best_match(&candidates, "Song - Club Remix", "Artist", 200_000), Some(1));
    }

    #[test]
    fn rejects_duration_off_by_more_than_eight_seconds() {
        let candidates = vec![track("Song", "Artist", 212_000)];
        assert_eq!(pick_best_match(&candidates, "Song", "Artist", 200_000), None);
        let ok = vec![track("Song", "Artist", 203_000)];
        assert_eq!(pick_best_match(&ok, "Song", "Artist", 200_000), Some(0));
    }

    #[test]
    fn rejects_short_title_inside_different_song() {
        let candidates = vec![track("Run This Town", "Artist", 200_000)];
        assert_eq!(pick_best_match(&candidates, "Run", "Artist", 200_000), None);
    }

    #[test]
    fn spotify_remix_matches_soundcloud_artist_prefixed_remix() {
        let candidates = vec![track(
            "Black Coast - TRNDSTTR (Lucian Remix) [feat. M. Maggie]",
            "Lucian",
            179_000,
        )];
        assert_eq!(
            pick_best_match(
                &candidates,
                "Trndsttr (feat. M. Maggie) - Lucian Remix",
                "Black Coast, M. Maggie, Lucian",
                179_000,
            ),
            Some(0)
        );
    }

    #[test]
    fn prefers_official_audio_over_music_video_and_rejects_gameplay() {
        let candidates = vec![
            track("STRANGER THAN HEAVEN (Gameplay Trailer)", "RGG Studio", 231_000),
            track("STRANGER THAN HEAVEN (Official Music Video)", "Snoop Dogg, Tori Kelly, Satoshi Fujihara, Ado", 231_000),
            track("STRANGER THAN HEAVEN", "Snoop Dogg - Topic", 231_000),
        ];
        assert_eq!(
            pick_best_match(
                &candidates,
                "STRANGER THAN HEAVEN",
                "Snoop Dogg, Tori Kelly, Satoshi Fujihara, Ado",
                231_000,
            ),
            Some(2)
        );
    }

    #[test]
    fn prefers_topic_over_fan_lyrics_upload() {
        let candidates = vec![
            track("STRANGER THAN HEAVEN - Theme Song by Snoop Dogg (Lyrics)", "FanChannel", 231_000),
            track("STRANGER THAN HEAVEN", "Snoop Dogg - Topic", 231_000),
        ];
        assert_eq!(
            pick_best_match(
                &candidates,
                "STRANGER THAN HEAVEN",
                "Snoop Dogg, Tori Kelly, Satoshi Fujihara, Ado",
                231_000,
            ),
            Some(1)
        );
    }
}
