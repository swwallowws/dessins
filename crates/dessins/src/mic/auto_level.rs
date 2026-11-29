//! Scales the sound values to the sound actually heard, so quiet speech into a laptop and loud
//! music both move a slider across its whole range. The raw values (illude's scale) only get
//! near 1 for loud input: ordinary speech reads 0.0 to 0.2.

use super::analysis::Features;

/// Below this level (about -50 dBFS) the room counts as silent and every value reads 0, so a
/// quiet room's hum doesn't get scaled up into movement.
const GATE: f32 = 0.01;
/// A value never counts as louder than its recent peak with this as the smallest peak, so a
/// faint sound that just passed the gate isn't blown up to full.
const PEAK_FLOOR: f32 = 0.05;
/// How fast a peak forgets, per frame: at 60 frames a second it halves in about 11 seconds.
const PEAK_DECAY: f32 = 0.999;

#[derive(Default)]
pub struct AutoLevel {
    peaks: Features,
}

impl AutoLevel {
    /// The values divided by their own recent peak, each 0 to 1. Brightness is already a
    /// position between 100 Hz and 5 kHz, not an amount, so it is only gated.
    pub fn apply(&mut self, raw: Features) -> Features {
        if raw.level < GATE {
            self.peaks = self.peaks.map(self.peaks, |peak, _| peak * PEAK_DECAY);
            return Features::default();
        }

        self.peaks = self
            .peaks
            .map(raw, |peak, value| (peak * PEAK_DECAY).max(value));
        let scaled = raw.map(self.peaks, |value, peak| {
            (value / peak.max(PEAK_FLOOR)).min(1.0)
        });
        Features {
            brightness: raw.brightness,
            ..scaled
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speech(loudness: f32) -> Features {
        Features {
            level: loudness,
            bass: loudness * 1.5,
            mid: loudness,
            high: loudness * 0.2,
            brightness: 0.3,
            onset: loudness * 0.5,
        }
    }

    #[test]
    fn quiet_speech_reaches_the_top_of_the_range() {
        let mut auto = AutoLevel::default();
        // speech into a laptop microphone: raw values around 0.06 to 0.12
        let mut loudest = Features::default();
        for frame in 0..600 {
            let loudness = 0.06 + 0.06 * ((frame as f32 * 0.2).sin() * 0.5 + 0.5);
            loudest = loudest.map(auto.apply(speech(loudness)), f32::max);
        }
        assert!(loudest.level > 0.9, "{loudest:?}");
        assert!(loudest.bass > 0.9, "{loudest:?}");
        assert!(loudest.mid > 0.9, "{loudest:?}");
    }

    #[test]
    fn it_still_moves_with_the_sound() {
        let mut auto = AutoLevel::default();
        for _ in 0..100 {
            auto.apply(speech(0.12));
        }
        let soft = auto.apply(speech(0.06)).level;
        assert!((0.4..0.6).contains(&soft), "half as loud reads {soft}");
    }

    #[test]
    fn a_silent_room_reads_nothing() {
        let mut auto = AutoLevel::default();
        let hum = Features {
            level: 0.005,
            bass: 0.05,
            mid: 0.01,
            high: 0.0,
            brightness: 0.4,
            onset: 0.01,
        };
        for _ in 0..600 {
            assert_eq!(auto.apply(hum), Features::default());
        }
    }

    #[test]
    fn a_faint_sound_is_not_blown_up_to_full() {
        let mut auto = AutoLevel::default();
        let faint = auto.apply(speech(0.012));
        assert!(faint.level < 0.3, "{faint:?}");
    }
}
