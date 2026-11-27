mod errors;
mod raw;
mod validate;

use std::{fs, path::PathBuf, time::Duration};

use regex::Regex;

use crate::config::{errors::LoadError, raw::RawConfig};

#[derive(Debug)]
pub(crate) struct ServerConfig {
    pub(crate) name: String,
    pub(crate) working_dir: PathBuf,
    pub(crate) command: Vec<String>,
    pub(crate) stop_command: String,
    pub(crate) stop_timeout: Duration,
    pub(crate) ready_pattern: Regex,
    pub(crate) restart: RestartPolicy,
}

#[derive(Debug)]
pub(crate) enum RestartPolicy {
    Never,
    OnCrash(Backoff),
    Always(Backoff),
}

#[derive(Debug)]
pub(crate) struct Backoff {
    pub(crate) initial: Duration,
    pub(crate) max: Duration,
    pub(crate) max_crashes: u32,
    pub(crate) window: Duration,
}

pub(crate) fn read_config(path: PathBuf) -> Result<ServerConfig, LoadError> {
    let content = fs::read_to_string(&path).map_err(|source| LoadError::Io { path, source })?;
    parse_config(&content)
}

fn parse_config(content: &str) -> Result<ServerConfig, LoadError> {
    let raw_cfg: RawConfig = toml::from_str(content)?;
    let config = ServerConfig::try_from(raw_cfg)?;

    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ingle_test_{name}.toml"))
    }

    #[test]
    fn read_config_returns_io_error_with_path_when_missing() {
        let path = PathBuf::from("/unknown/file.toml");
        let err = read_config(path).unwrap_err();

        assert!(matches!(err, LoadError::Io { .. }))
    }

    #[test]
    fn read_config_returns_parse_error_on_invalid_toml() {
        let path = temp_config_path("invalid_syntax");
        fs::write(&path, "[server\nname = \"broken\"").unwrap();

        let res = read_config(path.clone());
        let _ = fs::remove_file(&path);

        let err = res.unwrap_err();
        assert!(matches!(err, LoadError::Parse(_)));
    }

    #[test]
    fn read_config_returns_validate_error_on_invalid_config() {
        let path = temp_config_path("invalid_values");
        let invalid_toml = r#"
            [server]
            name = "INVALID_NAME"
            dir = "/tmp"
            command = ["server"]
            stop_command = "stop"
            stop_timeout_secs = 0
            ready_pattern = "READY"
        "#;
        fs::write(&path, invalid_toml).unwrap();

        let res = read_config(path.clone());
        let _ = fs::remove_file(&path);

        let err = res.unwrap_err();
        assert!(matches!(err, LoadError::Validate(_)));
    }
}
