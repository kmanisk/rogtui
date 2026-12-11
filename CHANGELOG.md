# Changelog

## v0.1.6

### Improved
- Faster Voice Pulse, Audio Pulse, Audio Wave and Ambient Audio Sync response with shorter audio buffers and a shared 33 ms update cadence.
- More responsive ambient color transitions with adaptive capture pacing and failure backoff.
- Context-sensitive RGB controls, shortcuts and help: only show presets, color pickers and hex input when supported by the selected effect.

### Fixed
- Synchronize keyboard brightness and Aura modes with hardware changes, including ASUS function-key shortcuts.
- Prevent stale saved RGB state, lost concurrent brightness changes and obsolete color editors.
- Preserve native lighting modes during brightness changes and apply software palettes correctly.

[Earlier releases](https://github.com/kmanisk/rogtui/releases)
