//! Real-time 2-stem and 4-stem mixer and custom mix renderer.

use serde::{Deserialize, Serialize};

use crate::separator::{SeparatedStems, StemBuffer, STEMS};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StemMode {
    #[default]
    TwoStem,
    FourStem,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ChannelStrip {
    pub volume: f32,
    pub muted: bool,
    pub solo: bool,
}

impl Default for ChannelStrip {
    fn default() -> Self {
        Self {
            volume: 1.0,
            muted: false,
            solo: false,
        }
    }
}

/// Complete mixer state supporting both 2-stem (Vocals / Instrumental) and
/// 4-stem (Vocals / Drums / Bass / Other) modes.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StemMixerState {
    pub mode: StemMode,
    pub vocals: ChannelStrip,
    pub instrumental: ChannelStrip,
    pub drums: ChannelStrip,
    pub bass: ChannelStrip,
    pub other: ChannelStrip,
}

impl Default for StemMixerState {
    fn default() -> Self {
        Self {
            mode: StemMode::TwoStem,
            vocals: ChannelStrip::default(),
            instrumental: ChannelStrip::default(),
            drums: ChannelStrip::default(),
            bass: ChannelStrip::default(),
            other: ChannelStrip::default(),
        }
    }
}

impl StemMixerState {
    /// Computes effective linear gains in model order `[DRUMS, BASS, OTHER, VOCALS]`.
    pub fn effective_gains(&self) -> [f32; STEMS] {
        match self.mode {
            StemMode::TwoStem => {
                let any_solo = self.vocals.solo || self.instrumental.solo;
                let v = strip_gain(self.vocals, any_solo);
                let inst = strip_gain(self.instrumental, any_solo);
                [inst, inst, inst, v]
            }
            StemMode::FourStem => {
                let any_solo =
                    self.drums.solo || self.bass.solo || self.other.solo || self.vocals.solo;
                [
                    strip_gain(self.drums, any_solo),
                    strip_gain(self.bass, any_solo),
                    strip_gain(self.other, any_solo),
                    strip_gain(self.vocals, any_solo),
                ]
            }
        }
    }
}

fn strip_gain(strip: ChannelStrip, any_solo: bool) -> f32 {
    if strip.muted {
        return 0.0;
    }
    if any_solo && !strip.solo {
        return 0.0;
    }
    strip.volume.clamp(0.0, 2.0)
}

/// Renders a stereo mix from separated stems according to the mixer state.
pub fn render_mix(stems: &SeparatedStems, state: &StemMixerState) -> StemBuffer {
    let gains = state.effective_gains();
    let len = stems.drums.left.len();
    let mut left = vec![0.0f32; len];
    let mut right = vec![0.0f32; len];

    for i in 0..len {
        let l = stems.drums.left[i] * gains[0]
            + stems.bass.left[i] * gains[1]
            + stems.other.left[i] * gains[2]
            + stems.vocals.left[i] * gains[3];
        let r = stems.drums.right[i] * gains[0]
            + stems.bass.right[i] * gains[1]
            + stems.other.right[i] * gains[2]
            + stems.vocals.right[i] * gains[3];
        left[i] = l.clamp(-1.0, 1.0);
        right[i] = r.clamp(-1.0, 1.0);
    }

    StemBuffer { left, right }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_stem_mute_and_solo_gains() {
        let mut state = StemMixerState {
            mode: StemMode::TwoStem,
            ..Default::default()
        };
        assert_eq!(state.effective_gains(), [1.0, 1.0, 1.0, 1.0]);

        state.vocals.muted = true;
        assert_eq!(state.effective_gains(), [1.0, 1.0, 1.0, 0.0]);

        state.vocals.muted = false;
        state.vocals.solo = true;
        state.instrumental.volume = 0.5;
        assert_eq!(state.effective_gains(), [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn four_stem_independent_gains() {
        let state = StemMixerState {
            mode: StemMode::FourStem,
            drums: ChannelStrip {
                volume: 0.8,
                muted: false,
                solo: false,
            },
            bass: ChannelStrip {
                volume: 0.5,
                muted: true,
                solo: false,
            },
            other: ChannelStrip {
                volume: 1.0,
                muted: false,
                solo: false,
            },
            vocals: ChannelStrip {
                volume: 0.3,
                muted: false,
                solo: false,
            },
            ..Default::default()
        };
        assert_eq!(state.effective_gains(), [0.8, 0.0, 1.0, 0.3]);
    }

    #[test]
    fn render_mix_combines_and_clamps() {
        let stems = SeparatedStems {
            sample_rate: 44_100,
            drums: StemBuffer {
                left: vec![0.2, 0.5],
                right: vec![0.2, -0.5],
            },
            bass: StemBuffer {
                left: vec![0.1, 0.5],
                right: vec![0.1, -0.5],
            },
            other: StemBuffer {
                left: vec![0.1, 0.5],
                right: vec![0.1, -0.5],
            },
            vocals: StemBuffer {
                left: vec![0.3, 0.0],
                right: vec![0.3, 0.0],
            },
        };
        let state = StemMixerState::default();
        let mix = render_mix(&stems, &state);
        assert!((mix.left[0] - 0.7).abs() < 1e-6);
        assert_eq!(mix.left[1], 1.0);
        assert_eq!(mix.right[1], -1.0);
    }
}
