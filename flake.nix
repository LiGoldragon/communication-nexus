{
  description = "The Communication Nexus: the channel between the living and the flows, over Matrix, one thread per thing communicated.";
  inputs.base.url = "git+https://github.com/LiGoldragon/build-base?ref=refs/heads/main&rev=a019d3d7daedec5f799fbd11ec85b432a36eb15a";
  inputs.ethos.url = "git+https://github.com/LiGoldragon/ethos-zero?ref=refs/heads/main&rev=75fa8a10689914efbead641e12c85e787e719a79";
  inputs.ethos.inputs.base.follows = "base";
  outputs =
    { self, base, ethos }:
    let
      lib = base.inputs.nixpkgs.lib;
      cargoNix = ./Cargo.nix;
      # What the pair launcher starts both processes with: the admission
      # every frame between them is read and written within, and the text
      # budget the translator reads within.
      pairing = {
        frameDeadlineMilliseconds = 70000;
        frameCapacityBytes = 8388608;
        retryDelayMilliseconds = 25;
        textNodeLimit = 1048576;
        textDepthLimit = 64;
      };
      # How the renderer's browser is driven: the shortest window it paints
      # whole, in CSS pixels; headless Chromium leaves a shorter window's
      # lower rows blank.
      rendering = {
        windowFloor = 150;
      };
      workspaces = lib.genAttrs base.lib.systems (
        system:
        let
          pkgs = base.lib.contexts.${system}.pkgs;
          composed = base.lib.workspace.${system} { inherit cargoNix; };
          # A member built with the features its binaries are written for:
          # the daemon's plain, the translator's with text.
          daemon = composed.binaries "communication-nexus-daemon" [ ];
          built = composed.binaries "communication-translator" [ "default" "text" ];
          translator = pkgs.runCommand "communication-translator" { } ''
            mkdir -p "$out/bin"
            cp ${built}/bin/communication-translator "$out/bin/communication-translator"
          '';
          # The Mermaid bundle the book tools draw with, and the browser that
          # runs it.
          mermaid = pkgs.fetchurl {
            url = "https://cdn.jsdelivr.net/npm/mermaid@11.16.1/dist/mermaid.min.js";
            hash = "sha256-GDJ773DZb7UF/nKH2fanNi6/B/9ldt36/7Ggbz4aKVQ=";
          };
          browser = pkgs.chromium;
          # The Matrix client: one Matrix call a run, on mautrix-go, its verb
          # the one argument and its request and answer JSON. One source at
          # one version with the crates.
          matrix = pkgs.buildGoModule {
            pname = "communication-matrix";
            version = (lib.importTOML ./crates/communication-emission/Cargo.toml).package.version;
            src = ./matrix;
            subPackages = [ "cmd/communication-matrix" ];
            vendorHash = "sha256-5za1SlmLDzo1YbnQ+vlaMZRG4l/9dEavO9SYoyBBbFc=";
            env.CGO_ENABLED = "0";
          };
          cli = pkgs.runCommand "communication-nexus-cli" { } ''
            mkdir -p "$out/bin" "$out/libexec"
            for executable in communication communication-mcp communication-reference-mcp communication-meta say; do
              cp ${built}/bin/$executable "$out/bin/$executable"
            done
            cp ${built}/bin/communication-pair "$out/libexec/communication-pair-launcher"
            cp ${built}/bin/communication-render "$out/libexec/communication-render-launcher"
          '';
          pair = pkgs.writeShellScriptBin "communication-pair" ''
            if [[ $# -ne 1 ]]; then
              echo "usage: communication-pair '<Place>'" >&2
              exit 64
            fi
            exec ${cli}/libexec/communication-pair-launcher "$1" \
              ${daemon}/bin/communication-nexus \
              ${translator}/bin/communication-translator \
              ${toString pairing.frameDeadlineMilliseconds} \
              ${toString pairing.frameCapacityBytes} \
              ${toString pairing.retryDelayMilliseconds} \
              ${toString pairing.textNodeLimit} \
              ${toString pairing.textDepthLimit}
          '';
          # The chart renderer: the Engine datom is the browser, the flags
          # every run of it takes, the bundle and the window floor; its one
          # argument is the Look, a word the translator is tuned with.
          renderer = pkgs.writeShellScriptBin "communication-render" ''
            exec ${cli}/libexec/communication-render-launcher \
              '{ ${browser}/bin/chromium [ --headless=new --no-sandbox --disable-gpu --disable-dev-shm-usage --no-first-run --no-default-browser-check --disable-background-networking --disable-component-update --disable-extensions --disable-sync «--host-resolver-rules=MAP * ~NOTFOUND» --virtual-time-budget=15000 ] ${mermaid} ${toString rendering.windowFloor} }' \
              "$@"
          '';
          default = pkgs.symlinkJoin {
            name = "communication-nexus";
            paths = [ daemon translator cli pair renderer matrix ];
          };
        in
        {
          inherit daemon translator cli pair renderer matrix default;
          # The member's own package is its binaries with text, never with
          # default features alone.
          communication-translator = built;
        }
      );
      workspace = base.lib.workspaceOutputs {
        inherit cargoNix;
        # The translator's lanes, its process and its CLIs are written for
        # text, so its tests are built with it.
        memberChecks =
          { check, ... }:
          {
            communication-translator = check "communication-translator" [ "default" "text" ];
            communication-emission = check "communication-emission" [ "default" "emitting" ];
          };
        extraChecks =
          { pkgs, toolchain, ... }:
          {
            fmt = pkgs.runCommand "communication-nexus-fmt" { nativeBuildInputs = [ toolchain ]; } ''
              cd ${./crates}
              rustfmt --edition 2024 --check \
                communication-nexus/src/{lib,carried,carrying,configuring,diagnosing,figuring,hearing,inbox,intake,naming,nexus,parting,referencing,store,surveying,unfolding}.rs \
                communication-nexus/tests/{carrying,hearing,parting,unfolding}.rs \
                communication-nexus/tests/fake/mod.rs \
                communication-emission/src/{lib,calling,emitting,markdown,matrix,picturing,texting}.rs \
                communication-emission/tests/{calling,drawing,matrix,surveying,texting}.rs \
                communication-emission/tests/place/mod.rs \
                communication-translator/src/{lib,mcp,rendering,translating}.rs \
                communication-translator/src/bin/{communication,communication-mcp,communication-reference-mcp,communication-meta,communication-translator,communication-pair,communication-render,say}.rs \
                communication-translator/tests/mcp.rs \
                communication-nexus-daemon/src/{lib,bootstrap,emitting,main,serving}.rs
              touch "$out"
            '';
            generated = pkgs.runCommand "communication-nexus-generated" {
              configuration = ./checks/configuration;
              nativeBuildInputs = [ ethos.packages.${pkgs.stdenv.hostPlatform.system}.ethos-zero ];
            } ''
              export XDG_CONFIG_HOME="$configuration"
              emission=${./crates/communication-emission/ethos}
              ethos-zero "Generate.{ [ $emission/emission.ethos ] $PWD/generated }"
              diff -u ${./crates/communication-emission/src/generated}/emission.rs generated/emission.rs
              ethos-zero "Generate.{ [ $emission/programs.ethos ] $PWD/generated }"
              diff -u ${./crates/communication-emission/src/generated}/programs.rs generated/programs.rs
              ethos-zero "Generate.{ [ $emission/flow.ethos ] $PWD/generated }"
              diff -u ${./crates/communication-emission/src/generated}/flow.rs generated/flow.rs
              core=${./crates/communication-nexus/ethos}
              ethos-zero "Generate.{ [ $core/matrix.ethos $core/library.ethos ] $PWD/generated }"
              for file in matrix library; do
                diff -u ${./crates/communication-nexus/src/generated}/$file.rs generated/$file.rs
              done
              translator=${./crates/communication-translator/ethos}
              ethos-zero "Generate.{ [ $translator/mcp.ethos ] $PWD/generated }"
              diff -u ${./crates/communication-translator/src/generated}/mcp.rs generated/mcp.rs
              ethos-zero "Generate.{ [ $translator/render.ethos ] $PWD/generated }"
              diff -u ${./crates/communication-translator/src/generated}/render.rs generated/render.rs
              touch "$out"
            '';
          };
      };
    in
    {
      packages = lib.mapAttrs (system: packages: workspace.packages.${system} // packages) workspaces;
      inherit (workspace) checks devShells;
    };
}
