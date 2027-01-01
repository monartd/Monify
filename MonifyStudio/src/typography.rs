use super::*;
use std::rc::Rc;

const TURKISH: &str = "çğıİöşüÇĞIıiÖŞÜ";
const WEIGHTS: [u16; 4] = [300, 400, 500, 700];

impl Prefs {
    pub(super) fn apply_typography(&self, ctx: &mut Context) {
        let font = FONTS[self.font];
        if ctx.text.sans != font {
            ctx.text.sans = font.into();
            ctx.text.title = font.into();
        }
        ctx.text.body_weight = WEIGHTS[self.font_weight];
    }
}

// Optional macOS font collections vary by machine. Keep saved IDs stable
// even when some families are absent from this installation.
fn choices(ctx: &mut Context) -> Rc<Vec<&'static str>> {
    let key = Id::new("turkish-fonts");
    if let Some(names) = ctx.get::<Option<Rc<Vec<&'static str>>>>(key) {
        return names;
    }
    let names: Rc<Vec<_>> = Rc::new(
        FONTS
            .into_iter()
            .filter(|name| ctx.text.family_supports(name, TURKISH, 400))
            .collect(),
    );
    ctx.set(key, Some(names.clone()));
    names
}

impl Studio {
    pub(super) fn font_picker(&mut self, u: &mut Canvas, b: Rect, y: f32) {
        let r = preferences::row(u, b, y, "Yazı tipi");
        if !r.intersects(&u.clip) {
            return;
        }
        let options = choices(u.c);
        let picker = rect(r.right() - 259., y + 7., 248., 32.);
        if options.is_empty() {
            u.middle(picker, "Sistem", 13., u.skin.muted);
            return;
        }
        let mut selected = options
            .iter()
            .position(|s| *s == FONTS[self.prefs.font])
            .unwrap_or_default();
        let old = (u.c.theme.control_height, u.c.theme.control_corner);
        u.c.theme.control_height = picker.height();
        u.c.theme.control_corner = u.skin.button(picker).into();
        let mut ui = Ui::new(u.c, u.layer, Id::new("font-picker"), picker);
        ui.clip = u.clip.intersect(picker.expand(2.));
        let changed = ComboBox::new(&mut selected, &options)
            .font_labels()
            .width(picker.width())
            .max_height(264.)
            .show(&mut ui);
        (u.c.theme.control_height, u.c.theme.control_corner) = old;
        if changed && let Some(i) = FONTS.iter().position(|s| *s == options[selected]) {
            self.prefs.font = i;
            self.modified();
            u.c.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typography_persists_and_reuses_only_matching_layouts() {
        let legacy: Prefs = serde_json::from_str(r#"{"font":3}"#).unwrap();
        assert_eq!(
            FONTS[legacy.font],
            if cfg!(windows) { "Consolas" } else { "Menlo" }
        );
        assert_eq!(legacy.font_weight, 1);
        let mut ctx = Context::new();
        let style = TextStyle::new(15.);
        let mut prefs = Prefs::default();
        prefs.apply_typography(&mut ctx);
        let old = ctx.text.layout(TURKISH, &style);
        prefs.font = 7;
        prefs.apply_typography(&mut ctx);
        let new = ctx.text.layout(TURKISH, &style);
        assert!(!Rc::ptr_eq(&old, &new));
        for (i, weight) in WEIGHTS.into_iter().enumerate() {
            prefs.font_weight = i;
            let saved: Prefs =
                serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
            saved.apply_typography(&mut ctx);
            assert_eq!(ctx.text.body_weight, weight);
            assert_eq!(ctx.text.title, "Palatino");
            let label = ctx.text.layout(TURKISH, &style);
            assert_eq!(Rc::ptr_eq(&new, &label), i == 1);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn font_picker_selects_and_changes_weight_in_narrow_settings() {
        use rust_glass::{headless::Headless, input::Event as Input};
        let mut h = Headless::new(890, 615, 1.).unwrap();
        h.ctx.set_accessibility(true);
        let mut app = Studio::new(Prefs {
            guest: true,
            ..Default::default()
        });
        app.enter(Page::Settings);
        h.step(&mut app, 1. / 60., &[]);
        app.scroll.jump(420.);
        h.step(&mut app, 1. / 60., &[]);
        let find = |h: &Headless, label: &str| {
            h.ctx
                .access_nodes()
                .iter()
                .find(|n| n.label == label)
                .unwrap_or_else(|| panic!("Missing {label}"))
                .rect
        };
        let click = |h: &mut Headless, app: &mut Studio, p: Vec2| {
            for event in [Input::PointerMoved(p), Input::PointerDown, Input::PointerUp] {
                h.step(app, 1. / 60., &[event]);
            }
            h.settle(app, 1.);
        };
        let combo = find(&h, "Avenir Next");
        click(&mut h, &mut app, combo.center());
        let item = find(&h, "Menlo");
        click(&mut h, &mut app, item.center());
        assert_eq!(app.prefs.font, 3);
        assert_eq!(h.ctx.text.sans, "Menlo");
        // Menlo has regular and bold faces. Confirm the two intermediate
        // choices also change the rendered text, not only the selected button.
        let mut samples = Vec::new();
        for (index, weight) in WEIGHTS.into_iter().enumerate() {
            let x = combo.left() + 31. + index as f32 * 62.;
            click(&mut h, &mut app, vec2(x, combo.center().y + 56.));
            assert_eq!(app.prefs.font_weight, index);
            assert_eq!(h.ctx.text.body_weight, weight);
            let pixels = h.pixels();
            let label = pixels
                .as_chunks::<{ 890 * 4 }>()
                .0
                .iter()
                .skip(combo.top() as usize)
                .take(combo.height() as usize)
                .flat_map(|row| &row[270 * 4..480 * 4])
                .copied()
                .collect::<Vec<_>>();
            assert!(!samples.contains(&label));
            samples.push(label);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn all_font_options_have_turkish_glyphs() {
        let mut ctx = Context::new();
        let names = choices(&mut ctx);
        assert!(names.len() > 5);
        for name in names.iter() {
            for weight in WEIGHTS {
                assert!(
                    ctx.text.family_supports(name, TURKISH, weight),
                    "{name} {weight}"
                );
            }
        }
    }
}
