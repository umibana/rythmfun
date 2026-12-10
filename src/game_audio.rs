//! Persisted game amplitude, independent of Windows' nonlinear volume percentage.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    pub base_percent: u8,
}
impl Default for AudioSettings {
    fn default() -> Self { Self { base_percent: 100 } }
}

pub fn effective_audio(audio: Option<AudioSettings>, name: &str, path: &str) -> AudioSettings {
    let mut audio = audio.unwrap_or_else(|| {
        let identity = format!("{name} {path}").to_ascii_lowercase();
        AudioSettings { base_percent: if identity.contains("chunithm") || identity.contains("chusanapp") { 50 } else { 100 } }
    });
    audio.base_percent = audio.base_percent.min(100);
    audio
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_chunithm_keeps_its_existing_reduction() {
        assert_eq!(effective_audio(None, "CHUNITHM Mate", "launch.bat").base_percent, 50);
        assert_eq!(effective_audio(None, "Arcade", r"C:\CHUNITHM Mate\bin\launch.bat").base_percent, 50);
    }
    #[test]
    fn other_games_and_explicit_settings_keep_their_base() {
        assert_eq!(effective_audio(None, "maimai", "Sinmai.exe").base_percent, 100);
        assert_eq!(effective_audio(None, "SDVX", "Jugar-NABLA.cmd").base_percent, 100);
        for value in [0, 25, 50, 100] {
            assert_eq!(effective_audio(Some(AudioSettings { base_percent: value }), "Chunithm", "launch.bat").base_percent, value);
        }
    }
    #[test]
    fn corrupt_settings_never_amplify() {
        assert_eq!(effective_audio(Some(AudioSettings { base_percent: 255 }), "maimai", "Sinmai.exe").base_percent, 100);
    }
    #[test]
    fn settings_round_trip() {
        let audio = AudioSettings { base_percent: 35 };
        assert_eq!(serde_json::from_str::<AudioSettings>(&serde_json::to_string(&audio).unwrap()).unwrap(), audio);
        assert_eq!(serde_json::from_str::<AudioSettings>("{}").unwrap(), AudioSettings::default());
    }
}
