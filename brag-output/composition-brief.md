# HyperFrames Composition Brief: StockEasy

## Objective
Produce the requested comprehensive tutorial, narrated in French with burned-in Arabic subtitles. This is intentionally a long instructional video, not the default short /brag promo.

## Output
- Editable project: `composition/`
- Local MP4: `brag.mp4`
- Settled poster: `brag.jpg`, also used for frame zero.
- Arabic and French subtitle sidecars, chapter timestamps and a concise French share caption.
- 1920 x 1080, 30 fps. Exact duration follows measured narration.

## Sources and claims
Use current `src/screens`, `src/lib/print`, language catalogs, `README.md` and the application's icon and fonts. Capture an isolated in-memory Rust backend through the existing test transport pattern. Never open the user's business database. The app has changed since the initial implementation; historical screenshots or binaries are not authoritative.

Respect the distinction between a browser demonstration of real backend workflows and native acceptance. Do not claim installation, restart persistence or physical printing has been verified. Explain backup precautions as documentation, not as a demonstrated backup feature.

## Visual direction
Use the current light theme: #eef1ef, #ffffff, #16201c, #0e6847 and #12201a. Manrope headings, IBM Plex Sans UI, local Arabic-capable font for captions. Use genuine screen captures and readable, settled framing. Restrained chapter titles and a progress indicator. No fabricated UI or marketing metrics. Reserve the lower caption area so the Arabic does not obscure controls.

## Structure
Follow `brag-plan.md` and the detailed bilingual script. Show setup, navigation, dashboard, notifications, settings, roles, catalog, customers and debts, stock, register operations, checkout, refunds, documents, reports, print design, preferences and data care. Capture forms as well as resulting records.

## Sound and captions
Local Kokoro, voice `ff_siwis`, French phonemizer. One measured audio segment per bilingual cue. Voice only: intentional absence of music and SFX for instructional clarity. No music-reactive effects. Arabic is translated cue by cue, with RTL shaping and an embedded font. Keep captions to readable lines with actual audio-derived timing. Provide UTF-8 SRT files too.

## Implementation and acceptance
Use current HyperFrames composition, data attributes and deterministic timeline guidance. Local assets and rendering only; no upload or publishing. Run the full HyperFrames check gate and inspect representative frames from every chapter. Verify output video and audio duration, subtitle coverage, font rendering and first/last frames. Preserve the app source and existing user changes.