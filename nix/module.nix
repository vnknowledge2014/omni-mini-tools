{ self }:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.omni-utility;

  generatedConfig = pkgs.runCommand "omni-utility-gap.toml" { } ''
    substitute ${cfg.package}/share/omni-utility/configs/gap.toml $out \
      --replace-fail 'policy_dir = "policies"' 'policy_dir = "${cfg.package}/share/omni-utility/configs/policies"' \
      --replace-fail 'sqlite_path = ".gap/state.db"' 'sqlite_path = "/var/lib/omni-utility/state.db"' \
      --replace-fail 'blob_dir = ".gap/blobs"' 'blob_dir = "/var/lib/omni-utility/blobs"'
  '';

  effectiveConfig = if cfg.configFile != null then cfg.configFile else generatedConfig;

  serverArgs =
    [
      "--config"
      (toString effectiveConfig)
      "--topology"
      cfg.topology
    ]
    ++ lib.optionals (cfg.shards != null) [
      "--shards"
      (toString cfg.shards)
    ]
    ++ (
      if cfg.noHttp then
        [ "--no-http" ]
      else
        [
          "--http"
          cfg.listenAddress
        ]
    )
    ++ lib.optionals cfg.localIpc [
      "--local-ipc"
      cfg.localIpcSocket
    ]
    ++ cfg.extraArgs;

  listenPort =
    let
      parts = lib.splitString ":" cfg.listenAddress;
      rawPort = lib.last parts;
    in
    if lib.length parts >= 2 && builtins.match "[0-9]+" rawPort != null then
      lib.toInt rawPort
    else
      null;
in
{
  options.services.omni-utility = {
    enable = lib.mkEnableOption "Omni Utility GAP v2.2.0 gateway service";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      defaultText = lib.literalExpression "inputs.omni-utility.packages.\${pkgs.stdenv.hostPlatform.system}.default";
      description = "The omni-utility package providing omni-utility and omni-utility-server.";
    };

    listenAddress = lib.mkOption {
      type = lib.types.str;
      default = "127.0.0.1:37712";
      description = "HTTP listen address passed via --http when noHttp is false.";
    };

    topology = lib.mkOption {
      type = lib.types.enum [
        "work_stealing"
        "thread_per_core"
      ];
      default = "work_stealing";
      description = "GAP server runtime topology (work_stealing or thread_per_core).";
    };

    shards = lib.mkOption {
      type = lib.types.nullOr lib.types.ints.positive;
      default = null;
      description = "Optional SO_REUSEPORT shard count passed via --shards.";
    };

    localIpc = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Enable local Unix Domain Socket IPC listener (--local-ipc).";
    };

    localIpcSocket = lib.mkOption {
      type = lib.types.str;
      default = "/run/omni-utility/hub.sock";
      description = "Path to the local IPC Unix socket when localIpc is enabled.";
    };

    noHttp = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Disable the HTTP server listener (--no-http).";
    };

    configFile = lib.mkOption {
      type = lib.types.nullOr lib.types.path;
      default = null;
      description = ''
        Optional custom gap.toml configuration file. When null, a config derived
        from the package's gap.toml is generated with store Cedar policies and
        state stored under /var/lib/omni-utility.
      '';
    };

    environmentFile = lib.mkOption {
      type = lib.types.nullOr lib.types.path;
      default = null;
      description = "Optional EnvironmentFile containing AI provider API keys (e.g. GEMINI_API_KEY, OPENAI_API_KEY, OLLAMA_API_KEY).";
    };

    extraArgs = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      description = "Additional command-line arguments passed to omni-utility-server.";
    };

    openFirewall = lib.mkOption {
      type = lib.types.bool;
      default = false;
      description = "Open the TCP port parsed from listenAddress in the NixOS firewall when HTTP is enabled.";
    };
  };

  config = lib.mkIf cfg.enable {
    assertions = [
      {
        assertion = !cfg.openFirewall || cfg.noHttp || listenPort != null;
        message = "services.omni-utility.openFirewall requires listenAddress to end with a numeric :<port>.";
      }
    ];

    environment.systemPackages = [ cfg.package ];

    networking.firewall.allowedTCPPorts = lib.mkIf (
      cfg.openFirewall && !cfg.noHttp && listenPort != null
    ) [ listenPort ];

    systemd.services.omni-utility = {
      description = "Omni Utility GAP v2.2.0 Gateway";
      after = [ "network-online.target" ];
      wants = [ "network-online.target" ];
      wantedBy = [ "multi-user.target" ];

      serviceConfig = {
        ExecStart = "${cfg.package}/bin/omni-utility-server ${lib.escapeShellArgs serverArgs}";
        DynamicUser = true;
        StateDirectory = "omni-utility";
        RuntimeDirectory = "omni-utility";
        WorkingDirectory = "/var/lib/omni-utility";
        EnvironmentFile = lib.mkIf (cfg.environmentFile != null) cfg.environmentFile;
        Restart = "on-failure";
        RestartSec = "5s";
        NoNewPrivileges = true;
        ProtectSystem = "strict";
        ProtectHome = true;
        PrivateTmp = true;
        PrivateDevices = true;
        LockPersonality = true;
        RestrictRealtime = true;
      };
    };
  };
}
