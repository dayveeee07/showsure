# Source and licensing

ShowSure's application and the rehearsal lyrics are original. The rehearsal still and MP4 contain procedural gradients and a sine tone rendered with FFmpeg. No FFmpeg executable, library, font, photograph, or music recording is bundled with those fixtures.

The native app uses eframe and egui for the interface and projector window, Microsoft Windows Rust bindings for monitor and media APIs, rfd for native file selection, image for still decoding, Serde and serde_json for local state, and tiny_http for the loopback OBS Browser Source. The resolved dependency versions are recorded in [Cargo.lock](../Cargo.lock). The source packages declare their licenses in their Cargo manifests. The default epaint font package additionally supplies the SIL Open Font License and Ubuntu Font Licence. Preserve dependency copyright and license notices when redistributing a build.

The executable embeds the publisher's public-domain World English Bible Protestant edition. The bundled source, edition, provenance and trademark terms are recorded with the Scripture data. [Bundled Scripture](../assets/scripture/README.md)

## Native operator assets

| Asset | Pinned source | Redistribution |
| --- | --- | --- |
| Inter Regular, Medium and SemiBold static TTFs | [Inter 4.1 release](https://github.com/rsms/inter/releases/tag/v4.1), from extras/ttf | SIL Open Font License 1.1. Keep the copyright and license with redistributed copies. [Bundled notice](../assets/ui/Inter-OFL.txt) |
| Phosphor Regular icon TTF | [@phosphor-icons/web 2.1.2](https://github.com/phosphor-icons/web/tree/v2.1.2), from src/regular | MIT. Keep the copyright and permission notice with redistributed copies. [Bundled notice](../assets/ui/Phosphor-MIT.txt) |

The font files and their notices are embedded in the executable. The notices are available under **Setup → Third-party notices**. The two legacy output renderers retain their existing use of system typography.

## Online hymn search

On opening **Add Song → Search songs → Online hymns**, ShowSure retrieves the Open Hymnal Project lyrics-only export over HTTPS. Search text is matched locally. The app imports only entries marked public domain for the whole edition by the publisher and stores their lyrics, credits and source attribution when the operator adds an entry. The catalog is fetched at runtime and no hymnal files are bundled. The integration was checked against the November 2026 edition. The publisher describes US public-domain status and asks users in other countries to check local rights. [Catalog](https://openhymnal.org/alllyrics.html) · [Copying terms](https://openhymnal.org/copying.html)
