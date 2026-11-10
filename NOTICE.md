# Notices

- **open-adi2-control** by shells-dw (https://github.com/shells-dw/open-adi2-control,
  GPL-3.0-or-later):
  - `adi2-dbus-service/src/protocol.rs` is copied unchanged from `src-tauri/src/protocol.rs`
    (commit `d84f918b7366652c81bfbbd9691f07273ad41869`).
  - `adi2-dbus-service/src/midi.rs` is derived from `src-tauri/src/seq.rs`.
- **RME ADI-2 MIDI protocol**: the SysEx protocol is RME's ("MIDI-Protocol for RME ADI-2 DAC,
  ADI-2 Pro and ADI-2/4 Pro SE/EX", version 1.0, published by RME with ADI-2 Remote). RME's
  protocol documents are not included in this repository. This project contains no RME code.
- **Trademarks**: RME, ADI-2, ADI-2 DAC and ADI-2 Remote are trademarks of RME Intelligent
  Audio Solutions. They are used here only to name the hardware this software works with.
  This project is not affiliated with, endorsed by, or supported by RME.
- **Rust crates** listed in `adi2-dbus-service/Cargo.lock` are used under their own licenses.
