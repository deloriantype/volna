# PulseSync addon port map

These are source and asset references copied from all 27 folders in the installed PulseSync addon directory. They are kept for comparison; PulseSync scripts are not executed by Volna because they require PulseSync's own web host API. Files whose names contain `settings` were left out so personal addon preferences are not copied.

## Ported or represented in Volna

- **BetterPlayer** — represented by Volna's fullscreen player.
- **BetterInfo**, **FckCensor**, **Slopless**, **Custom Fonts**, **YandexMusicTime**, **CoverDownloader**, **CopyTrackName**, and **Hide TitleBar Buttons** — have Volna implementations.
- **Cover2Anim** — cover based backdrops are available in the fullscreen player and DrainWave stage.
- **DrainWave**, **BassQuake**, **BassQuake Stage**, **BassQuake 2**, **ChromaSync**, and **VibeColorizer** — their visualizer, cover colors, stage, lyrics effects, and audio response are combined in DrainWave; details differ from the original addons.
- **TrackFollow** — ported with 12 local image/GIF slots and adjustable marker size and position.
- **Yakubovich** — ported as a random picker for the loaded Wave tracks, including the bundled drum spin sound.
- **Lyrics Translation** — ported for synchronized lyrics in the fullscreen player and DrainWave stage. It sends lyric lines to Google Translate when enabled.
- **Windows2000** — added as a selectable Volna theme.
- **HideVibeWheel** — hides the mood selector by default; a persistent button opens it when needed.
- **YM Old Home UI** — adds classic, alternative, and modern Wave page variants with the original animation filter controls.
- **HideYandexLogo** — mapped to Volna's logo and collection accent, with separate toggles.
- **VersionMover** — shows the Volna version badge at the top, center, or bottom of the title bar with color and opacity settings.
- **Tweaked YM Design** — maps the addon’s soft button blur, wave metadata visibility, and desaturated artwork choices to Volna controls.

## Differences from PulseSync

- These ports target equivalent Volna controls. The original scripts rely on PulseSync's web host and Yandex's page structure, so they are retained as references and are not executed inside Volna.
- The classic Wave option changes Volna's own home layout; it does not recreate Yandex's original carousel pixel for pixel.

The original addon files and included licenses remain in this folder for reference. Volna uses its own Svelte and Rust implementations for the ports above.
