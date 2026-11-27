use std::time::Duration;

use regex::Regex;

use crate::config::{
    Backoff, RestartPolicy, ServerConfig,
    errors::{ConfigValidationError, ValidationIssue},
    raw::{RawConfig, RawPolicy, RawRestartSection},
};

impl TryFrom<RawConfig> for ServerConfig {
    type Error = ConfigValidationError;

    fn try_from(value: RawConfig) -> Result<Self, Self::Error> {
        let mut issues = Vec::new();

        let mut name_chars = value.server.name.chars();
        let is_name_valid = matches!(name_chars.next(), Some('a'..='z'))
            && name_chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-'));
        if !is_name_valid {
            issues.push(ValidationIssue::InvalidName);
        }

        let dir = value.server.dir;
        if dir.trim().is_empty() {
            issues.push(ValidationIssue::EmptyDir);
        }

        let command = value.server.command;
        if command.is_empty() || command.first().is_some_and(|cmd| cmd.trim().is_empty()) {
            issues.push(ValidationIssue::EmptyExecCommand);
        }

        if value.server.stop_command.trim().is_empty() {
            issues.push(ValidationIssue::EmptyStopCommand);
        }

        let stop_timeout = Duration::from_secs(value.server.stop_timeout_secs);
        if stop_timeout.is_zero() {
            issues.push(ValidationIssue::ZeroStopTimeout);
        }

        let ready_pattern = match Regex::new(&value.server.ready_pattern) {
            Ok(pattern) => {
                if pattern.is_match("") {
                    issues.push(ValidationIssue::ReadyPatternMatchesEmpty);
                    None
                } else {
                    Some(pattern)
                }
            }
            Err(err) => {
                issues.push(ValidationIssue::InvalidReadyPattern(err));
                None
            }
        };
        let restart = match RestartPolicy::try_from(value.restart) {
            Ok(val) => Some(val),
            Err(mut err) => {
                issues.append(&mut err.issues);
                None
            }
        };

        if !issues.is_empty() {
            return Err(ConfigValidationError { issues });
        }

        let (Some(ready_pattern), Some(restart)) = (ready_pattern, restart) else {
            unreachable!("missing values should have produced validation issues");
        };

        Ok(ServerConfig {
            name: value.server.name,
            working_dir: dir.into(),
            command,
            stop_command: value.server.stop_command,
            stop_timeout,
            ready_pattern,
            restart,
        })
    }
}

impl TryFrom<RawRestartSection> for RestartPolicy {
    type Error = ConfigValidationError;

    fn try_from(value: RawRestartSection) -> Result<Self, Self::Error> {
        match value.policy {
            RawPolicy::Never => Ok(Self::Never),
            RawPolicy::OnCrash => Ok(Self::OnCrash(Backoff::try_from(value)?)),
            RawPolicy::Always => Ok(Self::Always(Backoff::try_from(value)?)),
        }
    }
}

impl TryFrom<RawRestartSection> for Backoff {
    type Error = ConfigValidationError;

    fn try_from(value: RawRestartSection) -> Result<Self, Self::Error> {
        let mut issues = Vec::new();

        let initial = value.backoff_initial_secs.map(Duration::from_secs);
        let max = value.backoff_max_secs.map(Duration::from_secs);
        let window = value.window_secs.map(Duration::from_secs);
        let max_crashes = value.max_crashes_in_window;

        if initial.is_none() {
            issues.push(ValidationIssue::MissingBackoffField("backoff_initial_secs"));
        } else if initial.is_some_and(|v| v.is_zero()) {
            issues.push(ValidationIssue::ZeroInitialBackoff);
        }

        if max.is_none() {
            issues.push(ValidationIssue::MissingBackoffField("backoff_max_secs"));
        } else if max.is_some_and(|v| v.is_zero()) {
            issues.push(ValidationIssue::ZeroMaxBackoff);
        }

        if let (Some(initial), Some(max)) = (initial, max)
            && initial > max
        {
            issues.push(ValidationIssue::InitialExceedsMaxBackoff { initial, max });
        }

        if window.is_none() {
            issues.push(ValidationIssue::MissingBackoffField("window_secs"));
        } else if window.is_some_and(|v| v.is_zero()) {
            issues.push(ValidationIssue::ZeroBackoffWindow);
        }

        if max_crashes.is_none() {
            issues.push(ValidationIssue::MissingBackoffField(
                "max_crashes_in_window",
            ));
        } else if max_crashes.is_some_and(|v| v == 0) {
            issues.push(ValidationIssue::ZeroMaxCrashes);
        }

        if !issues.is_empty() {
            return Err(ConfigValidationError { issues });
        }

        Ok(Backoff {
            initial: initial.unwrap(),
            max: max.unwrap(),
            max_crashes: max_crashes.unwrap(),
            window: window.unwrap(),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::config::raw::{RawIpcSection, RawServerSection};

    use super::*;

    fn base_raw_config() -> RawConfig {
        RawConfig {
            server: RawServerSection {
                name: "survival-main".to_string(),
                dir: "/srv/mc/survival".to_string(),
                command: vec![
                    "java".to_string(),
                    "-jar".to_string(),
                    "paper.jar".to_string(),
                ],
                stop_command: "stop".to_string(),
                stop_timeout_secs: 15,
                ready_pattern: r"Done \([0-9.]+s\)!".to_string(),
            },
            restart: RawRestartSection::default(),
            ipc: RawIpcSection::default(),
        }
    }

    #[test]
    fn rejects_zero_durations_and_zero_max_crashes() {
        let mut raw = base_raw_config();
        raw.server.stop_timeout_secs = 0;
        raw.restart.policy = RawPolicy::Always;
        raw.restart.backoff_initial_secs = Some(0);
        raw.restart.backoff_max_secs = Some(0);
        raw.restart.max_crashes_in_window = Some(0);
        raw.restart.window_secs = Some(0);

        let cfg = ServerConfig::try_from(raw).unwrap_err();

        for issue in [
            ValidationIssue::ZeroStopTimeout,
            ValidationIssue::ZeroInitialBackoff,
            ValidationIssue::ZeroMaxBackoff,
            ValidationIssue::ZeroMaxCrashes,
            ValidationIssue::ZeroBackoffWindow,
        ] {
            assert!(cfg.issues.contains(&issue), "missing issue: {issue:?}");
        }
    }

    #[test]
    fn rejects_initial_backoff_greater_than_max_backoff() {
        let mut raw = base_raw_config();
        raw.restart.policy = RawPolicy::Always;
        raw.restart.backoff_initial_secs = Some(30);
        raw.restart.backoff_max_secs = Some(30);
        raw.restart.max_crashes_in_window = Some(5);
        raw.restart.window_secs = Some(60);

        let ok_cfg = ServerConfig::try_from(raw).expect("equal initial and max should be valid");
        assert!(matches!(
            ok_cfg.restart,
            RestartPolicy::Always(Backoff { initial, max, .. }) if initial == max
        ));

        let mut raw = base_raw_config();
        raw.restart.policy = RawPolicy::Always;
        raw.restart.backoff_initial_secs = Some(31);
        raw.restart.backoff_max_secs = Some(30);
        raw.restart.max_crashes_in_window = Some(5);
        raw.restart.window_secs = Some(60);

        let bad_cfg = ServerConfig::try_from(raw).unwrap_err();
        let mut issues = bad_cfg.issues.iter();
        assert!(issues.any(|i| matches!(i, ValidationIssue::InitialExceedsMaxBackoff { .. })))
    }

    #[test]
    fn rejects_empty_or_whitespace_only_strings_and_command() {
        let good_cases = [
            vec!["java".to_string()],
            vec!["java".to_string(), "  ".to_string()],
        ];

        let bad_cases = [
            vec![],
            vec!["".into()],
            vec!["  ".into()],
            vec!["  ".into(), "  ".into()],
        ];

        for command in good_cases {
            let mut raw = base_raw_config();
            raw.server.command = command;

            ServerConfig::try_from(raw).expect("anything after the 1st param can be empty");
        }

        for command in bad_cases {
            let mut raw = base_raw_config();
            raw.server.command = command;

            let cfg = ServerConfig::try_from(raw).unwrap_err();

            assert!(cfg.issues.contains(&ValidationIssue::EmptyExecCommand));
        }
    }

    #[test]
    fn rejects_invalid_and_empty_matching_ready_patterns() {
        let mut bad_syntax = base_raw_config();
        bad_syntax.server.ready_pattern = "[unclosed".to_string();

        let err = ServerConfig::try_from(bad_syntax).unwrap_err();

        assert!(
            err.issues
                .iter()
                .any(|i| matches!(i, ValidationIssue::InvalidReadyPattern(_)))
        );

        for empty_matching in ["", ".*"] {
            let mut matches_empty = base_raw_config();
            matches_empty.server.ready_pattern = empty_matching.to_string();

            let err = ServerConfig::try_from(matches_empty).unwrap_err();

            assert!(
                err.issues
                    .contains(&ValidationIssue::ReadyPatternMatchesEmpty),
                "expected ReadyPatternMatchesEmpty for pattern {:?}",
                empty_matching
            );
        }
    }

    #[test]
    fn collects_multiple_validation_issues_in_single_error() {
        let mut raw = base_raw_config();
        raw.server.name = "INVALID_NAME".to_string();
        raw.server.stop_timeout_secs = 0;
        raw.server.ready_pattern = "[unclosed".to_string();
        raw.restart.policy = RawPolicy::OnCrash;

        let err = ServerConfig::try_from(raw).unwrap_err();

        assert!(err.issues.contains(&ValidationIssue::InvalidName));
        assert!(err.issues.contains(&ValidationIssue::ZeroStopTimeout));
        assert!(
            err.issues
                .iter()
                .any(|i| matches!(i, ValidationIssue::InvalidReadyPattern(_)))
        );
        assert!(
            err.issues
                .iter()
                .filter(|i| matches!(i, ValidationIssue::MissingBackoffField(_)))
                .count()
                == 4
        );
    }

    #[test]
    fn server_name_first_char_and_allowed_charset() {
        let good_names = [
            "survival",
            "survival2",
            "surv1val",
            "survival_remastered",
            "survival-3",
        ];
        let bad_names = [
            "survival++",
            "2survive",
            "survive&furious6",
            "S9",
            "survivalServer",
        ];

        for name in good_names {
            let mut raw = base_raw_config();
            raw.server.name = name.to_string();

            ServerConfig::try_from(raw).expect("name follows specified pattern");
        }

        for name in bad_names {
            let mut raw = base_raw_config();
            raw.server.name = name.to_string();
            let cfg = ServerConfig::try_from(raw).unwrap_err();

            assert!(cfg.issues.contains(&ValidationIssue::InvalidName));
        }
    }
}
