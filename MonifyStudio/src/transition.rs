use super::*;
use rustify_audio::{Blend, StreamDecoder};

#[derive(PartialEq)]
struct Plan {
    position: usize,
    count: usize,
    shuffle: bool,
    smart: bool,
    repeat: usize,
    length: u64,
    pitch: i32,
    tempo: i32,
    quality: bool,
}

pub struct Cue {
    plan: Plan,
    index: usize,
    item: Item,
    loading: Option<Receiver<Result<StreamDecoder, String>>>,
}

impl Studio {
    // Prepare on a worker, but let the audio callback choose the exact handover frame.
    pub(super) fn local_transition(&mut self, ctx: &mut Context) {
        let Some(player) = &self.deck.player else {
            self.deck.cue = None;
            return;
        };
        if player.take_handover()
            && let Some(cue) = self.deck.cue.take()
        {
            self.deck.pos = cue.index;
            self.mix.heard(&cue.item.source);
            self.deck.current = Some(cue.item);
            self.deck.apply(&self.prefs);
        }
        if player.is_mixing() {
            return;
        }
        let plan = Plan {
            position: self.deck.pos,
            count: self.deck.queue.len(),
            shuffle: self.deck.shuffle,
            repeat: self.deck.repeat,
            smart: self.prefs.smart,
            pitch: self.prefs.pitch,
            tempo: self.prefs.tempo,
            quality: self.prefs.quality,
            length: if self.prefs.auto_next {
                self.prefs.transition_ms()
            } else {
                0
            },
        };
        if let Some(cue) = &self.deck.cue
            && (cue.plan != plan
                || self
                    .deck
                    .queue
                    .get(cue.index)
                    .is_none_or(|t| t.source != cue.item.source))
        {
            if !player.drop_next() {
                return;
            }
            self.deck.cue = None;
        }
        if plan.length == 0 || self.deck.paused || player.is_finished() {
            return;
        }
        let Some(duration) = self.deck.current.as_ref().map(|t| t.duration) else {
            return;
        };
        let left = duration.saturating_sub(player.position_ms());
        if left > plan.length + 8000 {
            return;
        }
        if self.deck.cue.is_none() {
            let Some(index) = self.next_index(true, true) else {
                return;
            };
            let Some(item) = self.deck.queue.get(index).filter(|t| t.available) else {
                return;
            };
            let Source::File(path) = item.source.clone() else {
                return;
            };
            let (tx, rx) = mpsc::channel();
            let shift = self.prefs.shift();
            let quality = plan.quality;
            thread::spawn(move || {
                let _ =
                    tx.send(StreamDecoder::file(&path).map(|d| d.transposed(shift).cubic(quality)));
            });
            self.deck.cue = Some(Cue {
                plan,
                index,
                item: item.clone(),
                loading: Some(rx),
            });
        }
        let Some(cue) = &mut self.deck.cue else {
            return;
        };
        let Some(rx) = &cue.loading else { return };
        let result = rx.try_recv();
        if matches!(result, Err(mpsc::TryRecvError::Empty)) {
            ctx.request_repaint_after(Duration::from_millis(25));
            return;
        }
        // A failed preparation stays marked until normal end-of-track playback retries.
        cue.loading = None;
        if let Ok(Ok(reader)) = result {
            let length_ms = cue
                .plan
                .length
                .min(duration / 3)
                .min(cue.item.duration / 3)
                .min(left.saturating_sub(150));
            let blend = Blend {
                leave_ms: duration - length_ms,
                length_ms,
                speed: 1.,
                ..Default::default()
            };
            player.blend_into(reader, cue.item.duration, blend);
        }
    }
}
