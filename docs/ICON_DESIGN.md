# Quiet Inventory

Order is expressed through broad, carefully aligned forms and useful negative space. Meticulously crafted geometry stays recognizable when reduced, with no detail depending on a large canvas.

Deep green and clean white provide a restrained material language. The green comes from the light interface's primary color, #166b4d; transparency outside the silhouette lets the mark sit naturally on different surfaces.

Rhythm comes from a few repeated divisions, balanced around a single center. Painstaking attention to spacing and proportion gives the composition clarity without shadows, textures, lettering, or decorative effects.

The shop canopy and parcel quietly connect commerce with stock. Expert execution here means a crisp silhouette and deliberate visual hierarchy, not extra ornament. The same geometry is retained across platform sizes.

## Reproduction

From the repository root on Windows, run `./scripts/generate-icon.ps1`, then `npx --no-install tauri icon app-icon.png`. The generator uses PowerShell and System.Drawing, with no added dependencies. Its 2048-pixel working canvas is downsampled to the 1024-pixel RGBA source.

The Windows-only bundle retains `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, and `icon.ico` in `src-tauri/icons`. The CLI also generates other platform assets; those are not required for NSIS and are omitted from this delivery.