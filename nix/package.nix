{
  lib,
  stdenv,
  makeRustPlatform,
  rustToolchain,
  pkg-config,
  cmake,
  perl,
  protobuf,
  dav1d,
  graphprotocol,
}:
let
  rustPlatform = makeRustPlatform {
    cargo = rustToolchain;
    rustc = rustToolchain;
  };

  filteredSrc = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../crates
      ../assets/fonts
      ../configs/gap.toml
      ../configs/gap.prod.toml
      ../configs/providers.example.toml
      ../configs/policies
      ../LICENSE
      ../README.md
    ];
  };
in
rustPlatform.buildRustPackage {
  pname = "omni-utility";
  version = "0.1.0";

  src = filteredSrc;

  unpackPhase = ''
    runHook preUnpack
    mkdir -p mini_tools
    cp -r ${filteredSrc}/. mini_tools/
    chmod -R u+w mini_tools
    ln -s ${graphprotocol} GraphProtocol
    sourceRoot=mini_tools
    runHook postUnpack
  '';

  cargoLock = {
    lockFile = ../Cargo.lock;
  };

  cargoBuildFlags = [
    "-p"
    "omni-utility-cli"
    "-p"
    "omni-utility-server"
  ];

  nativeBuildInputs = [
    pkg-config
    cmake
    perl
    protobuf
  ];

  buildInputs = lib.optionals stdenv.hostPlatform.isLinux [
    dav1d
  ];

  PROTOC = "${protobuf}/bin/protoc";
  PROTOC_INCLUDE = "${protobuf}/include";

  # Workspace tests run in CI; skip during Nix package builds to avoid sandbox network/PDFium assumptions.
  doCheck = false;

  postInstall = ''
    mkdir -p $out/share/omni-utility/configs/policies
    cp configs/gap.toml configs/gap.prod.toml configs/providers.example.toml $out/share/omni-utility/configs/
    cp configs/policies/* $out/share/omni-utility/configs/policies/
  '';

  meta = {
    description = "522 offline native Rust utility tools and a GAP v2.2.0 gateway (Infinite Agent Labs)";
    homepage = "https://vnknowledge2014.github.io/omni-mini-tools/";
    license = lib.licenses.asl20;
    mainProgram = "omni-utility";
    platforms = [
      "x86_64-linux"
      "aarch64-linux"
      "aarch64-darwin"
    ];
  };
}
