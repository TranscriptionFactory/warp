use settings::{macros::define_settings_group, SupportedPlatforms, SyncToCloud};

define_settings_group!(ControlSettings, settings: [
    control_socket_enabled: ControlSocketEnabled {
        type: bool,
        default: false,
        supported_platforms: SupportedPlatforms::OR(
            SupportedPlatforms::MAC.into(),
            SupportedPlatforms::LINUX.into(),
        ),
        sync_to_cloud: SyncToCloud::Never,
        private: false,
        toml_path: "system.control_socket_enabled",
        description: "Whether the app listens on a local control socket that the `control` subcommand uses to list and run actions, read window status and take screenshots.",
    },
]);
