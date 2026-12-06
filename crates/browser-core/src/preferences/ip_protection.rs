use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum IpProtectionMode {
    #[default]
    Off,
    Trackers,
    All,
}

impl IpProtectionMode {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "trackers" => Some(Self::Trackers),
            "all" => Some(Self::All),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Trackers => "trackers",
            Self::All => "all",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct IpProtection {
    pub mode: IpProtectionMode,
    /// An empty address takes the build's default, if it has one.
    pub relay: String,
    pub direct_on_failure: bool,
}

impl Default for IpProtection {
    fn default() -> Self {
        Self {
            mode: IpProtectionMode::Off,
            relay: String::new(),
            direct_on_failure: true,
        }
    }
}
