{
  description = "The Communication Nexus: the channel between the living and the flows, over Matrix, one thread per thing communicated.";
  inputs.base.url = "git+https://github.com/LiGoldragon/build-base?ref=refs/heads/main&rev=a019d3d7daedec5f799fbd11ec85b432a36eb15a";
  inputs.logos.url = "git+https://github.com/LiGoldragon/logos-zero?ref=refs/heads/main&rev=750804a0b434367d558c5fd5ab0a198effc6ccd2";
  inputs.logos.inputs.base.follows = "base";
  outputs =
    { self, base, logos }:
    let
      lib = base.inputs.nixpkgs.lib;
      cargoNix = ./Cargo.nix;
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
          nexus = composed.binaries "communication-nexus" [ ];
          # Everything here that reads or writes text: the translator, the
          # tools of a thread without a shell, `say`, and the drawing program.
          text = composed.binaries "communication-translator" [ "default" ];
          translatorWith = rawRenderer: pkgs.runCommand "communication-translator" { nativeBuildInputs = [ pkgs.makeWrapper ]; } ''
            mkdir -p "$out/bin"
            for executable in communication-mcp communication-reference-mcp say ${lib.optionalString rawRenderer "communication-render"}; do
              cp ${text}/bin/$executable "$out/bin/$executable"
            done
            makeWrapper ${text}/bin/communication-translator "$out/bin/communication-translator" \
              --set-default COMMUNICATION_PACKAGED_MATRIX ${matrix}/bin/communication-matrix
          '';
          translator = translatorWith false;
          # The Mermaid bundle the book tools draw with, and the browser that
          # runs it.
          mermaid = pkgs.fetchurl {
            url = "https://cdn.jsdelivr.net/npm/mermaid@11.16.1/dist/mermaid.min.js";
            hash = "sha256-GDJ773DZb7UF/nKH2fanNi6/B/9ldt36/7Ggbz4aKVQ=";
          };
          browser = pkgs.chromium;
          # The Matrix client: one operation a run, on mautrix-go, its fixed
          # settings before its verb and its request and answer JSON.
          # One source at one version with the crates.
          matrix = pkgs.buildGoModule {
            pname = "communication-matrix";
            version = (lib.importTOML ./crates/communication-emission/Cargo.toml).package.version;
            src = ./matrix;
            subPackages = [ "cmd/communication-matrix" ];
            vendorHash = "sha256-5za1SlmLDzo1YbnQ+vlaMZRG4l/9dEavO9SYoyBBbFc=";
            env.CGO_ENABLED = "0";
          };
          # The chart renderer: the Engine datom is the browser, the flags
          # every run of it takes, the bundle and the window floor; its one
          # argument is the Look, a word the translator is tuned with.
          renderer = pkgs.writeShellScriptBin "communication-render" ''
            exec ${text}/bin/communication-render \
              '{ ${browser}/bin/chromium [ --headless=new --no-sandbox --disable-gpu --disable-dev-shm-usage --no-first-run --no-default-browser-check --disable-background-networking --disable-component-update --disable-extensions --disable-sync «--host-resolver-rules=MAP * ~NOTFOUND» --virtual-time-budget=15000 ] ${mermaid} ${toString rendering.windowFloor} }' \
              "$@"
          '';
          default = pkgs.symlinkJoin {
            name = "communication-nexus";
            paths = [ nexus translator renderer matrix ];
          };
        in
        {
          inherit translator renderer matrix default;
          # Each member's own package is its binaries.
          communication-nexus = nexus;
          communication-translator = translatorWith true;
        }
      );
      workspace = base.lib.workspaceOutputs {
        inherit cargoNix;
        # The Nexus takes the emissions' types alone; their tests are of what
        # the translator does with them.
        memberChecks =
          { check, ... }:
          {
            communication-emission = check "communication-emission" [ "default" "emitting" ];
          };
        extraChecks =
          { pkgs, toolchain, ... }:
          let
            packages = workspaces.${pkgs.stdenv.hostPlatform.system};
            playedBinaries = pkgs.symlinkJoin {
              name = "communication-played-binaries";
              paths = [ packages.communication-nexus packages.translator ];
            };
          in
          {
            matrix = packages.matrix;
            played = pkgs.runCommand "communication-played" { nativeBuildInputs = [ pkgs.python3 ]; } ''
              for trial in gap partial refusal crash replay empty_checkpoint multipart_bytes pacing stationary_gap flow_away; do
                python3 ${./checks/played.py} ${playedBinaries}/bin ${packages.matrix}/bin/communication-matrix "$trial"
              done
              touch "$out"
            '';
            fmt = pkgs.runCommand "communication-nexus-fmt" { nativeBuildInputs = [ toolchain ]; } ''
              cd ${./crates}
              rustfmt --edition 2024 --check \
                communication-nexus/src/{lib,carried,carrying,configuring,diagnosing,figuring,hearing,inbox,intake,main,nexus,parting,referencing,store,surveying,unfolding}.rs \
                communication-nexus/tests/{carrying,hearing,parting,unfolding}.rs \
                communication-nexus/tests/fake/mod.rs \
                communication-emission/src/{lib,calling,delivery,emitting,markdown,matrix,picturing,policy,texting}.rs \
                communication-emission/tests/{calling,drawing,matrix,surveying,texting}.rs \
                communication-emission/tests/place/mod.rs \
                communication-translator/src/{lib,main,mcp,rendering}.rs \
                communication-translator/src/bin/{communication-mcp,communication-reference-mcp,communication-render,say}.rs \
                communication-translator/tests/mcp.rs
              touch "$out"
            '';
            generated = pkgs.runCommand "communication-nexus-generated" {
              configuration = ./checks/configuration;
              nativeBuildInputs = [ logos.packages.${pkgs.stdenv.hostPlatform.system}.logos-zero ];
            } ''
              export XDG_CONFIG_HOME="$configuration"
              emission=${./crates/communication-emission/logos}
              logos-zero "Generate.{ [ $emission/emission.logos ] $PWD/generated }"
              diff -u ${./crates/communication-emission/src/generated}/emission.rs generated/emission.rs
              logos-zero "Generate.{ [ $emission/programs.logos ] $PWD/generated }"
              diff -u ${./crates/communication-emission/src/generated}/programs.rs generated/programs.rs
              logos-zero "Generate.{ [ $emission/flow.logos ] $PWD/generated }"
              diff -u ${./crates/communication-emission/src/generated}/flow.rs generated/flow.rs
              core=${./crates/communication-nexus/logos}
              logos-zero "Generate.{ [ $core/matrix.logos $core/library.logos ] $PWD/generated }"
              for file in matrix library; do
                diff -u ${./crates/communication-nexus/src/generated}/$file.rs generated/$file.rs
              done
              translator=${./crates/communication-translator/logos}
              logos-zero "Generate.{ [ $translator/mcp.logos ] $PWD/generated }"
              diff -u ${./crates/communication-translator/src/generated}/mcp.rs generated/mcp.rs
              logos-zero "Generate.{ [ $translator/render.logos ] $PWD/generated }"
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
