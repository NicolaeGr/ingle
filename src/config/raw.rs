use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawConfig {
    pub(super) server: RawServerSection,
    #[serde(default)]
    pub(super) restart: RawRestartSection,
    #[serde(default)]
    pub(super) ipc: RawIpcSection,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawServerSection {
    pub(super) name: String,
    pub(super) dir: String,
    pub(super) command: Vec<String>,
    pub(super) stop_command: String,
    pub(super) stop_timeout_secs: u64,
    pub(super) ready_pattern: String,
}

#[derive(Default, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(default)]
pub(super) struct RawRestartSection {
    pub(super) policy: RawPolicy,
    pub(super) backoff_initial_secs: Option<u64>,
    pub(super) backoff_max_secs: Option<u64>,
    pub(super) max_crashes_in_window: Option<u32>,
    pub(super) window_secs: Option<u64>,
}

#[derive(Default, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum RawPolicy {
    #[default]
    Never,
    OnCrash,
    Always,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawIpcSection {
    #[serde(default = "ipc_socket_default")]
    socket: String,
}

impl Default for RawIpcSection {
    fn default() -> Self {
        Self {
            socket: ipc_socket_default(),
        }
    }
}

fn ipc_socket_default() -> String {
    "auto".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_toml() -> &'static str {
        r#"
            [server]
            name = "test"
            dir = "/tmp"
            command = ["server"]
            stop_command = "stop"
            stop_timeout_secs = 10
            ready_pattern = "READY"
        "#
    }

    #[test]
    fn restart_policy_default_to_never() {
        let cfg: RawConfig = toml::from_str(base_toml()).unwrap();

        assert_eq!(cfg.restart.policy, RawPolicy::Never);
    }

    #[test]
    fn restart_policy_accepts_valid_kebab_case_values() {
        let cases = vec![
            ("never", RawPolicy::Never),
            ("on-crash", RawPolicy::OnCrash),
            ("always", RawPolicy::Always),
        ];

        for (input, expected) in cases {
            let cfg: RawConfig = toml::from_str(&format!(
                r#"{}
                    [restart]
                    policy = "{}"
                "#,
                base_toml(),
                input
            ))
            .unwrap();

            assert_eq!(cfg.restart.policy, expected);
        }
    }

    #[test]
    fn ipc_socket_defaults_to_auto() {
        let cfg: RawConfig = toml::from_str(base_toml()).unwrap();

        assert_eq!(cfg.ipc.socket, "auto");
    }

    #[test]
    fn ipc_defaults_to_socket_auto() {
        let cfg: RawConfig = toml::from_str(&format!("{}\n[ipc]", base_toml())).unwrap();

        assert_eq!(cfg.ipc.socket, "auto");
    }

    #[test]
    fn rejects_unknown_fields() {
        let cases = [
            // Unknown top-level field
            r#"
                unknown = "value"

                [server]
                name = "test"
                dir = "/tmp"
                command = ["server"]
                stop_command = "stop"
                stop_timeout_secs = 10
                ready_pattern = "READY"
            "#,
            // Unknown server field
            r#"
                [server]
                name = "test"
                dir = "/tmp"
                command = ["server"]
                stop_command = "stop"
                stop_timeout_secs = 10
                ready_pattern = "READY"
                unknown = "value"
            "#,
            // Unknown restart field
            r#"
                [server]
                name = "test"
                dir = "/tmp"
                command = ["server"]
                stop_command = "stop"
                stop_timeout_secs = 10
                ready_pattern = "READY"

                [restart]
                unknown = "value"
            "#,
            // Unknown IPC field
            r#"
                [server]
                name = "test"
                dir = "/tmp"
                command = ["server"]
                stop_command = "stop"
                stop_timeout_secs = 10
                ready_pattern = "READY"

                [ipc]
                unknown = "value"
            "#,
        ];

        for input in cases {
            assert!(
                toml::from_str::<RawConfig>(input).is_err(),
                "expected rejection for:\n{input}"
            );
        }
    }
}
