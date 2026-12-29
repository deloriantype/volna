# Brag Plan: Volna v0.4.9

## 9-question rubric

1. **What is the app?**
   Volna is a native desktop and web music client built with Rust, Tauri v2, and Svelte 5 that unifies Yandex Music, SoundCloud, and Spotify with Stage Studio 2.0 synced lyrics, Jam rooms, chats with stickers, and built-in DPI bypass.

2. **What is the funniest or most impressive claim?**
   Three streaming services, a native Symphonia + CPAL FLAC engine, Stage Studio 2.0 lyrics, chats, and DPI bypass in a single lightweight Rust + Tauri window without Chromium bloat.

3. **What is the visual hook?**
   Minimalist dark-studio graphite canvas (`#0b0c0f`) with a crisp kinetic waveform splitting into three source indicators (`Яндекс`, `SoundCloud`, `Spotify`) and resolving into the Volna v0.4.9 title.

4. **What should be shown from the actual UI?**
   The unified "Моя волна" player with source chips and FLAC/EQ specs, the Stage Studio 2.0 fullscreen kinetic lyric canvas (`Кинетик` / `Созвездие` / `Мозаика`), and the collapsible Chats panel with a shared track card and synchronized `JAM-482` room.

5. **What is the shortest satisfying video?**
   20 seconds across 5 beats: enough time for each Russian lyric/UI line to stay readable without feeling rushed.

6. **What tone fits best?**
   - Preset: `polished`
   - Creative direction: `темный студийный продуктовый ролик без рекламного шума`
   - Interpretation: Confident cuts, restrained cobalt-indigo accent (`#5b7cfa`), generous holds on readable text, zero hype badges or neon glow slop.

7. **What should the audio feel like?**
   Warm electronic downtempo / clean hi-fi bed with subtle percussive accents synced to scene transitions (0.0s, 3.0s, 7.5s, 12.5s, 17.0s). Quiet tail fade-out on the final 1.2s.

8. **What should the share caption say?**
   Volna v0.4.9 объединяет Яндекс Музыку, SoundCloud и Spotify в одном быстром окне на Rust и Tauri: Моя волна 3-в-1, Stage Studio 2.0, Jam и чаты со стикерами.

9. **What is the user flow worth showing?**
   Entry (`Три стриминга. Одно окно на Rust.`) -> Key action (`Моя волна` switches sources seamlessly -> `Stage Studio 2.0` renders synced lyrics -> `Чаты и Jam` shares a track into a live room) -> Result (`Volna v0.4.9` ready on Windows, macOS, and Web App).

## Format & Duration
- Format: `landscape` — `1920x1080` at `30fps`
- Duration: `20s` (exact sum: `3.0 + 4.5 + 5.0 + 4.5 + 3.0 = 20.0s`)

## Visual identity (from the project)
- Background: `#0b0c0f`
- Surface: `#12141a` / `#181b23`
- Border: `rgba(255,255,255,0.08)`
- Text: `#f3f4f6` / secondary `#9ca3af` / muted `#666e7d`
- Accent: `#5b7cfa` (single restrained cobalt-indigo)
- Display / Body font: `-apple-system, BlinkMacSystemFont, "SF Pro Display", "Segoe UI", Inter, system-ui, sans-serif`
- Mono font: `ui-monospace, "SF Mono", "JetBrains Mono", Menlo, Consolas, monospace`

## Audio direction
- Role: warm minimalist studio bed
- Music mood: upbeat downtempo / electronic minimal
- Music cue guidance: cue presets unavailable locally; align scene cuts to exact `0.0s`, `3.0s`, `7.5s`, `12.5s`, `17.0s` markers during Hyperframes render.
- SFX posture: sparse, soft UI clicks on source switches and track share card.
- Restraint rule: no trailer horns, no risers, no airhorns.

## Storyboard (20.0s total)

### Scene 1 — Hook — 3.0s (`0.0s–3.0s`)
- Visual: Graphite canvas with a live 16-bar studio waveform pulsing gently in the center.
- Text: `Три стриминга.` -> `Одно окно на Rust.`
- Sub-line: `Яндекс Музыка · SoundCloud · Spotify`
- Sequential/interaction: 3 source dots lock in one by one.
- Audio intent: clean low pulse opening.
- Transition mood: clean cut -> Scene 2

### Scene 2 — Моя волна 3-в-1 — 4.5s (`3.0s–7.5s`)
- Visual: Volna desktop player frame showing unified Wave chips (`Яндекс`, `SoundCloud`, `Spotify`), track card (`Ночная трасса` -> `Drift Tape 04`), and progress bar ticking.
- Header pill: `01 / Моя волна 3-в-1`
- Audio spec chips: `FLAC`, `Symphonia + CPAL`, `EQ 10-band`, `DPI Proxy`
- Sequential/interaction: Active chip highlights SoundCloud midway through the scene and swaps the current track card.
- Transition mood: soft crossfade -> Scene 3

### Scene 3 — Stage Studio 2.0 — 5.0s (`7.5s–12.5s`)
- Visual: Full-width Stage Studio 2.0 lyric viewport cycling through word-synced highlight states.
- Header pill: `02 / Stage Studio 2.0`
- Mode chips: `Кинетик`, `Созвездие`, `Мозаика`, `Мега-Авто`
- Text: `Весь город гасит свет` / `и держит ритм на паузе` -> `Окна в ночь меняют кадр` / `остаётся только звук`
- Transition mood: clean slide -> Scene 4

### Scene 4 — Чаты, стикеры и Jam — 4.5s (`12.5s–17.0s`)
- Visual: Collapsible sidebar + Telegram-style chat window with friend list, active room badge `JAM-482`, shared track card (`Drift Tape 04 · Play`), and reply bubble.
- Header pill: `03 / Чаты и Jam`
- Sequential/interaction: Shared track card and reply bubble settle into place in sequence.
- Transition mood: clean fade -> Scene 5

### Scene 5 — Outro — 3.0s (`17.0s–20.0s`)
- Visual: Clean Volna monogram, bold title `Volna v0.4.9`, quiet platform line `Windows · macOS Universal · Web App`, and domain `volnamusic.online`.
- Audio intent: clean tail fade-out.
