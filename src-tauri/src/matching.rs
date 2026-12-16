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

/// Two words that differ only by a short tail ("savin" / "saving",
/// "soul" / "souls") count as the same word: streaming catalogs often
/// truncate words or drop apostrophes ("savin’ souls" vs "saving souls").
fn tokens_close(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    short.len() >= 4 && long.len() - short.len() <= 1 && long.starts_with(short)
}

/// Like `similarity`, but tolerates near-identical word forms (see `tokens_close`).
pub fn soft_similarity(a: &str, b: &str) -> f32 {
    let ta: Vec<&str> = a.split_whitespace().filter(|t| !t.is_empty()).collect();
    let tb: Vec<&str> = b.split_whitespace().filter(|t| !t.is_empty()).collect();
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let mut used = vec![false; tb.len()];
    let mut inter = 0usize;
    for x in &ta {
        for (j, y) in tb.iter().enumerate() {
            if !used[j] && tokens_close(x, y) {
                used[j] = true;
                inter += 1;
                break;
            }
        }
    }
    let union = ta.len() + tb.len() - inter;
    let jaccard = inter as f32 / union.max(1) as f32;
    let containment = (inter as f32 / ta.len() as f32).max(inter as f32 / tb.len() as f32);
    0.5 * jaccard + 0.5 * containment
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

/// Combined score of a candidate against the wanted title/artist/duration.
///
/// Strict on purpose: streaming a wrong song is worse than finding nothing.
/// A candidate is rejected outright when
///   * the title similarity is below 0.5,
///   * the artist does not match at all (similarity < 0.34) — e.g. "Ice Peak"
///     by another artist must never stand in for "Ice Peak" by Taxodus,
///   * the duration differs by more than 25 seconds.
/// All artists of the candidate are compared (a track credited to
/// "Taxodus, KAGEBUNNY" matches a query for just "Taxodus").
pub fn candidate_score(candidate: &Track, title: &str, artist: &str, duration_ms: u64) -> f32 {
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

    let title_sim = {
        let direct = similarity(&q_title, &c_title);
        if direct >= 0.5 {
            direct
        } else {
            // Catalog titles are often slightly truncated ("savin’ souls" vs
            // "saving souls"); accept near-identical word forms before giving up.
            direct.max(soft_similarity(&q_title, &c_title))
        }
    };
    if title_sim < 0.5 {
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
        if delta_sec > 25.0 {
            return 0.0;
        }
        (1.0 - delta_sec / 25.0).clamp(0.0, 1.0) as f32
    } else {
        0.5
    };

    0.55 * title_sim + 0.33 * artist_sim + 0.12 * dur_sim
}

/// Returns the index of the best matching available candidate, if any is good enough.
pub fn pick_best_match(
    candidates: &[Track],
    title: &str,
    artist: &str,
    duration_ms: u64,
) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (i, c) in candidates.iter().enumerate() {
        if !c.available {
            continue;
        }
        let score = candidate_score(c, title, artist, duration_ms);
        if score <= 0.0 {
            continue;
        }
        if best.map_or(true, |(_, bs)| score > bs) {
            best = Some((i, score));
        }
    }
    best.filter(|(_, s)| *s >= 0.62).map(|(i, _)| i)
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
    fn matches_truncated_catalog_title() {
        // SoundCloud lists the track as "savin’ souls" while Spotify says "saving souls".
        let candidates = vec![track("savin’ souls", "LUMELI", 165_667)];
        assert_eq!(
            pick_best_match(&candidates, "saving souls", "LUMELI, Heath Stone", 165_620),
            Some(0)
        );
    }

    #[test]
    fn soft_similarity_does_not_match_unrelated_titles() {
        // "saving souls" must not soften into "Save Your Soul" (Lexxi Saal).
        let candidates = vec![track("Save Your Soul", "Lexxi Saal", 227_063)];
        assert_eq!(
            pick_best_match(&candidates, "saving souls", "LUMELI, Heath Stone", 165_620),
            None
        );
    }
}
