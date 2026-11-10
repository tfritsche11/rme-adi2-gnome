# GNOME Shell extension: RME ADI-2 DAC FS panel indicator (top bar, right side).
# Talks to adi2-dbus-service over the session bus.
{ lib
, stdenvNoCC
}:

stdenvNoCC.mkDerivation {
  pname = "gnome-shell-extension-adi2-dac-fs";
  version = "1";

  src = builtins.path {
    name = "adi2-dac-fs-extension-src"; # "@" is not allowed in store path names
    path = ../. + "/adi2-dac-fs@tfritsche11.github.io";
  };

  dontBuild = true;

  installPhase = ''
    runHook preInstall
    dir=$out/share/gnome-shell/extensions/adi2-dac-fs@tfritsche11.github.io
    mkdir -p $dir
    cp -r ./* $dir/
    runHook postInstall
  '';

  passthru.extensionUuid = "adi2-dac-fs@tfritsche11.github.io";

  meta = {
    description = "Control RME ADI-2 DAC FS from the GNOME top bar";
    license = lib.licenses.gpl3Only;
    platforms = lib.platforms.linux;
  };
}
