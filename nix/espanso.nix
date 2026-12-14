{
  lib,
  stdenv,
  rustPlatform,
  coreutils,
  dbus,
  fontconfig,
  libGL,
  libpng,
  libX11,
  libXcursor,
  libXi,
  libXrandr,
  libxcb,
  libxkbcommon,
  libXtst,
  openssl,
  pkg-config,
  setxkbmap,
  vulkan-loader,
  wayland,
  wl-clipboard,
  wxwidgets_3_2,
  xclip,
  xdotool,
  waylandSupport ? false,
  guiSupport ? false,
  buildType ? "release",
}:
# espanso with wayland support is only supported on linux systems
assert stdenv.hostPlatform.isDarwin -> !waylandSupport;
let
  espansoCargo = with builtins; (fromTOML (readFile ../espanso/Cargo.toml));
  # per default espanso is built with X11 support
  x11Support = stdenv.hostPlatform.isLinux && !waylandSupport;
in
rustPlatform.buildRustPackage {
  pname = espansoCargo.package.name;
  inherit (espansoCargo.package) version;

  cargoLock.lockFile = ../Cargo.lock;
  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../espanso
      (lib.fileset.fromSource (lib.sources.sourceByRegex ../. [ "^espanso-.*" ]))
      ../scripts
      ../Cargo.lock
      ../Cargo.toml
    ];
  };

  buildInputs = [
    libpng
    wxwidgets_3_2
  ]
  ++ lib.optionals stdenv.hostPlatform.isLinux [
    dbus
    libxkbcommon
    openssl
    setxkbmap
  ]
  ++ lib.optionals waylandSupport [
    wl-clipboard
  ]
  ++ lib.optionals x11Support [
    libxcb.dev
    libX11
    libXi
    libXtst
    xclip
    xdotool
  ]
  ++ lib.optionals (guiSupport && stdenv.hostPlatform.isLinux) [
    fontconfig
    wayland
  ]
  ++ lib.optionals (guiSupport && x11Support) [
    libXcursor
    libXrandr
  ];
  nativeBuildInputs = [
    pkg-config
    wxwidgets_3_2
  ];

  inherit buildType;

  cargoBuildFlags = [
    "-p"
    "espanso"
  ];
  cargoTestFlags = [
    "-p"
    "espanso"
  ];

  buildNoDefaultFeatures = true;
  buildFeatures = [
    "modulo"
  ]
  ++ lib.optionals waylandSupport [
    "wayland"
  ]
  ++ lib.optionals guiSupport [
    (if waylandSupport then "gui-wayland" else "gui")
  ]
  ++ lib.optionals stdenv.hostPlatform.isLinux [
    "vendored-tls"
  ]
  ++ lib.optional stdenv.hostPlatform.isDarwin [
    "native-tls"
  ];

  postPatch = lib.optionalString stdenv.hostPlatform.isDarwin ''
    substituteInPlace scripts/create_bundle.sh \
      --replace-fail target/mac/ $out/Applications/ \
      --replace-fail /bin/echo ${coreutils}/bin/echo
    patchShebangs scripts/create_bundle.sh
    substituteInPlace espanso/src/res/macos/Info.plist \
      --replace-fail "<string>espanso</string>" "<string>${placeholder "out"}/Applications/Espanso.app/Contents/MacOS/espanso</string>"
    substituteInPlace espanso/src/path/macos.rs  espanso/src/path/linux.rs \
      --replace-fail '"/usr/local/bin/espanso"' '"${placeholder "out"}/bin/espanso"'
  '';

  postInstall =
    if stdenv.hostPlatform.isDarwin then
      ''
        ${stdenv.shell} ./scripts/create_bundle.sh $out/bin/espanso
      ''
    else
      ''
        install -Dm644 espanso/src/res/linux/espanso.desktop $out/share/applications/espanso.desktop
        install -Dm644 espanso/src/res/linux/espanso.png $out/share/pixmaps/espanso.png
      '';

  postFixup = lib.optionalString (guiSupport && stdenv.hostPlatform.isLinux) ''
    patchelf --add-rpath "${
      lib.makeLibraryPath (
        [
          libGL
          libxkbcommon
          vulkan-loader
          wayland
        ]
        ++ lib.optionals x11Support [
          libX11
          libxcb
          libXcursor
          libXrandr
          libXi
        ]
      )
    }" "$out/bin/espanso"
  '';

  meta = {
    description = "A cross-platform Text Expander written in Rust";
    homepage = "https://espanso.org/";
    license = lib.licenses.gpl3Plus;
    mainProgram = "espanso";
  };
}
