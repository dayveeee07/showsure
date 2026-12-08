# Source and licensing

ShowSure's application and the rehearsal lyrics are original. The rehearsal still and MP4 contain procedural gradients and a sine tone rendered with FFmpeg. No FFmpeg executable, library, font, photograph, or music recording is bundled with those fixtures.

The native app uses eframe and egui for the interface and projector window, Microsoft Windows Rust bindings for monitor and media APIs, rfd for native file selection, image for still decoding, Serde and serde_json for local state, and tiny_http for the loopback OBS Browser Source. The resolved dependency versions are recorded in [Cargo.lock](../Cargo.lock). The source packages declare their licenses in their Cargo manifests. The default epaint font package additionally supplies the SIL Open Font License and Ubuntu Font Licence. Preserve dependency copyright and license notices when redistributing a build.

The executable embeds the publisher's public-domain World English Bible Protestant edition. The bundled source, edition, provenance and trademark terms are recorded with the Scripture data. [Bundled Scripture](../assets/scripture/README.md)
