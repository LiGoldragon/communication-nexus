{
  description = "The Communication Nexus: the channel between the living and the flows, over Matrix, one thread per thing communicated.";
  inputs.base.url = "github:LiGoldragon/build-base";
  inputs.ethos.url = "git+https://github.com/LiGoldragon/ethos-zero?ref=refs/heads/main&rev=ba3825763f6987f414cc17f6550d506f095aaa63";
  outputs =
    { self, base, ethos }:
    let
      lib = base.inputs.nixpkgs.lib;
      cargoNix = ./Cargo.nix;
      # What the pair launcher starts both processes with: the admission
      # every frame between them is read and written within, and the text
      # budget the translator starts with, its own setting on the meta socket
      # thereafter.
      pairing = {
        frameDeadlineMilliseconds = 70000;
        frameCapacityBytes = 8388608;
        retryDelayMilliseconds = 25;
        textNodeLimit = 1048576;
        textDepthLimit = 64;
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
          cli = pkgs.runCommand "communication-nexus-cli" { } ''
            mkdir -p "$out/bin" "$out/libexec"
            for executable in communication communication-mcp communication-meta; do
              cp ${built}/bin/$executable "$out/bin/$executable"
            done
            cp ${built}/bin/communication-pair "$out/libexec/communication-pair-launcher"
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
          default = pkgs.symlinkJoin {
            name = "communication-nexus";
            paths = [ daemon translator cli pair ];
          };
        in
        {
          inherit daemon translator cli pair default;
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
          };
        extraChecks =
          { pkgs, toolchain, ... }:
          {
            fmt = pkgs.runCommand "communication-nexus-fmt" { nativeBuildInputs = [ toolchain ]; } ''
              cd ${./crates}
              rustfmt --edition 2024 --check \
                communication-nexus/src/{lib,carrying,configuring,diagnosing,failing,hearing,naming,nexus,store}.rs \
                communication-nexus/tests/{carrying,hearing}.rs \
                communication-nexus/tests/fake/mod.rs \
                communication-translator/src/{lib,emitting,matrix,mcp,running,texting,translating}.rs \
                communication-translator/src/bin/{communication,communication-mcp,communication-meta,communication-translator,communication-pair}.rs \
                communication-translator/tests/{matrix,mcp,texting}.rs \
                communication-nexus-daemon/src/{lib,bootstrap,emitting,main,serving}.rs
              touch "$out"
            '';
            generated = pkgs.runCommand "communication-nexus-generated" {
              nativeBuildInputs = [ ethos.packages.${pkgs.stdenv.hostPlatform.system}.ethos-zero ];
            } ''
              core=${./crates/communication-nexus/ethos}
              ethos-zero "Generate.{ [ $core/emission.ethos $core/matrix.ethos $core/library.ethos ] $PWD/generated }"
              for file in emission matrix library; do
                diff -u ${./crates/communication-nexus/src/generated}/$file.rs generated/$file.rs
              done
              translator=${./crates/communication-translator/ethos}
              ethos-zero "Generate.{ [ $translator/flow.ethos ] $PWD/generated }"
              diff -u ${./crates/communication-translator/src/generated}/flow.rs generated/flow.rs
              ethos-zero "Generate.{ [ $translator/mcp.ethos ] $PWD/generated }"
              diff -u ${./crates/communication-translator/src/generated}/mcp.rs generated/mcp.rs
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
