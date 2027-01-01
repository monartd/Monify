//! Session-only monitoring of the default Mac stereo output. No streaming
//! player integration. Only a click on the EQ power button can start a session.
use rustify_audio::eq::{EqConfig, EqShared};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::Sender,
    },
    thread::JoinHandle,
};

#[cfg(target_os = "macos")]
use {
    rustify_audio::eq::StereoProcessor,
    std::{
        ffi::c_void,
        sync::mpsc::RecvTimeoutError,
        time::{Duration, Instant},
    },
};
#[cfg(target_os = "macos")]
const RECEIVED: u32 = 1;
const SIGNAL: u32 = 2;
const CHANGED: u32 = 4;
#[cfg(target_os = "macos")]
const INVALID: u32 = 8;
#[cfg(target_os = "macos")]
const ROUTE_CHANGED: u32 = 16;
#[cfg(target_os = "macos")]
const NO_SIGNAL: &str = "Ses alınamadı. Sistem sesi iznini ve çıkışı kontrol et.";
#[cfg(target_os = "macos")]
const FORMAT: &str = "Bu çıkış desteklenmiyor. Stereo kulaklık veya hoparlör seç.";
const PERMISSION: &str = "Mac çıkışı başlatılamadı. Sistem sesi iznini kontrol et.";

#[cfg(target_os = "macos")]
type Render = unsafe extern "C" fn(*mut c_void, *mut [f32; 2], u32) -> u32;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn monify_monitor_open(handle: *mut *mut c_void, rate: *mut f64) -> i32;
    fn monify_monitor_start(handle: *mut c_void, render: Render, context: *mut c_void) -> bool;
    fn monify_monitor_poll(handle: *mut c_void) -> u32;
    fn monify_monitor_close(handle: *mut c_void);
}

#[cfg(target_os = "macos")]
unsafe extern "C" fn render(ctx: *mut c_void, data: *mut [f32; 2], count: u32) -> u32 {
    // The sole IOProc owns this processor until AudioDeviceStop returns.
    // The C adapter always supplies a private, bounded array of stereo frames.
    let processor = unsafe { &mut *ctx.cast::<StereoProcessor>() };
    let frames = unsafe { std::slice::from_raw_parts_mut(data, count as usize) };
    let (signal, changed) = processor.process(frames);
    (u32::from(signal) * SIGNAL) | (u32::from(changed) * CHANGED)
}

#[cfg(target_os = "macos")]
struct Device(*mut c_void);

#[cfg(target_os = "macos")]
impl Drop for Device {
    fn drop(&mut self) {
        unsafe { monify_monitor_close(self.0) };
    }
}

#[cfg(target_os = "macos")]
struct Watch {
    last_io: Instant,
    last_signal: Option<Instant>,
    started: Instant,
}

#[cfg(target_os = "macos")]
impl Watch {
    fn new(now: Instant) -> Self {
        Self {
            last_io: now,
            last_signal: None,
            started: now,
        }
    }

    fn check(&mut self, flags: u32, now: Instant) -> Result<(), &'static str> {
        if flags & ROUTE_CHANGED != 0 {
            return Err("Ses çıkışı değişti. Mac ekolayzırı kapandı.");
        }
        if flags & INVALID != 0 {
            return Err(FORMAT);
        }
        if flags & RECEIVED != 0 {
            self.last_io = now;
        }
        if flags & SIGNAL != 0 {
            self.last_signal = Some(now);
        }
        if now.duration_since(self.last_io) >= Duration::from_secs(2)
            || self.last_signal.is_none()
                && now.duration_since(self.started) >= Duration::from_secs(8)
        {
            return Err(NO_SIGNAL);
        }
        if self
            .last_signal
            .is_some_and(|t| now.duration_since(t) >= Duration::from_secs(60))
        {
            return Err("Bir dakika ses gelmedi. Mac ekolayzırı kapandı.");
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn run(eq: Arc<EqShared>, flags: Arc<AtomicU32>, stop: Receiver<()>) -> Result<(), &'static str> {
    // Drop the device (stop & unregister IOProc) before freeing its context.
    let mut processor;
    let mut ptr = std::ptr::null_mut();
    let mut rate = 0.;
    match unsafe { monify_monitor_open(&mut ptr, &mut rate) } {
        0 => (),
        1 => return Err("Mac çıkışı için macOS 14.2 veya üstü gerekir."),
        2 => return Err(FORMAT),
        _ => return Err(PERMISSION),
    }
    let device = Device(ptr);
    processor = StereoProcessor::new(eq, rate as u32);
    if !matches!(stop.try_recv(), Err(mpsc::TryRecvError::Empty)) {
        return Ok(());
    }
    if !unsafe { monify_monitor_start(device.0, render, (&raw mut processor).cast()) } {
        return Err(PERMISSION);
    }
    let mut watch = Watch::new(Instant::now());
    while let Err(RecvTimeoutError::Timeout) = stop.recv_timeout(Duration::from_millis(160)) {
        let status = unsafe { monify_monitor_poll(device.0) };
        watch.check(status, Instant::now())?;
        flags.store(status, Ordering::Relaxed);
    }
    Ok(())
}

pub(super) struct Monitor {
    pub eq: Arc<EqShared>,
    flags: Arc<AtomicU32>,
    stop: Sender<()>,
    worker: JoinHandle<Result<(), &'static str>>,
    stopping: bool,
}

#[cfg(any(test, target_os = "macos"))]
use std::{
    sync::mpsc::{self, Receiver},
    thread,
};
impl Monitor {
    #[cfg(target_os = "macos")]
    pub fn start(config: EqConfig) -> Self {
        Self::spawn(config, run)
    }

    #[cfg(test)]
    pub fn fixture(config: EqConfig) -> Self {
        Self::spawn(config, |_, _, stop| {
            let _ = stop.recv();
            Ok(())
        })
    }

    #[cfg(any(test, target_os = "macos"))]
    fn spawn(
        mut config: EqConfig,
        task: impl FnOnce(Arc<EqShared>, Arc<AtomicU32>, Receiver<()>) -> Result<(), &'static str>
        + Send
        + 'static,
    ) -> Self {
        config.enabled = true;
        let eq = Arc::new(EqShared::new());
        eq.configure(config);
        let flags = Arc::new(AtomicU32::new(0));
        let (stop, rx) = mpsc::channel();
        let shared = eq.clone();
        let status = flags.clone();
        let worker = thread::spawn(move || task(shared, status, rx));
        Self {
            eq,
            flags,
            stop,
            worker,
            stopping: false,
        }
    }

    pub fn stopping(&self) -> bool {
        self.stopping
    }

    pub fn apply(&self, mut config: EqConfig) {
        config.enabled = !self.stopping;
        self.eq.configure(config);
    }

    pub fn status(&self) -> &'static str {
        let bits = self.flags.load(Ordering::Relaxed);
        if self.stopping {
            "Kapatılıyor…"
        } else if bits & SIGNAL == 0 {
            "Ses bekleniyor…"
        } else if bits & CHANGED != 0 {
            "Ses işleniyor"
        } else {
            "Sinyal var · Değişiklik yok"
        }
    }

    pub fn stop(&mut self) {
        if !self.stopping {
            self.stopping = true;
            self.eq.configure(EqConfig::default());
            let _ = self.stop.send(());
        }
    }

    pub fn finished(&self) -> bool {
        self.worker.is_finished()
    }

    pub fn finish(self) -> Result<(), &'static str> {
        if self.stopping {
            return Ok(());
        }
        self.worker.join().unwrap_or(Err(PERMISSION))
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::model::Prefs;

    // Core Audio ABI. Exercise the actual native IOProc adapter and the live
    // processor with memory buffers only, without permission or output I/O.
    #[repr(C)]
    struct Buffer {
        channels: u32,
        bytes: u32,
        samples: *mut f32,
    }
    #[repr(C)]
    struct List {
        count: u32,
        buffers: [Buffer; 2],
    }
    unsafe extern "C" {
        fn monify_monitor_render(
            input: *const List,
            output: *mut List,
            render: Render,
            context: *mut c_void,
        ) -> u32;
    }

    const N: usize = 513; // three chunks, including a one-frame tail
    fn list(samples: &mut [f32; N * 2], stereo: bool) -> List {
        let buffers = std::array::from_fn(|ch| Buffer {
            channels: if stereo { 2 } else { 1 },
            bytes: (N * if stereo { 8 } else { 4 }) as u32,
            samples: samples[ch * N..].as_mut_ptr(),
        });
        List {
            count: if stereo { 1 } else { 2 },
            buffers,
        }
    }

    #[test]
    fn live_device_eq_changes_audio_without_restarting() {
        for rate in [44100, 48000] {
            let eq = Arc::new(EqShared::new());
            let mut prefs = Prefs {
                eq: false,
                auto: false,
                ..Default::default()
            };
            prefs.sync(&eq);
            let mut processor = StereoProcessor::new(eq.clone(), rate);
            let mut offset = 0;
            let mut measure = |prefs: &Prefs, expect_change| {
                prefs.sync(&eq);
                let mut in_energy = [0f64; 2];
                let mut out_energy = [0f64; 2];
                for block in 0..80 {
                    let mut src = [0f32; N * 2];
                    let mut dst = [f32::NAN; N * 2];
                    let interleaved = block % 2 == 0;
                    let output_packed = block % 4 < 2;
                    let index = |packed, i, c| if packed { 2 * i + c } else { c * N + i };
                    for i in 0..N {
                        for (c, hz) in [60., 4800.].iter().enumerate() {
                            let angle =
                                std::f64::consts::TAU * hz * (offset + i) as f64 / rate as f64;
                            src[index(interleaved, i, c)] = 0.15 * angle.sin() as f32;
                        }
                    }
                    offset += N;
                    let flags = unsafe {
                        monify_monitor_render(
                            &list(&mut src, interleaved),
                            &mut list(&mut dst, output_packed),
                            render,
                            (&raw mut processor).cast(),
                        )
                    };
                    assert!(dst.iter().all(|s| s.is_finite() && s.abs() <= 1.));
                    assert_eq!(flags & (INVALID | RECEIVED | SIGNAL), RECEIVED | SIGNAL);
                    if block < 55 {
                        continue;
                    }
                    assert_eq!(flags & CHANGED != 0, expect_change);
                    for i in 0..N {
                        for c in 0..2 {
                            in_energy[c] += f64::from(src[index(interleaved, i, c)]).powi(2);
                            out_energy[c] += f64::from(dst[index(output_packed, i, c)]).powi(2);
                        }
                    }
                }
                [0, 1].map(|i| 10. * (out_energy[i] / in_energy[i]).log10())
            };
            assert_eq!(measure(&prefs, false), [0., 0.]);
            prefs.preset(1);
            let bass = measure(&prefs, true);
            assert!(bass[0] > 4.5 && bass[0] < 6.);
            prefs.fx = 1;
            let water = measure(&prefs, true);
            assert!(water[1] < -35. && water[0] > 3.);
            prefs.eq = false;
            let bypass = measure(&prefs, false);
            assert!(bypass.iter().all(|db| db.abs() < 0.01));
            println!(
                "{rate} Hz, levels at 60/4800 Hz (dB): bass {bass:.2?}, water {water:.2?}, bypass {bypass:.2?}"
            );
        }
    }

    #[test]
    fn invalid_buffers_never_reach_dsp() {
        let mut src = [0f32; N * 2];
        let mut dst = [0f32; N * 2];
        let mut processor = StereoProcessor::new(Arc::new(EqShared::new()), 48000);
        let mut input = list(&mut src, false);
        let mut output = list(&mut dst, true);
        for bad in [0, 1, 4, (4 * N - 4) as u32] {
            input.buffers[1].bytes = bad;
            let bits = unsafe {
                monify_monitor_render(&input, &mut output, render, (&raw mut processor).cast())
            };
            assert_eq!(bits, INVALID);
        }
    }

    #[test]
    fn watchdog_closes_on_stall_silence_or_route_change() {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut w = Watch::new(start);
        assert!(w.check(0, at(2)).is_err());
        assert!(w.check(RECEIVED, at(8)).is_err());
        assert!(w.check(SIGNAL | RECEIVED, at(9)).is_ok());
        assert!(w.check(RECEIVED, at(68)).is_ok());
        assert!(w.check(RECEIVED, at(69)).is_err());
        assert!(w.check(INVALID, at(70)).is_err());
        assert!(w.check(ROUTE_CHANGED, at(70)).is_err());
    }
}
