//! Sound features from the microphone, the same ones illude uses: level, three bands,
//! brightness and onsets, each 0 to 1. The web build hands over the browser analyser's spectrum;
//! the desktop works the spectrum out the way that analyser does, so both read alike.

use std::f32::consts::PI;

/// Samples per analysis frame, as the browser analyser's fftSize.
pub const FFT_SIZE: usize = 2048;
/// The browser analyser's smoothingTimeConstant, as illude sets it.
const SPECTRUM_SMOOTHING: f32 = 0.3;
/// Envelope follower: fast attack when a feature rises, slow release when it falls.
const ATTACK: f32 = 0.8;
const RELEASE: f32 = 0.95;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Features {
    pub level: f32,
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    pub brightness: f32,
    pub onset: f32,
}

impl Features {
    pub fn map(self, other: Features, f: impl Fn(f32, f32) -> f32) -> Features {
        Features {
            level: f(self.level, other.level),
            bass: f(self.bass, other.bass),
            mid: f(self.mid, other.mid),
            high: f(self.high, other.high),
            brightness: f(self.brightness, other.brightness),
            onset: f(self.onset, other.onset),
        }
    }
}

/// Turns spectra into smoothed features, frame after frame.
#[derive(Default)]
pub struct Analyzer {
    features: Features,
    previous_db: Vec<f32>,
}

impl Analyzer {
    /// `spectrum_db`: one value per frequency bin from 0 Hz up to half the sample rate, in dB
    /// (as the browser analyser's getFloatFrequencyData). `samples`: the frame itself, -1 to 1.
    pub fn analyze(&mut self, spectrum_db: &[f32], samples: &[f32], sample_rate: f32) -> Features {
        let target = Features {
            level: level(samples),
            brightness: brightness(spectrum_db, sample_rate),
            onset: self.onset(spectrum_db),
            ..bands(spectrum_db, sample_rate)
        };

        self.features = self.features.map(target, |current, target| {
            let smoothing = if target > current { ATTACK } else { RELEASE };
            current + (1.0 - smoothing) * (target - current)
        });
        self.features
    }

    fn onset(&mut self, spectrum_db: &[f32]) -> f32 {
        // as illude: a bin rising from digital silence (-inf dB) is an infinite rise, so an
        // onset of 1; silence staying silence is NaN, which `> 0` leaves out
        let onset = if self.previous_db.len() == spectrum_db.len() {
            let rise: f32 = spectrum_db
                .iter()
                .zip(&self.previous_db)
                .map(|(now, before)| now - before)
                .filter(|diff| *diff > 0.0)
                .sum();
            (rise / 500.0).min(1.0)
        } else {
            0.0
        };
        self.previous_db.clear();
        self.previous_db.extend_from_slice(spectrum_db);
        onset
    }
}

fn level(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mean_square = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
    // typical speech and music sit around 0.1 to 0.3
    (mean_square.sqrt() * 3.0).min(1.0)
}

fn amplitude(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn bands(spectrum_db: &[f32], sample_rate: f32) -> Features {
    let bin_width = sample_rate / 2.0 / spectrum_db.len().max(1) as f32;
    let mean = |low: f32, high: f32| {
        let (sum, count) = spectrum_db
            .iter()
            .enumerate()
            .filter(|(i, _)| (low..high).contains(&(*i as f32 * bin_width)))
            .fold((0.0, 0), |(sum, count), (_, db)| (sum + amplitude(*db), count + 1));
        if count == 0 {
            0.0
        } else {
            sum / count as f32
        }
    };

    Features {
        // square root lifts the quieter low end
        bass: (mean(20.0, 250.0) * 10.0).min(1.0).sqrt(),
        mid: (mean(250.0, 2000.0) * 15.0).min(1.0).sqrt(),
        high: (mean(2000.0, 20000.0) * 20.0).min(1.0),
        ..Features::default()
    }
}

fn brightness(spectrum_db: &[f32], sample_rate: f32) -> f32 {
    let nyquist = sample_rate / 2.0;
    let bins = spectrum_db.len().max(1) as f32;
    let (weighted, total) = spectrum_db.iter().enumerate().fold(
        (0.0, 0.0),
        |(weighted, total), (i, db)| {
            let a = amplitude(*db);
            (weighted + i as f32 / bins * nyquist * a, total + a)
        },
    );
    if total == 0.0 {
        return 0.0;
    }
    // the spectral centroid, with 100 Hz to 5 kHz spread over 0 to 1
    ((weighted / total - 100.0) / 4900.0).clamp(0.0, 1.0)
}

/// Works out the spectrum of the last FFT_SIZE samples the way the browser analyser does:
/// Blackman window, magnitudes divided by the frame size, smoothed with the previous frame.
#[derive(Default)]
pub struct Spectrum {
    smoothed: Vec<f32>,
}

impl Spectrum {
    pub fn db(&mut self, samples: &[f32]) -> Vec<f32> {
        let n = samples.len();
        let mut re: Vec<f32> = samples
            .iter()
            .enumerate()
            .map(|(i, s)| s * blackman(i, n))
            .collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im);

        let bins = n / 2;
        if self.smoothed.len() != bins {
            self.smoothed = vec![0.0; bins];
        }
        (0..bins)
            .map(|k| {
                let magnitude = (re[k] * re[k] + im[k] * im[k]).sqrt() / n as f32;
                let smoothed =
                    SPECTRUM_SMOOTHING * self.smoothed[k] + (1.0 - SPECTRUM_SMOOTHING) * magnitude;
                self.smoothed[k] = smoothed;
                20.0 * smoothed.log10()
            })
            .collect()
    }
}

fn blackman(i: usize, n: usize) -> f32 {
    let x = 2.0 * PI * i as f32 / n as f32;
    0.42 - 0.5 * x.cos() + 0.08 * (2.0 * x).cos()
}

/// In-place radix-2 FFT. The length must be a power of two.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);

    // bit-reversal permutation
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2;
    while len <= n {
        let angle = -2.0 * PI / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (sin, cos) = (angle * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cos - im[b] * sin;
                let ti = re[b] * sin + im[b] * cos;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn tone(frequency: f32, amplitude: f32) -> Vec<f32> {
        (0..FFT_SIZE)
            .map(|i| amplitude * (2.0 * PI * frequency * i as f32 / RATE).sin())
            .collect()
    }

    // the features after the sound has gone on long enough for the smoothing to settle
    fn settled(samples: &[f32]) -> Features {
        let mut spectrum = Spectrum::default();
        let mut analyzer = Analyzer::default();
        let mut features = Features::default();
        for _ in 0..200 {
            let db = spectrum.db(samples);
            features = analyzer.analyze(&db, samples, RATE);
        }
        features
    }

    #[test]
    fn the_fft_finds_a_tone_in_its_bin() {
        let bin = 37;
        let mut re: Vec<f32> = (0..FFT_SIZE)
            .map(|i| (2.0 * PI * bin as f32 * i as f32 / FFT_SIZE as f32).cos())
            .collect();
        let mut im = vec![0.0; FFT_SIZE];
        fft(&mut re, &mut im);
        let magnitudes: Vec<f32> = (0..FFT_SIZE / 2)
            .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt())
            .collect();
        let loudest = (0..magnitudes.len())
            .max_by(|a, b| magnitudes[*a].total_cmp(&magnitudes[*b]))
            .unwrap();
        assert_eq!(loudest, bin);
        assert!((magnitudes[bin] - FFT_SIZE as f32 / 2.0).abs() < 1.0);
    }

    #[test]
    fn the_spectrum_reads_in_decibels_as_the_browser_analyser_does() {
        // a sine centred on a bin: Blackman's coherent gain is 0.42 and the analyser divides
        // by the frame size, so amplitude A reads 20·log10(A · 0.42 / 2) dB in that bin
        let bin = 100;
        let frequency = bin as f32 * RATE / FFT_SIZE as f32;
        for (amplitude, expected) in [(1.0, -13.556), (0.5, -19.576)] {
            let samples = tone(frequency, amplitude);
            let mut spectrum = Spectrum::default();
            let mut db = vec![];
            for _ in 0..50 {
                db = spectrum.db(&samples);
            }
            assert!(
                (db[bin] - expected).abs() < 0.05,
                "amplitude {amplitude} reads {} dB, not {expected}",
                db[bin]
            );
        }
    }

    #[test]
    fn silence_reads_as_nothing() {
        let features = settled(&vec![0.0; FFT_SIZE]);
        assert_eq!(features, Features::default());
    }

    #[test]
    fn a_low_tone_is_bass_and_a_high_tone_is_high_and_bright() {
        let low = settled(&tone(100.0, 0.3));
        let high = settled(&tone(6000.0, 0.3));

        assert!(low.bass > 0.3, "{low:?}");
        assert!(low.bass > low.high, "{low:?}");
        assert!(high.high > high.bass, "{high:?}");
        assert!(high.brightness > low.brightness + 0.5, "{low:?} {high:?}");
    }

    #[test]
    fn louder_reads_higher_and_every_feature_stays_within_0_to_1() {
        let quiet = settled(&tone(440.0, 0.05));
        let loud = settled(&tone(440.0, 0.9));
        assert!(loud.level > quiet.level, "{quiet:?} {loud:?}");
        for f in [quiet, loud] {
            for value in [f.level, f.bass, f.mid, f.high, f.brightness, f.onset] {
                assert!((0.0..=1.0).contains(&value), "{f:?}");
            }
        }
    }

    #[test]
    fn a_sound_starting_is_an_onset_that_fades() {
        let mut spectrum = Spectrum::default();
        let mut analyzer = Analyzer::default();
        let silence = vec![0.0; FFT_SIZE];
        let sound = tone(440.0, 0.5);

        for _ in 0..10 {
            let db = spectrum.db(&silence);
            analyzer.analyze(&db, &silence, RATE);
        }
        let db = spectrum.db(&sound);
        let hit = analyzer.analyze(&db, &sound, RATE).onset;
        let mut later = hit;
        for _ in 0..100 {
            let db = spectrum.db(&sound);
            later = analyzer.analyze(&db, &sound, RATE).onset;
        }
        assert!(hit > 0.1, "onset when the sound starts: {hit}");
        assert!(later < hit / 4.0, "onset while it holds: {later}");
    }
}
