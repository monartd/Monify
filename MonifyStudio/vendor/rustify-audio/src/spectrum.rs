//! Short-lived tap after equalizer and effect, before the volume. No FFT, locks or allocation in the callback.
use crate::eq::EqShared;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use symphonia::core::dsp::{complex::Complex, fft::Fft};

const N: usize = 4096;
const CAP: usize = N * 2;
#[derive(Debug)]
pub(crate) struct Tap {
    ring: Box<[AtomicU64]>,
    head: AtomicUsize,
    until: AtomicUsize,
}
impl Default for Tap {
    fn default() -> Self {
        Self {
            ring: (0..CAP).map(|_| AtomicU64::new(0)).collect(),
            head: AtomicUsize::new(0),
            until: AtomicUsize::new(0),
        }
    }
}
impl Tap {
    pub fn requested(&self) -> bool {
        // Count frames rather than buffers. A short device buffer must not
        // exhaust the tap before the UI reads again (8 Hz in reduced motion).
        let end = self.until.load(Ordering::Relaxed);
        end.wrapping_sub(self.head.load(Ordering::Relaxed)) as isize > 0
    }
    pub fn push(&self, frame: &[f32]) {
        let l = frame[0].to_bits() as u64;
        let r = frame.get(1).copied().unwrap_or(frame[0]).to_bits() as u64;
        let h = self.head.load(Ordering::Relaxed);
        self.ring[h % CAP].store(l | (r << 32), Ordering::Relaxed);
        self.head.store(h.wrapping_add(1), Ordering::Release);
    }
}
pub struct Spectrum {
    fft: Fft,
    bins: Vec<Complex>,
    window: Vec<f32>,
    source: usize,
    last: usize,
    last_input: Instant,
    last_update: Instant,
}
impl Default for Spectrum {
    fn default() -> Self {
        Self {
            fft: Fft::new(N),
            bins: vec![Complex::new(0., 0.); N],
            window: (0..N)
                .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())
                .collect(),
            source: 0,
            last: 0,
            last_input: Instant::now(),
            last_update: Instant::now(),
        }
    }
}
impl Spectrum {
    /// Hann window. Pack L and R into a single complex transform and sum
    /// power in conjugate bins, so out-of-phase stereo stays visible.
    pub fn read(&mut self, eq: &EqShared, edges: &[f32], levels: &mut [f32]) {
        self.read_at(eq, edges, levels, Instant::now());
    }

    fn read_at(&mut self, eq: &EqShared, edges: &[f32], levels: &mut [f32], now: Instant) {
        assert_eq!(edges.len(), levels.len() + 1);
        let tap = &eq.tap;
        let h = tap.head.load(Ordering::Acquire);
        let rate = eq.sample_rate();
        tap.until
            .store(h.wrapping_add(rate as usize / 4), Ordering::Relaxed);
        let source = tap.ring.as_ptr() as usize;
        let elapsed = now.saturating_duration_since(self.last_update);
        if source != self.source || elapsed >= Duration::from_millis(500) {
            self.source = source;
            self.last = h;
            self.last_input = now;
            self.last_update = now;
            levels.fill(0.);
            return;
        }
        if h == self.last {
            // A device can stop supplying buffers rather than deliver silence.
            // Never present its final block as a permanently active signal.
            if now.saturating_duration_since(self.last_input) >= Duration::from_millis(80) {
                let release = (-elapsed.as_secs_f32() / 0.11).exp();
                for v in levels {
                    *v *= release;
                    if *v < 0.002 {
                        *v = 0.;
                    }
                }
                self.last_update = now;
            }
            return;
        }
        let frames = h.wrapping_sub(self.last);
        let seconds = frames as f32 / rate.max(1) as f32;
        // Keep the same envelope timing at different refresh rates.
        let attack = 1. - (-seconds / 0.025).exp();
        let release = 1. - (-seconds / 0.135).exp();
        self.last = h;
        self.last_update = now;
        self.last_input = now;
        for i in 0..N {
            let bits = tap.ring[h.wrapping_sub(N).wrapping_add(i) % CAP].load(Ordering::Relaxed);
            self.bins[i] = Complex::new(
                f32::from_bits(bits as u32),
                f32::from_bits((bits >> 32) as u32),
            )
            .scale(self.window[i]);
        }
        self.fft.fft_inplace(&mut self.bins);
        let per = rate as f32 / N as f32;
        let power = |k: usize| {
            let a = self.bins[k];
            a.re * a.re + a.im * a.im
        };
        for (pair, v) in edges.windows(2).zip(levels) {
            let start = ((pair[0] / per).round() as usize).max(1);
            let end = ((pair[1] / per).round() as usize).max(start + 1).min(N / 2);
            let p = (start..end)
                .map(|k| power(k) + power(N - k))
                .fold(0., f32::max);
            let db = 10. * (p * 4. / (N * N) as f32).max(1e-10).log10();
            let t = ((db + 78.) / 78.).clamp(0., 1.);
            *v += (t - *v) * if t > *v { attack } else { release };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locates_antiphase_tone_and_sleeps_when_hidden() {
        let eq = EqShared::new();
        let mut fft = Spectrum::default();
        let mut levels = [0.; 3];
        let edges = [20., 800., 1200., 20000.];
        assert!(!eq.tap.requested());
        fft.read(&eq, &edges, &mut levels);
        assert!(eq.tap.requested());
        for i in 0..N {
            let x = (i as f32 * std::f32::consts::TAU * 1000. / 48000.).sin() * 0.5;
            eq.tap.push(&[x, -x]);
        }
        fft.read(&eq, &edges, &mut levels);
        assert!(
            levels[1] > 0.6 && levels[0] < 0.15 && levels[2] < 0.15,
            "{levels:?}"
        );
        // 64-frame buffers at 48 kHz. Stay live through a 125 ms
        // repaint interval and stop tapping after about 250 ms hidden.
        for _ in 0..188 {
            assert!(eq.tap.requested());
            for _ in 0..64 {
                eq.tap.push(&[0.]);
            }
        }
        assert!(!eq.tap.requested());
    }
    #[test]
    fn follows_frequency_changes_and_releases_a_stalled_device() {
        let eq = EqShared::new();
        let mut fft = Spectrum::default();
        let mut levels = [0.; 2];
        let edges = [50., 800., 10000.];
        let t = Instant::now();
        fft.read_at(&eq, &edges, &mut levels, t);
        let tone = |freq: f32| {
            for i in 0..N {
                let x = (i as f32 * std::f32::consts::TAU * freq / 48000.).sin() * 0.5;
                eq.tap.push(&[x, x]);
            }
        };
        tone(250.);
        fft.read_at(&eq, &edges, &mut levels, t + Duration::from_millis(85));
        assert!(levels[0] > 0.8 && levels[1] < 0.05, "{levels:?}");
        tone(4000.);
        fft.read_at(&eq, &edges, &mut levels, t + Duration::from_millis(170));
        assert!(levels[0] < 0.6 && levels[1] > 0.8, "{levels:?}");
        fft.read_at(&eq, &edges, &mut levels, t + Duration::from_millis(370));
        assert!(levels[1] < 0.2 && levels[1] > 0., "{levels:?}");
        let new_device = EqShared::new();
        fft.read_at(
            &new_device,
            &edges,
            &mut levels,
            t + Duration::from_millis(380),
        );
        assert_eq!(levels, [0.; 2]);
    }

    #[test]
    fn level_does_not_depend_on_the_volume() {
        let level = |volume| {
            let eq = std::sync::Arc::new(EqShared::new());
            let (mut fft, mut levels) = (Spectrum::default(), [0.]);
            fft.read(&eq, &[800., 1200.], &mut levels);
            let mut fx = crate::eq::EqRuntime::new(eq.clone(), 48000., 2);
            fx.begin_buffer();
            for i in 0..N {
                let x = (i as f32 * std::f32::consts::TAU * 1000. / 48000.).sin() * 0.5;
                fx.frame(&mut [x, x], volume);
            }
            fft.read(&eq, &[800., 1200.], &mut levels);
            levels[0]
        };
        assert!(level(1.) > 0.6);
        assert_eq!(level(1.), level(0.));
    }
}
