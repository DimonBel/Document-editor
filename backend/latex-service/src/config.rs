use std::num::NonZeroUsize;

#[derive(Clone)]
pub struct Config {
    /// Verifies the tokens the gateway signs for this service.
    pub token_secret: String,
    /// Compilations that may run at once.
    pub max_concurrency: usize,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            token_secret: ed_auth::secret_from_env("SERVICE_TOKEN_SECRET")?,
            max_concurrency: workers(
                std::env::var("LATEX_MAX_CONCURRENCY").ok().as_deref(),
                std::thread::available_parallelism().map_or(1, NonZeroUsize::get),
            ),
        })
    }
}

/// Each person holds one worker at most, so with two or more, nobody's runaway
/// document makes everyone else wait.
fn workers(setting: Option<&str>, cpus: usize) -> usize {
    setting
        .and_then(|value| value.parse().ok())
        .filter(|workers| *workers > 0)
        .unwrap_or_else(|| cpus.clamp(2, 4))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workers_defaults_to_one_per_cpu_between_two_and_four() {
        assert_eq!(workers(None, 1), 2);
        assert_eq!(workers(None, 3), 3);
        assert_eq!(workers(None, 64), 4);
    }

    #[test]
    fn workers_takes_a_positive_setting_and_ignores_others() {
        assert_eq!(workers(Some("1"), 8), 1);
        assert_eq!(workers(Some("0"), 8), 4);
        assert_eq!(workers(Some("many"), 8), 4);
    }
}
