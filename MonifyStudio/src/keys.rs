use super::*;
use rust_glass::input::Key;
pub const LABELS: [&str; 14] = [
    "Çal veya duraklat",
    "Önceki parça",
    "Sonraki parça",
    "5 saniye geri",
    "5 saniye ileri",
    "Sesi artır",
    "Sesi azalt",
    "Şarkı sözleri",
    "Çalma sırası",
    "Ara",
    "Geri",
    "İleri",
    "Tam ekran",
    "Mini oynatıcı",
];
pub fn defaults() -> Vec<String> {
    [
        "Space", "⌘←", "⌘→", "⇧←", "⇧→", "⌘↑", "⌘↓", "L", "Q", "⌘K", "⌥←", "⌥→", "F11", "⌘⇧M",
    ]
    .iter()
    .map(|s| display_chord(s))
    .collect()
}
fn display_chord(s: &str) -> String {
    if cfg!(windows) {
        s.replace('⌘', "Ctrl+")
            .replace('⌥', "Alt+")
            .replace('⇧', "Shift+")
    } else {
        s.into()
    }
}
impl Studio {
    pub fn shortcuts(&mut self, c: &mut Context) {
        if !self.cinema
            && (self.editing_query || self.list_filter.is_some() || c.ime_area.is_some())
        {
            return;
        }
        let Some((k, m)) = c.input.keys.first().copied() else {
            return;
        };
        let name = match k {
            Key::Char(v) => v.to_uppercase().to_string(),
            Key::F(v) => format!("F{v}"),
            Key::Left => "←".into(),
            Key::Right => "→".into(),
            Key::Up => "↑".into(),
            Key::Down => "↓".into(),
            _ => format!("{k:?}"),
        };
        let chord = format!(
            "{}{}{}{}{}",
            if m.command { "⌘" } else { "" },
            if !cfg!(windows) && m.ctrl { "⌃" } else { "" },
            if m.alt { "⌥" } else { "" },
            if m.shift { "⇧" } else { "" },
            name
        );
        let chord = display_chord(&chord);
        if let Some(i) = self.capture.take() {
            c.input.take_key(k);
            if k != Key::Escape {
                for a in &mut self.prefs.keys {
                    if *a == chord {
                        a.clear()
                    }
                }
                self.prefs.keys[i] = if k == Key::Backspace {
                    String::new()
                } else {
                    chord
                };
                self.modified()
            }
            return;
        }
        let Some(i) = self.prefs.keys.iter().position(|a| *a == chord) else {
            return;
        };
        c.input.take_key(k);
        match i {
            0 => self.toggle(),
            1 | 2 => self.skip(i == 2),
            3 | 4 => {
                let ms = self
                    .deck
                    .position()
                    .saturating_add_signed(if i == 3 { -5000 } else { 5000 })
                    .min(self.deck.current.as_ref().map_or(0, |t| t.duration));
                if self.deck.online() {
                    self.action(Action::Seek(ms))
                } else if let Some(p) = &self.deck.player {
                    let _ = p.seek_ms(ms);
                    self.deck.apply(&self.prefs)
                }
            }
            5 | 6 => {
                self.prefs.level =
                    (self.prefs.level + if i == 5 { 0.05 } else { -0.05 }).clamp(0., 1.);
                self.deck.apply(&self.prefs);
                if self.deck.online() {
                    self.action(Action::Volume((self.prefs.level * 100.) as u8))
                }
                self.modified()
            }
            7 => self.go(Page::Lyrics),
            8 => self.go(Page::Queue),
            9 => self.focus_search = true,
            10 | 11 => self.back(i == 10),
            12 => mac::window(2),
            13 => mac::window(3),
            _ => (),
        }
    }
}
