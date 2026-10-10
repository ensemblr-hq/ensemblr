# The "Send to Concierge" browser extension, laid out for Firefox and Chromium,
# and the native messaging host manifests that let it reach `concierge`.
#
# Plain files, no build step. The host program itself ships in the main
# package; pass its path as `hostPath` to get the host manifests. The
# home-manager module does that and links them into the browsers' directories.
{
  lib,
  stdenvNoCC,
  jq,
  zip,
  unzip,
  # Absolute path of the native messaging host, substituted for `@host@`.
  hostPath ? null,
}:

let
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;
  hostName = "com.theswisscheese.concierge";
in
stdenvNoCC.mkDerivation {
  pname = "concierge-browser";
  inherit version;

  src = ../integrations/browser;

  nativeBuildInputs = [
    jq
    zip
    unzip
  ];

  dontConfigure = true;
  dontBuild = true;

  installPhase = ''
    runHook preInstall

    browser=$out/share/concierge/browser
    for target in firefox chromium; do
      mkdir -p "$browser/$target"
      install -m644 manifest.$target.json "$browser/$target/manifest.json"
      install -m644 src/background.js "$browser/$target/background.js"
      install -d "$browser/$target/icons"
      install -m644 icons/*.png "$browser/$target/icons/"
    done

    # Sorted list, fixed mtimes and no extra attributes: the same bytes every time.
    (
      cd "$browser/firefox"
      find . -type f -exec touch -d "@$SOURCE_DATE_EPOCH" {} +
      find . -type f -printf '%P\n' | LC_ALL=C sort | zip -X -q "$browser/concierge-firefox.xpi" -@
    )
    ${lib.optionalString (hostPath != null) ''
      for target in firefox chromium; do
        mkdir -p "$browser/host/$target"
        substitute host/$target.json "$browser/host/$target/${hostName}.json" \
          --replace-fail @host@ ${lib.escapeShellArg hostPath}
      done
    ''}

    runHook postInstall
  '';

  doInstallCheck = true;
  installCheckPhase = ''
    runHook preInstallCheck

    find "$out" -name '*.json' -print0 | xargs -0 -n1 jq empty
    for target in firefox chromium; do
      test "$(jq -r .version "$out/share/concierge/browser/$target/manifest.json")" = "${version}" \
        || { echo "$target manifest version differs from the workspace's ${version}" >&2; exit 1; }
    done
    unzip -l "$out/share/concierge/browser/concierge-firefox.xpi" | grep -q ' manifest.json$'

    runHook postInstallCheck
  '';

  meta = {
    description = "Send to Concierge: browser extension and native messaging host manifests";
    homepage = "https://github.com/psoldunov/concierge";
    platforms = lib.platforms.linux;
  };
}
