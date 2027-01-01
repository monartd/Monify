use super::*;
#[derive(Default)]
pub struct Lyrics {
    path: Option<PathBuf>,
    rows: Vec<Row>,
    timed: bool,
    readings: HashMap<(usize, bool), String>,
    japanese: bool,
}
struct Row {
    time: u64,
    text: String,
    east: bool,
    // Height from the first line through this one, in em, with readings enabled.
    kana_bottom: f32,
}

impl Lyrics {
    fn load(path: PathBuf, rows: Vec<(u64, String)>, timed: bool) -> Self {
        let mut japanese = false;
        let mut extra = 0;
        let rows = rows
            .into_iter()
            .enumerate()
            .map(|(i, (time, text))| {
                let mut east = false;
                for c in text.chars() {
                    japanese |= matches!(c, 'ぁ'..='ヿ');
                    east |= matches!(c, 'ぁ'..='ヿ' | '一'..='鿿' | '가'..='힣');
                    if east && japanese {
                        break;
                    }
                }
                extra += usize::from(east);
                Row {
                    time,
                    text,
                    east,
                    kana_bottom: (i + 1) as f32 * 1.65 + extra as f32 * 0.65,
                }
            })
            .collect();
        Self {
            path: Some(path),
            rows,
            timed,
            japanese,
            readings: Default::default(),
        }
    }

    fn first_visible(&self, offset: f32, size: f32, kana: bool) -> usize {
        if kana {
            self.rows
                .partition_point(|r| r.kana_bottom * size <= offset)
        } else {
            ((offset / (size * 1.65)) as usize).min(self.rows.len())
        }
    }
}

fn parse(text: &str) -> Vec<(u64, String)> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim_start_matches('\u{feff}');
        let mut times = vec![];
        while let Some((stamp, tail)) = rest.strip_prefix('[').and_then(|v| v.split_once(']')) {
            if let Some((m, s)) = stamp.split_once(':')
                && let (Ok(m), Ok(s)) = (m.parse::<u32>(), s.parse::<f32>())
                && (0.0..60.).contains(&s)
            {
                times.push(m as u64 * 60000 + (s * 1000.).round() as u64)
            }
            rest = tail;
        }
        for ms in times {
            rows.push((ms, rest.trim().to_owned()))
        }
    }
    rows.sort_by_key(|v| v.0);
    rows
}
impl Studio {
    pub fn lyric_view(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let mut y = b.top();
        let Some(Item {
            source: Source::File(path),
            title,
            ..
        }) = &self.deck.current
        else {
            u.text(
                rect(b.left(), y, b.width(), 44.),
                "Şarkı sözleri için eşleşen .lrc veya .txt dosyası olan bir yerel parça aç.",
                15.,
                Weight::Regular,
                u.skin.muted,
            );
            return y + 52.;
        };
        if self.lyrics.path.as_ref() != Some(path) {
            let mut timed = false;
            let rows = rustify_audio::local::read_lyric_sidecar(path, |sync, bytes| {
                let text = String::from_utf8(bytes).ok()?;
                if text.trim_start().starts_with('<') {
                    return None;
                }
                if sync {
                    let v = parse(&text);
                    if v.is_empty() {
                        return None;
                    }
                    timed = true;
                    Some(v)
                } else {
                    Some(text.lines().map(|s| (0, s.to_owned())).collect())
                }
            })
            .unwrap_or_default();
            self.lyrics = Lyrics::load(path.clone(), rows, timed);
        }
        u.text(
            rect(b.left(), y, b.width(), 39.),
            title,
            26.,
            Weight::Bold,
            u.skin.text,
        );
        y += 57.;
        if self.lyrics.rows.is_empty() {
            u.text(
                rect(b.left(), y, b.width(), 36.),
                "Ses dosyasının yanına aynı adlı .lrc veya .txt dosyasını koy.",
                15.,
                Weight::Regular,
                u.skin.muted,
            );
            return y + 44.;
        }
        let ms = self.deck.position();
        let active = self
            .lyrics
            .rows
            .partition_point(|r| r.time <= ms)
            .checked_sub(1);
        let size = [17., 23., 30.][self.prefs.lyric_size];
        let kana_enabled = cfg!(target_os = "macos")
            && self.prefs.kana
            && self.lyrics.japanese
            && !self.prefs.latin;
        let height = size * 1.65;
        let bottom = |i: usize, row: &Row| {
            y + if kana_enabled {
                row.kana_bottom * size
            } else {
                (i + 1) as f32 * height
            }
        };
        let start = self
            .lyrics
            .first_visible(u.clip.top() - y, size, kana_enabled);
        for (i, row) in self.lyrics.rows.iter().enumerate().skip(start) {
            let top = bottom(i, row) - height;
            if top >= u.clip.bottom() {
                break;
            }
            let a = rect(b.left(), top, b.width(), height);
            if !a.intersects(&u.clip) {
                continue;
            }
            let kana = row.east && kana_enabled;
            let time = row.time;
            let mut text = row.text.as_str();
            if cfg!(target_os = "macos") && row.east && (kana || self.prefs.latin) {
                let reading = self.lyrics.readings.entry((i, kana)).or_insert_with(|| {
                    #[cfg(windows)]
                    {
                        text.into()
                    }
                    #[cfg(target_os = "macos")]
                    {
                        mac::reading(text, self.lyrics.japanese, kana)
                            .unwrap_or_else(|| text.into())
                    }
                });
                if kana {
                    u.text(
                        rect(a.left(), a.top() - size * 0.56, a.width(), size * 0.7),
                        reading,
                        size * 0.52,
                        Weight::Regular,
                        u.skin.muted,
                    )
                } else {
                    text = reading
                }
            }
            if self.lyrics.timed
                && u.hit(("verse", i), a, false).clicked
                && let Some(p) = &self.deck.player
            {
                let _ = p.seek_ms(time);
                self.deck.apply(&self.prefs)
            }
            let current = self.lyrics.timed && Some(i) == active;
            u.raw_text(
                a,
                text,
                size,
                Weight::Bold,
                if current && self.prefs.highlight == 1 {
                    u.skin.text
                } else {
                    u.skin
                        .muted
                        .alpha(if self.lyrics.timed { 0.58 } else { 1. })
                },
            );
            if current && self.prefs.highlight != 1 {
                let end = self.lyrics.rows.get(i + 1).map_or(time + 4000, |v| v.time);
                let fraction = (ms.saturating_sub(time) as f32
                    / end.saturating_sub(time).max(1) as f32)
                    .min(1.);
                let covered = if self.prefs.highlight == 0 {
                    let n = (text.split_whitespace().count() as f32 * fraction) as usize;
                    let len = text
                        .match_indices(char::is_whitespace)
                        .nth(n)
                        .map_or(text.len(), |t| t.0);
                    u.c.text
                        .layout(&text[..len], &TextStyle::new(size).weight(Weight::Bold))
                        .size
                        .x
                } else {
                    u.c.text
                        .layout(text, &TextStyle::new(size).weight(Weight::Bold))
                        .size
                        .x
                        * fraction
                };
                let clip = u.clip;
                u.clip = clip.intersect(rect(a.left(), a.top(), covered, a.height()));
                u.raw_text(a, text, size, Weight::Bold, u.skin.accent);
                u.clip = clip;
            }
        }
        let last = self.lyrics.rows.len() - 1;
        bottom(last, &self.lyrics.rows[last])
    }
}
#[cfg(test)]
#[test]
fn stamps() {
    assert_eq!(parse("[00:09.5][00:02.25]abc")[0], (2250, "abc".into()))
}

#[cfg(test)]
#[test]
fn clipped_rows_keep_full_height_with_and_without_kana() {
    let lyrics = Lyrics::load(
        PathBuf::new(),
        ["Hi", "夜", "Mix", "ゆめ"]
            .into_iter()
            .map(|s| (0, s.to_owned()))
            .collect(),
        false,
    );
    assert!(lyrics.japanese);
    assert_eq!(
        lyrics.rows.iter().map(|r| r.east).collect::<Vec<_>>(),
        [false, true, false, true]
    );
    for size in [17., 23., 30.] {
        assert_eq!(lyrics.first_visible(-1., size, true), 0);
        assert_eq!(lyrics.first_visible(3.7 * size, size, true), 1);
        assert_eq!(lyrics.first_visible(3.7 * size, size, false), 2);
        assert_eq!(lyrics.first_visible(7.7 * size, size, true), 3);
        assert_eq!(lyrics.first_visible(8. * size, size, true), 4);
        assert_eq!(lyrics.first_visible(7. * size, size, false), 4);
    }
}
