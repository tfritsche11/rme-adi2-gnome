# ADI-2 DAC FS Remote for GNOME

A GNOME Shell extension that adds a panel indicator to control an **RME ADI-2 DAC FS** connected via USB.

> **Unofficial project.** This project is not affiliated with, endorsed by, or supported by
> RME Intelligent Audio Solutions. "RME", "ADI-2" and "ADI-2 DAC" are trademarks of RME
> Intelligent Audio Solutions and are used here only to name the hardware this software
> works with. For official software and support, see [rme-audio.de](https://www.rme-audio.de).

![Panel popup: output, volume, source, balance, Bass/Treble, Loudness](docs/screenshot.png)

Supported controls:

- Active output: Line Out or Phones/IEM, each with its own stored settings
- Volume (-114.5 dB … +6 dB)
- Output source (Auto, SPDIF coax, Optical, USB, USB Rec coax, USB Rec opt.)
- Balance (Left … Right)
- Bass/Treble enable + gain
- Loudness on/off

## Architecture

- `adi2-dbus-service/` — Rust D-Bus service that talks USB-MIDI SysEx to the ADI-2 DAC FS.
- `adi2-dac-fs@tfritsche11.github.io/` — GNOME Shell extension that exposes the UI and talks to the service.

## Requirements

- Linux with ALSA (`snd-seq` module loaded)
- RME ADI-2 DAC FS connected via USB
- Device setting: **MIDI Control = ON** (menu *Device Mode / DSD; Remap Keys/Diag*)
- GNOME Shell 45 to 50
- Cargo + Rust toolchain (for building the service)

## Quick install

```bash
./install.sh
```

This builds the Rust service, installs the systemd user service, and installs/enables the GNOME extension.

## Manual build

### D-Bus service

On NixOS or with nix-shell:

```bash
cd adi2-dbus-service
nix-shell -p cargo pkg-config alsa-lib --run 'cargo build --release'
```

On other distributions you need Cargo, pkg-config and the ALSA development libraries (`libasound2-dev` on Debian/Ubuntu, `alsa-lib` on Fedora/Arch).

Copy the binary somewhere permanent:

```bash
mkdir -p ~/.local/bin
cp target/release/adi2-dbus-service ~/.local/bin/
```

## Run the D-Bus service

### Manual

```bash
~/.local/bin/adi2-dbus-service
```

### Systemd user service

```bash
cp adi2-dbus.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now adi2-dbus.service
```

## Install the GNOME extension

```bash
cp -r adi2-dac-fs@tfritsche11.github.io ~/.local/share/gnome-shell/extensions/
```

Then enable it in **Extensions** or via gsettings:

```bash
gnome-extensions enable adi2-dac-fs@tfritsche11.github.io
```

Log out and back in if the extension does not appear.

## USB-MIDI protocol

The ADI-2 DAC FS is controlled via MIDI SysEx on its USB-MIDI port. The protocol is RME's
("MIDI-Protocol for RME ADI-2 DAC, ADI-2 Pro and ADI-2/4 Pro SE/EX"). RME publishes it,
together with the MIDI table, with its ADI-2 Remote software on
[rme-audio.de](https://www.rme-audio.de). RME's documents are copyrighted by RME and are not
included in this repository. Thanks to RME for documenting the protocol openly and for making
hardware worth writing software for.

## Credits

This project builds directly on
[**open-adi2-control**](https://github.com/shells-dw/open-adi2-control) by
[shells-dw](https://github.com/shells-dw), a full-featured Linux remote for the ADI-2 series.
If you want more than a panel indicator (EQ, presets, all ADI-2 models, tray icon), use that
project.

- `adi2-dbus-service/src/protocol.rs`, the SysEx codec, is copied unchanged from
  open-adi2-control's `src-tauri/src/protocol.rs`.
- `adi2-dbus-service/src/midi.rs` is derived from open-adi2-control's `src-tauri/src/seq.rs`.

Both are licensed under GPL-3.0-or-later. Thank you, shells-dw. See [NOTICE.md](NOTICE.md)
for details.

## License

GPL-3.0-or-later, see [LICENSE](LICENSE). This is required because the project contains code
from open-adi2-control, which is licensed GPL-3.0-or-later.


## Nix flake

The flake exports `packages.<system>.adi2-dbus-service` and `packages.<system>.gnome-extension`.

```bash
nix build .#adi2-dbus-service
nix build .#gnome-extension
```

On NixOS, add the extension package to `environment.systemPackages`, add `adi2-dac-fs@tfritsche11.github.io` to
`org/gnome/shell/enabled-extensions`, and run the service as a systemd user unit with
`ExecStart = lib.getExe adi2-dbus-service`.
