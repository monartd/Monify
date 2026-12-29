use super::*;

/// Per-viewport scrolling in logical points. Keep the unrounded offset between
/// frames so a slow trackpad gesture can accumulate subpixel movement.
pub(super) struct Scroll {
    position: Spring,
    target: f32,
    limit: f32,
    precise: bool,
    grab: f32,
}

impl Default for Scroll {
    fn default() -> Self {
        Self {
            position: Spring::new(0.),
            target: 0.,
            limit: 0.,
            precise: false,
            grab: 0.,
        }
    }
}

impl Scroll {
    pub fn offset(&self) -> f32 {
        self.position.value
    }

    pub fn moving(&self) -> bool {
        self.target != self.offset()
    }

    pub fn jump(&mut self, offset: f32) {
        self.target = offset.clamp(0., self.limit);
        self.position.set(self.target);
    }

    pub fn set_limit(&mut self, limit: f32) -> bool {
        self.limit = limit.max(0.);
        self.target = self.target.min(self.limit);
        if self.offset() > self.limit {
            self.jump(self.limit);
            return true;
        }
        false
    }

    fn advance(&mut self, delta: f32, precise: bool, dt: f32, reduce: bool) {
        if delta != 0. {
            // Reversing direction must stop the old motion immediately.
            if (self.target - self.offset()) * delta < 0. {
                self.jump(self.offset());
            }
            self.precise = precise;
            self.target = (self.target + delta).clamp(0., self.limit);
        }
        if !self.moving() {
            return;
        }
        let distance = self.target - self.offset();
        // Near the end of very long lists a single f32 step can exceed
        // our stopping threshold. Never schedule an invisible tail forever.
        let precision = (self.target * f32::EPSILON * 4.).max(0.05);
        if reduce || distance.abs() < precision {
            self.jump(self.target);
        } else if self.precise {
            // macOS already sends momentum as pixel deltas. Only bridge
            // irregular sample spacing, without adding a second fling.
            let fraction = -(-dt / 0.018).exp_m1();
            self.position.set(self.offset() + distance * fraction);
        } else {
            // Critical damping distributes wheel steps over multiple frames.
            self.position
                .step_within(self.target, Tuning::new(0.15, 1.), dt, precision);
            if (self.target - self.offset()) * distance <= 0. {
                self.jump(self.target);
            }
        }
    }

    pub fn update(&mut self, u: &mut Canvas, key: &str, view: Rect) -> f32 {
        let delta =
            -u.c.scroll_area_axes(Id::new(key), view, u.layer, false, true)
                .y;
        if u.c.input.pressed || u.c.input.canceled {
            self.jump(self.offset());
        }
        // The idle time before the first wheel event isn't animation time.
        let dt = if self.moving() {
            u.c.dt
        } else {
            u.c.dt.min(1. / 60.)
        };
        self.advance(delta, u.c.input.precise_scroll, dt, u.c.theme.reduce_motion);
        if self.moving() {
            u.c.request_repaint();
        }
        let scale = u.c.pixels_per_point;
        ((self.offset() * scale).round() / scale).min(self.limit)
    }

    pub fn scrollbar(&mut self, u: &mut Canvas, view: Rect) {
        if self.limit <= 0. || view.height() <= 28. {
            return;
        }
        let len = (view.height().powi(2) / (view.height() + self.limit)).max(28.);
        let travel = view.height() - len;
        let mut thumb = rect(
            view.right() + 6.,
            view.top() + travel * self.offset() / self.limit,
            5.,
            len,
        );
        let q = u.hit("scroller", thumb.expand(2.), true);
        if (q.held || q.released)
            && let Some(p) = q.pointer
        {
            if q.pressed {
                self.grab = p.y - thumb.top();
            }
            let top = (p.y - self.grab - view.top()).clamp(0., travel);
            if !q.pressed && !u.c.input.canceled {
                let old = self.offset();
                self.jump(self.limit * top / travel);
                if self.offset() != old {
                    u.c.request_relayout();
                }
                thumb = thumb.translate(vec2(0., view.top() + top - thumb.top()));
            }
        }
        u.fill(
            thumb,
            3.,
            Color::white(if q.held || q.hovered { 0.43 } else { 0.22 }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooth_motion_settles_without_overshoot_at_all_caps() {
        for fps in FPS_LIMITS {
            let dt = 1. / f32::from(fps);
            for precise in [false, true] {
                for start in [0., 235_000., 1_000_000.] {
                    let mut s = Scroll::default();
                    s.set_limit(start + 500.);
                    s.jump(start);
                    s.advance(56., precise, dt, false);
                    assert!(s.offset() > start && s.offset() < start + 56.);
                    for _ in 0..fps / 2 {
                        let prev = s.offset();
                        s.advance(0., false, dt, false);
                        assert!((prev..=start + 56.).contains(&s.offset()));
                    }
                    assert_eq!(s.offset(), start + 56.);
                    assert!(!s.moving());
                }
            }
        }
    }

    #[test]
    fn reversal_bounds_and_reduce_motion_cancel_residual_travel() {
        let mut s = Scroll::default();
        s.set_limit(400.);
        s.advance(240., false, 0.016, false);
        let first = s.offset();
        s.advance(-5., false, 0.016, false);
        assert!(s.offset() < first);
        assert_eq!(s.target, first - 5.);
        let reversed = s.offset();
        s.advance(100., true, 0.016, true);
        assert!(!s.moving());
        assert_eq!(s.offset(), reversed + 100.);
        s.advance(1000., true, 0.016, false);
        s.set_limit(30.);
        assert_eq!(s.offset(), 30.);
        s.advance(-1., true, 0.016, true);
        assert_eq!(s.offset(), 29.);
        s.advance(-300., false, 0.016, true);
        assert_eq!(s.offset(), 0.);
    }

    #[test]
    fn uneven_trackpad_samples_keep_distance_and_fill_gaps() {
        let mut s = Scroll::default();
        s.set_limit(1200.);
        for _ in 0..10 {
            let prev = s.offset();
            s.advance(24., true, 1. / 60., false);
            let mid = s.offset();
            s.advance(0., false, 1. / 60., false);
            assert!(prev < mid && mid < s.offset());
        }
        for _ in 0..12 {
            s.advance(0., false, 1. / 60., false);
        }
        assert_eq!(s.offset(), 240.);
        assert!(!s.moving());
    }
}
