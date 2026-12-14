# Volna PulseSync

Лёгкий нативный клиент для **Яндекс Музыки** и **SoundCloud** на **Tauri v2 (Rust + Svelte 5 + WebGL2)**.

Это отдельная рабочая копия проекта Volna с интеграциями PulseSync. Она хранит настройки, историю и кэш отдельно от исходного приложения (`Volna-PulseSync` в папке данных пользователя), поэтому можно запускать её независимо.

## Возможности
- **Нативный Rust-аудиодвижок** (`symphonia` + `cpal` + `rustfft`): декодирование и 32-полосный FFT-анализ баса на 60 FPS без Electron и WebAudio.
- **DrainWave UI**: жидкий WebGL2-шейдер из цветов обложки, нативное стекло Windows Mica/Acrylic, пульсация обложки, вспышка краёв экрана, частицы, полноэкранная сцена с винилом и синхронной кинетической лирикой.
- **Два источника в одном плеере**: Яндекс Музыка (напрямую, без VPN) + SoundCloud (с опциональным прокси только для SoundCloud в настройках).
- **Встроенные модули**:
  - **FckCensor** — автоматическая база `FckCensorData`, включая восстановление порядка и доступных записей альбома, если они присутствуют в каталоге, + ручная подмена названий, обложек и аудиопотоков.
  - **Slopless** — детекция ИИ-треков (бейдж `ИИ`, автопропуск или дизлайк).
  - **BetterInfo** — расширенная информация о треке, альбоме, качестве и источнике.
  - **Custom Fonts** — подключение локальных `.ttf / .otf / .woff2` шрифтов.
  - **YandexMusicTime** — учёт времени прослушивания за сегодня и всё время.
  - **CoverDownloader** — сохранение обложек в максимальном разрешении.
  - **CopyTrackName** — копирование по кнопке или `Ctrl+Shift+C`.
  - **Hide TitleBar Buttons** — автоскрытие кнопок управления окном.
- **Автообновления** через GitHub Releases (`tauri-plugin-updater`).
- **Новые темы**: Яндекс Музыка Dark, AMOLED True Black, Ocean Night и Windows 2000, наряду с исходными Apple × DrainWave и Persona.
- **Порты аддонов из установленного PulseSync**: TrackFollow (12 слотов), Yakubovich, Lyrics Translation, YM Old Home UI, HideVibeWheel, HideYandexLogo, VersionMover, Tweaked YM Design и тема Windows 2000. Оригинальные файлы аддонов хранятся в `reference/pulsesync-addons`; карта портирования — в `reference/pulsesync-addons/PORTING.md`.

## Разработка
```bash
npm install
npm run tauri dev
```

## Сборка релиза через GitHub
1. Замени `OWNER/volna` в `src-tauri/tauri.conf.json` на свой GitHub-репозиторий.
2. Сделай push тега вида `v0.1.0` — GitHub Actions автоматически соберёт `.exe`-установщик и опубликует релиз с `latest.json`.
