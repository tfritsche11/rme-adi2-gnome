# D-Bus session service (io.github.tfritsche11.ADI2Control) that controls an RME ADI-2 DAC FS
# over USB-MIDI SysEx. Source: https://github.com/tfritsche11/rme-adi2-gnome
{ lib
, rustPlatform
, pkg-config
, alsa-lib
}:

rustPlatform.buildRustPackage {
  pname = "adi2-dbus-service";
  version = "0.1.0";

  src = ../adi2-dbus-service;
  cargoLock.lockFile = ../adi2-dbus-service/Cargo.lock;

  nativeBuildInputs = [ pkg-config ];
  buildInputs = [ alsa-lib ];

  meta = {
    description = "D-Bus service to control RME ADI-2 DAC FS over USB MIDI";
    license = lib.licenses.gpl3Only;
    mainProgram = "adi2-dbus-service";
    platforms = lib.platforms.linux;
  };
}
