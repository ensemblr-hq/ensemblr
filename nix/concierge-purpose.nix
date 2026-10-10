# "Send to Concierge" in KDE's Share menu: the Purpose plugin in
# integrations/kde-purpose, which starts `concierge-linux --share` with the
# files Spectacle, Gwenview or Okular hand it. Purpose loads it from
# QT_PLUGIN_PATH, so installing this package into the user's profile is enough.
#
# Its own package, not part of the Concierge build: it is a Qt plugin, so it
# has to be built against the host's Qt and KF6 and the AppImage can't carry
# it. It also has to match the Qt the user's Plasma runs, which means the
# flake's nixpkgs should follow the user's.
{
  lib,
  stdenv,
  cmake,
  kdePackages,
  # What the plugin runs; null leaves it to look `concierge-linux` up on PATH.
  # home-manager passes the Concierge package's binary.
  conciergeLinux ? null,
}:

stdenv.mkDerivation {
  pname = "concierge-purpose";
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;

  src = ../integrations/kde-purpose;

  strictDeps = true;

  nativeBuildInputs = [
    cmake
    kdePackages.extra-cmake-modules
  ];

  buildInputs = [
    kdePackages.qtbase
    kdePackages.kcoreaddons
    kdePackages.purpose
  ];

  cmakeFlags = lib.optional (conciergeLinux != null) "-DCONCIERGE_LINUX=${conciergeLinux}";

  # A plugin, not a program: there is nothing to wrap.
  dontWrapQtApps = true;

  # ECM's setup hook installs Qt plugins under lib/qt-6/plugins, the directory
  # a NixOS profile puts on QT_PLUGIN_PATH; the check keeps it there.
  doInstallCheck = true;

  installCheckPhase = ''
    runHook preInstallCheck
    test -f $out/lib/qt-6/plugins/kf6/purpose/conciergeplugin.so
    runHook postInstallCheck
  '';

  meta = {
    description = "Send to Concierge from KDE's Share menu";
    homepage = "https://github.com/psoldunov/concierge";
    platforms = lib.platforms.linux;
  };
}
