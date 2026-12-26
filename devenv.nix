{ lib, ... }:

let
  manifest = lib.importTOML ./Cargo.toml;

  testFeatures = ''
    cargo test -p dizzy
    cargo test -p dizzy --no-default-features
    cargo test -p dizzy --no-default-features --features alloc
    cargo test -p dizzy-macros
  '';
in
{
  languages.rust = {
    enable = true;
    channel = "stable";
    components = [
      "rustc"
      "cargo"
      "clippy"
      "rustfmt"
      "rust-analyzer"
      "rust-src"
    ];
    targets = [ "thumbv7m-none-eabi" ];
  };

  # `devenv test` mirrors the CI jobs which use the stable toolchain. The other jobs are mirrored by
  # `devenv --profile msrv test` and `devenv --profile nightly test`.
  enterTest = ''
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
    ${testFeatures}
    cargo build -p dizzy --target thumbv7m-none-eabi --no-default-features
    cargo build -p dizzy --target thumbv7m-none-eabi --no-default-features --features alloc
  '';

  profiles.msrv.module = {
    languages.rust.version = "${manifest.workspace.package.rust-version}.0";
    enterTest = lib.mkForce testFeatures;
  };

  profiles.nightly.module = {
    languages.rust = {
      channel = lib.mkForce "nightly";
      components = [ "miri" ];
    };

    enterTest = lib.mkForce ''
      MIRIFLAGS="-Zmiri-tree-borrows -Zmiri-disable-isolation" \
      PROPTEST_CASES=16 \
      PROPTEST_DISABLE_FAILURE_PERSISTENCE=1 \
        cargo miri test -p dizzy --tests
      # the error codes of compile_fail tests are only checked on nightly
      cargo test -p dizzy --doc
    '';
  };
}
