#[cfg(feature = "local_fs")]
mod link_session_location {
    use warp_core::HostId;

    use super::super::LinkSessionLocation;

    #[test]
    fn connected_remote_server_session_is_remote() {
        let host_id = HostId::new("host".to_string());
        assert_eq!(
            LinkSessionLocation::new(Some(false), Some(host_id.clone()), true),
            LinkSessionLocation::Remote(host_id)
        );
    }

    #[test]
    fn remote_session_without_daemon_is_unavailable() {
        assert_eq!(
            LinkSessionLocation::new(Some(false), None, false),
            LinkSessionLocation::RemoteUnavailable
        );
    }

    #[test]
    fn remote_session_with_ssh_host_is_reached_over_scp() {
        assert_eq!(
            LinkSessionLocation::new(Some(false), None, true),
            LinkSessionLocation::RemoteOverScp
        );
    }

    #[test]
    fn local_session_ignores_an_ssh_host() {
        assert_eq!(
            LinkSessionLocation::new(Some(true), None, true),
            LinkSessionLocation::Local
        );
    }

    #[test]
    fn running_plain_ssh_with_a_host_is_reached_over_scp_without_a_cwd() {
        assert_eq!(
            LinkSessionLocation::for_plain_ssh(true, true),
            LinkSessionLocation::RemoteOverScpNoCwd
        );
    }

    #[test]
    fn plain_ssh_output_is_never_local() {
        assert_eq!(
            LinkSessionLocation::for_plain_ssh(true, false),
            LinkSessionLocation::RemoteUnavailable
        );
        assert_eq!(
            LinkSessionLocation::for_plain_ssh(false, true),
            LinkSessionLocation::RemoteUnavailable
        );
    }

    #[test]
    fn local_or_unknown_session_is_local() {
        assert_eq!(
            LinkSessionLocation::new(Some(true), None, false),
            LinkSessionLocation::Local
        );
        assert_eq!(
            LinkSessionLocation::new(None, None, false),
            LinkSessionLocation::Local
        );
    }
}

#[cfg(all(
    feature = "local_tty",
    feature = "local_fs",
    not(target_family = "wasm")
))]
mod file_url_path {
    use std::path::PathBuf;

    use super::super::file_url_path;

    #[test]
    fn hostname_is_dropped_and_escapes_are_decoded() {
        assert_eq!(
            file_url_path("file://devbox/home/me/my%20repo/src/main.rs"),
            Some(PathBuf::from("/home/me/my repo/src/main.rs"))
        );
        assert_eq!(
            file_url_path("file:///home/me/src/main.rs"),
            Some(PathBuf::from("/home/me/src/main.rs"))
        );
    }

    #[test]
    fn other_uris_name_no_file() {
        assert_eq!(file_url_path("https://example.com/main.rs"), None);
        assert_eq!(file_url_path("/home/me/src/main.rs"), None);
    }
}
