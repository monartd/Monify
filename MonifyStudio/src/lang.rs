use super::*;
pub const NAMES: [&str; 11] = [
    "Türkçe",
    "English",
    "Deutsch",
    "Français",
    "Español",
    "Português",
    "Italiano",
    "Русский",
    "日本語",
    "简体中文",
    "한국어",
];
thread_local! {static LANG:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}
pub fn set(i: usize) {
    LANG.set(i)
}
pub fn tr(t: &str) -> &str {
    let i = LANG.get();
    if i == 0 {
        return t;
    }
    static MAP: std::sync::LazyLock<HashMap<&str, Vec<&str>>> = std::sync::LazyLock::new(|| {
        include_str!("labels.tsv")
            .lines()
            .map(|l| {
                let v: Vec<_> = l.split('|').collect();
                assert_eq!(v.len(), NAMES.len());
                (v[0], v)
            })
            .collect()
    });
    MAP.get(t).map_or(t, |v| v[i])
}
impl Studio {
    pub fn languages(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let mut y = b.top();
        u.text(
            rect(b.left(), y, b.width(), 42.),
            "Dil / Language",
            26.,
            Weight::Bold,
            u.skin.text,
        );
        y += 58.;
        for (i, name) in NAMES.iter().enumerate() {
            if u.button(
                rect(b.left(), y, b.width(), 39.),
                name,
                self.prefs.lang == i,
            ) {
                self.prefs.lang = i;
                self.modified();
                self.back(true);
                u.c.request_repaint()
            }
            y += 48.;
        }
        y
    }
}
