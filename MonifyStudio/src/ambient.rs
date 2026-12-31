//! The album image is sampled once. During playback only the texture coordinates
//! move, so the renderer still draws the same single background quad.
use super::*;

const N: usize = 6;
#[derive(Clone)]
pub(super) struct Patches([[Color; N]; N], Vec<u8>);

impl Patches {
    const SIDE: u32 = 48;
    pub const BYTES: usize = (Self::SIDE * Self::SIDE * 4) as usize + std::mem::size_of::<Self>();
    pub fn wallpaper(&self, ctx: &mut Context, tint: Color) -> ImageId {
        let mut pixels = self.1.clone();
        for p in pixels.as_chunks_mut::<4>().0 {
            let alpha = p[3] as f32 / 255.;
            for (v, t) in p[..3].iter_mut().zip([tint.r, tint.g, tint.b]) {
                *v = (*v as f32 * alpha * 0.27 + t * 92.) as u8;
            }
            p[3] = 255;
        }
        ctx.add_image(Self::SIDE, Self::SIDE, pixels)
    }
    pub fn sample(image: &image::RgbaImage) -> Self {
        if image.is_empty() {
            return Self(
                [[Color::BLACK; N]; N],
                vec![0; (Self::SIDE * Self::SIDE * 4) as usize],
            );
        }
        // Prepared by the cover worker, never blurred in the frame loop.
        let side = image.width().min(image.height());
        let crop = image::imageops::crop_imm(
            image,
            (image.width() - side) / 2,
            (image.height() - side) / 2,
            side,
            side,
        );
        let small = image::imageops::thumbnail(&*crop, Self::SIDE, Self::SIDE);
        let blurred = image::imageops::blur(&small, 1.5).into_raw();
        // Nine stratified samples per tile, independent of the cover resolution.
        let at = |i: usize, n: u32| ((2 * i + 1) as u32 * n / (6 * N) as u32).min(n - 1);
        Self(
            std::array::from_fn(|y| {
                std::array::from_fn(|x| {
                    let mut rgb = [0.; 3];
                    for j in 0..3 {
                        for i in 0..3 {
                            let p = image.get_pixel(
                                at(x * 3 + i, image.width()),
                                at(y * 3 + j, image.height()),
                            );
                            for c in 0..3 {
                                rgb[c] += p[c] as f32 * p[3] as f32 / (9. * 255. * 255.);
                            }
                        }
                    }
                    let [r, g, b] = rgb;
                    let gain = 0.43 / r.max(g).max(b).max(0.55);
                    Color::rgb(r * gain, g * gain, b * gain)
                })
            }),
            blurred,
        )
    }

    // Smoothly blend adjacent tiles so no sharp artwork competes with labels.
    pub fn tint(&self, x: f32, y: f32) -> Color {
        let axis = |v: f32| {
            let n = v * (N - 1) as f32;
            let i = (n as usize).min(N - 2);
            let f = n - i as f32;
            (i, f * f * (3. - 2. * f))
        };
        let (i, u) = axis(x);
        let (j, v) = axis(y);
        let row = |k: usize| self.0[k][i].lerp(self.0[k][i + 1], u);
        row(j).lerp(row(j + 1), v)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum MotionHint {
    #[default]
    Unknown,
    Calm,
    Brisk,
    Tempo(u16),
}

impl MotionHint {
    pub fn from_tags(genre: &str, bpm: Option<u16>) -> Self {
        bpm.map(Self::Tempo)
            .or_else(|| Self::genre(genre))
            .unwrap_or_default()
    }

    pub fn genre(text: &str) -> Option<Self> {
        text.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .find_map(|word| match word {
                "ambient" | "acoustic" | "akustik" | "piano" | "lofi" | "chill" | "classical"
                | "sleep" | "jazz" | "slow" | "klasik" | "ballad" | "chillout" => Some(Self::Calm),
                "rock" | "metal" | "techno" | "house" | "edm" | "remix" | "dance" | "trap"
                | "drill" | "rap" | "phonk" | "trance" | "punk" | "disco" => Some(Self::Brisk),
                _ => None,
            })
    }
}

fn pace(item: &Item, color: Color) -> f32 {
    if matches!(item.source, Source::Chapter(_) | Source::Episode(_)) {
        return 0.12;
    }
    let hint = match item.motion_hint {
        MotionHint::Unknown => MotionHint::genre(&item.title)
            .or_else(|| MotionHint::genre(&item.album))
            .unwrap_or_default(),
        hint => hint,
    };
    match hint {
        MotionHint::Calm => 0.15,
        MotionHint::Brisk => 0.45,
        MotionHint::Tempo(bpm) => (f32::from(bpm) / 360.).clamp(0.12, 0.52),
        MotionHint::Unknown => 0.20 + 0.11 * color.to_hsv().1,
    }
}

#[derive(Default)]
pub(super) struct Motion {
    song: Option<Source>,
    speed: f32,
    phase: f64,
    last_read: f64,
    spectrum: Option<Box<rustify_audio::Spectrum>>,
    levels: [f32; 3],
    energy: f32,
    last_uv: Option<Rect>,
}

impl Motion {
    pub fn last(&self) -> Rect {
        self.last_uv.unwrap_or(rect(0., 0., 1., 1.))
    }

    pub fn frame(
        &mut self,
        ctx: &mut Context,
        item: Option<&Item>,
        color: Color,
        playing: bool,
        eq: Option<&rustify_audio::EqShared>,
    ) -> Rect {
        let Some(item) = item.filter(|_| !ctx.theme.reduce_motion) else {
            self.last_uv = None;
            return self.last();
        };
        if self.song.as_ref() != Some(&item.source) {
            self.song = Some(item.source.clone());
            self.speed = pace(item, color);
            self.levels.fill(0.);
            self.energy = 0.;
        }
        if playing {
            // A sparse three-region reading adds gentle bass/treble movement
            // when the audio engine is already processing this output.
            if let Some(eq) = eq {
                if ctx.time - self.last_read >= 0.09 {
                    self.last_read = ctx.time;
                    self.spectrum.get_or_insert_with(Default::default).read(
                        eq,
                        &[30., 170., 2400., 14000.],
                        &mut self.levels,
                    );
                }
            } else {
                self.levels.fill(0.);
            }
            let [bass, mid, treble] = self.levels;
            let target = 0.55 * bass + 0.15 * mid + 0.30 * treble;
            self.energy += (target - self.energy) * (ctx.dt * 4.).min(1.);
            self.phase += f64::from(ctx.dt * self.speed * (1. + self.energy));
            // Idle animation needs no more than 30 Hz. User interactions can
            // still redraw at the configured frame limit.
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        let t = self.phase;
        let inset = 0.14 + 0.025 * (t * 0.72).sin() as f32 + 0.045 * self.energy;
        let uv = rect(
            inset * (1. + 0.87 * t.sin() as f32),
            inset * (1. + 0.8 * (t * 1.32).cos() as f32),
            1. - inset * 2.,
            1. - inset * 2.,
        );
        self.last_uv = Some(uv);
        uv
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cover_positions_survive_blending_and_stay_dark() {
        let image = image::RgbaImage::from_fn(6, 6, |x, _| {
            image::Rgba(if x < 3 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            })
        });
        let palette = Patches::sample(&image);
        assert!(palette.tint(0., 0.).r > palette.tint(1., 1.).r);
        assert!(palette.tint(1., 1.).b > palette.tint(0., 0.).b);
        assert!(palette.tint(0.5, 0.5).luma() < 0.25);
    }

    #[test]
    fn motion_follows_style_freezes_on_pause_and_obeys_reduce_motion() {
        let mut ctx = Context::new();
        ctx.dt = 1. / 30.;
        let mut song = Item {
            source: Source::Track("1".into()),
            title: "Acoustic".into(),
            detail: String::new(),
            duration: 60000,
            art: String::new(),
            album: String::new(),
            motion_hint: Default::default(),
            explicit: false,
            available: true,
        };
        let mut m = Motion::default();
        let neutral = Color::WHITE;
        let slow = pace(&song, neutral);
        song.title = "Remix".into();
        assert!(pace(&song, neutral) > slow);
        song.motion_hint = MotionHint::from_tags("ambient", None);
        assert_eq!(pace(&song, neutral), slow);
        song.motion_hint = MotionHint::from_tags("ambient", Some(160));
        assert!(pace(&song, neutral) > 2. * slow);
        let start = m.frame(&mut ctx, Some(&song), neutral, true, None);
        let next = m.frame(&mut ctx, Some(&song), neutral, true, None);
        assert_ne!(start, next);
        assert_eq!(m.frame(&mut ctx, Some(&song), neutral, false, None), next);
        ctx.theme.reduce_motion = true;
        assert_eq!(
            m.frame(&mut ctx, Some(&song), neutral, true, None),
            rect(0., 0., 1., 1.)
        );
    }
}
