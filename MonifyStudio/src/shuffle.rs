//! Smart shuffle plans the queue once, so the crossfader, UI and online player
//! all agree on the next song. Recommendations only use real, already loaded items.
use super::*;
use rand::Rng;
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Mix {
    original: Option<Vec<Item>>,
    suggested: HashSet<Source>,
    recent: VecDeque<Source>,
    plays: HashMap<Source, u16>,
    pub resume_queue: bool,
}

impl Mix {
    pub fn heard(&mut self, source: &Source) {
        if self.recent.front() == Some(source)
            || !matches!(source, Source::File(_) | Source::Track(_))
        {
            return;
        }
        let count = self.plays.entry(source.clone()).or_default();
        *count = count.saturating_add(1);
        self.recent.retain(|s| s != source);
        self.recent.push_front(source.clone());
        self.recent.truncate(24);
    }
    pub fn sign_out(&mut self) {
        self.recent.retain(|s| matches!(s, Source::File(_)));
        self.plays.retain(|s, _| matches!(s, Source::File(_)));
        if self
            .original
            .as_ref()
            .is_some_and(|q| q.iter().any(|i| !i.file()))
        {
            self.clear_queue()
        }
    }
    fn clear_queue(&mut self) {
        self.original = None;
        self.suggested.clear();
        self.resume_queue = false;
    }
}

struct Tags {
    artist: String,
    guests: Vec<String>,
    album: String,
}

impl Tags {
    fn of(t: &Item) -> Self {
        let mut credits = t
            .detail
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty() && *name != "Bu Mac")
            .map(spotify::fold);
        Self {
            artist: credits.next().unwrap_or_default(),
            guests: credits.collect(),
            album: spotify::fold(t.album.trim()),
        }
    }
    fn credits(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.artist)
            .chain(&self.guests)
            .filter(|s| !s.is_empty())
    }
    fn conflicts(&self, other: &Self) -> u8 {
        let shared = self
            .credits()
            .any(|name| name == &other.artist || other.guests.contains(name));
        2 * u8::from(shared) + u8::from(!self.album.is_empty() && self.album == other.album)
    }
}

struct Pick {
    track: Item,
    tags: Tags,
    rank: i32,
}

fn rank(liked: bool, frequent: bool, plays: u16, recent: Option<usize>) -> i32 {
    i32::from(liked) * 18 + i32::from(frequent) * 12 + i32::from(plays.min(5)) * 3
        - recent.map_or(0, |age| 220 - age.min(50) as i32)
}

// Use a rolling window so a library of thousands of files does not require
// a full rescan per track. A dominant artist gets priority while there are
// still songs by other artists to separate them.
fn ordered(mut pool: Vec<Pick>, head: Pick) -> Vec<Pick> {
    pool.sort_unstable_by_key(|x| x.rank);
    let mut artists = HashMap::<String, usize>::new();
    let mut albums = HashMap::<String, usize>::new();
    for p in &pool {
        for (counts, key) in [(&mut artists, &p.tags.artist), (&mut albums, &p.tags.album)] {
            if !key.is_empty() {
                *counts.entry(key.clone()).or_default() += 1;
            }
        }
    }
    let mut out = Vec::with_capacity(pool.len() + 1);
    out.push(head);
    while !pool.is_empty() {
        let last = &out.last().unwrap().tags;
        let score = |p: &Pick| {
            let count = artists
                .get(&p.tags.artist)
                .copied()
                .unwrap_or(0)
                .max(albums.get(&p.tags.album).copied().unwrap_or(0));
            (
                last.conflicts(&p.tags),
                count * 2 < pool.len(),
                std::cmp::Reverse(p.rank),
            )
        };
        let mut best = (pool.len().saturating_sub(32)..pool.len())
            .min_by_key(|&i| score(&pool[i]))
            .unwrap();
        if score(&pool[best]).0 != 0
            && pool.len() > 32
            && artists.get(&last.artist) != Some(&pool.len())
            && albums.get(&last.album) != Some(&pool.len())
        {
            // Move another artist in from beyond the window when possible.
            if let Some(i) = pool[..pool.len() - 32]
                .iter()
                .rposition(|p| last.conflicts(&p.tags) == 0)
            {
                best = i;
            }
        }
        let next = pool.remove(best);
        for (counts, key) in [
            (&mut artists, &next.tags.artist),
            (&mut albums, &next.tags.album),
        ] {
            if let Some(n) = counts.get_mut(key) {
                *n -= 1;
            }
        }
        out.push(next);
    }
    out
}

impl Studio {
    pub(super) fn managed_mix(&self) -> bool {
        self.mix.original.is_some()
            && self
                .deck
                .current
                .as_ref()
                .zip(self.deck.queue.get(self.deck.pos))
                .is_some_and(|(a, b)| a.source == b.source)
    }
    pub(super) fn shuffle_mode(&self) -> usize {
        if !self.deck.shuffle {
            0
        } else if self.prefs.smart {
            2
        } else {
            1
        }
    }
    pub(super) fn shuffle_icon(&self) -> Icon {
        if self.shuffle_mode() == 2 {
            Icon::Sparkles
        } else {
            Icon::Shuffle
        }
    }
    pub(super) fn is_suggestion(&self, source: &Source) -> bool {
        self.mix.suggested.contains(source)
    }
    pub(super) fn shuffle(&mut self) {
        self.set_shuffle((self.shuffle_mode() + 1) % 3);
    }

    fn plan_mix(&mut self, index: usize) {
        if self.shuffle_mode() != 2
            || self.deck.queue.is_empty()
            || self
                .deck
                .queue
                .iter()
                .any(|t| !matches!(t.source, Source::Track(_) | Source::File(_)))
        {
            return;
        }
        let local = self.deck.queue[index].file();
        let favorites: HashSet<_> = self.prefs.favorites.iter().collect();
        let mut recent: HashMap<_, _> = self
            .feed_items(&Feed::Recent)
            .iter()
            .take(24)
            .enumerate()
            .rev()
            .map(|(i, t)| (&t.source, i))
            .collect();
        recent.extend(self.mix.recent.iter().enumerate().map(|(i, s)| (s, i)));
        let top: HashSet<_> = self
            .feed_items(&Feed::Top)
            .iter()
            .map(|t| &t.source)
            .collect();
        let pick = |t: &Item| {
            let liked = match &t.source {
                Source::File(p) => favorites.contains(p),
                _ => self.favorite(t),
            };
            let bonus = rank(
                liked,
                top.contains(&t.source),
                self.mix.plays.get(&t.source).copied().unwrap_or(0),
                recent.get(&t.source).copied(),
            );
            Pick {
                track: t.clone(),
                tags: Tags::of(t),
                rank: rand::rng().random_range(0..100) + bonus,
            }
        };
        let head = pick(&self.deck.queue[index]);
        let pool = self
            .deck
            .queue
            .iter()
            .enumerate()
            .filter(|(i, t)| *i != index && t.available)
            .map(|(_, t)| pick(t))
            .collect();
        let lineup = ordered(pool, head);
        let artists: HashSet<_> = lineup.iter().flat_map(|p| p.tags.credits()).collect();
        let albums: HashSet<_> = lineup
            .iter()
            .map(|p| &p.tags.album)
            .filter(|s| !s.is_empty())
            .collect();
        // Local files sometimes have genre/tempo tags even when the artist
        // is unknown. Treat only actual tags as a similarity signal.
        use ambient::MotionHint;
        let mut tempos = HashSet::new();
        let mut calm = false;
        let mut brisk = false;
        for p in &lineup {
            match p.track.motion_hint {
                MotionHint::Tempo(bpm) => {
                    tempos.extend(bpm.saturating_sub(6)..=bpm.saturating_add(6));
                }
                MotionHint::Calm => calm = true,
                MotionHint::Brisk => brisk = true,
                MotionHint::Unknown => (),
            }
        }
        let mut seen: HashSet<_> = self.deck.queue.iter().map(|t| &t.source).collect();
        let mut suggestions: Vec<_> = self
            .local
            .iter()
            .chain(self.feeds.values().flat_map(|v| &v.items))
            .filter(|t| {
                t.available
                    && t.file() == local
                    && matches!(t.source, Source::File(_) | Source::Track(_))
                    && !recent.contains_key(&t.source)
                    && seen.insert(&t.source)
            })
            .filter(|t| {
                let tags = Tags::of(t);
                tags.credits().any(|name| artists.contains(name))
                    || albums.contains(&tags.album)
                    || match t.motion_hint {
                        MotionHint::Calm => calm,
                        MotionHint::Brisk => brisk,
                        MotionHint::Tempo(bpm) => tempos.contains(&bpm),
                        MotionHint::Unknown => false,
                    }
            })
            .take(128)
            .map(pick)
            .collect();
        suggestions.sort_unstable_by_key(|x| x.rank);

        let mut added = HashSet::new();
        let mut queue = Vec::with_capacity(lineup.len());
        let interval = lineup.len().clamp(2, 4);
        let mut until = interval.min(lineup.len().saturating_sub(1)).max(1);
        let single_artist = artists.len() == 1;
        let mut songs = lineup.into_iter().peekable();
        while let Some(p) = songs.next() {
            queue.push(p.track);
            until = until.saturating_sub(1);
            if until == 0
                && let Some(i) = suggestions
                    .iter()
                    .rposition(|s| {
                        p.tags.conflicts(&s.tags) == 0
                            && songs
                                .peek()
                                .is_none_or(|next| next.tags.conflicts(&s.tags) == 0)
                    })
                    .or_else(|| {
                        // In a one-artist collection, an artist repeat can be
                        // unavoidable. At least choose a different album.
                        single_artist
                            .then(|| {
                                suggestions.iter().rposition(|s| {
                                    p.tags.conflicts(&s.tags) & 1 == 0
                                        && songs.peek().is_none_or(|next| {
                                            next.tags.conflicts(&s.tags) & 1 == 0
                                        })
                                })
                            })
                            .flatten()
                    })
            {
                let extra = suggestions.remove(i).track;
                added.insert(extra.source.clone());
                queue.push(extra);
                until = interval;
            }
        }
        self.mix.suggested = added;
        self.mix.original = Some(std::mem::replace(&mut self.deck.queue, queue));
        self.deck.pos = 0;
    }

    pub(super) fn select_queue(&mut self, tracks: Vec<Item>, source: &Source) {
        let Some(index) = tracks.iter().position(|v| &v.source == source) else {
            return;
        };
        self.mix.clear_queue();
        self.deck.queue = tracks;
        self.deck.pos = index;
        self.plan_mix(index);
        self.play(self.deck.pos)
    }

    pub(super) fn set_shuffle(&mut self, mode: usize) {
        let old = self.shuffle_mode();
        if mode == old {
            return;
        }
        self.prefs.shuffle = mode != 0;
        self.deck.shuffle = self.prefs.shuffle;
        self.prefs.smart = mode == 2;
        self.modified();
        self.notice = Some(
            lang::tr(
                [
                    "Karıştırma kapalı",
                    "Normal karıştırma",
                    "Akıllı karıştırma",
                ][mode],
            )
            .into(),
        );
        let current = self.deck.queue.get(self.deck.pos).cloned();
        let mut changed = false;
        if let Some(t) = &current {
            if let Some(mut old_queue) = self.mix.original.take() {
                self.deck.pos = old_queue
                    .iter()
                    .position(|x| x.source == t.source)
                    .unwrap_or_else(|| {
                        // If a suggested track is playing, finish it before resuming
                        // the original sequence. No other suggestions survive.
                        old_queue.insert(0, t.clone());
                        0
                    });
                self.deck.queue = old_queue;
                self.mix.suggested.clear();
                changed = true;
            }
            if mode == 2 {
                self.plan_mix(self.deck.pos);
                changed = self.mix.original.is_some();
            }
            if changed && self.pending_play.is_some() {
                self.pending_play = Some(self.deck.pos);
            }
            if changed && let Some((_, i, _)) = &mut self.pending_local {
                *i = self.deck.pos;
            }
        }
        if self.deck.online() && self.ready {
            if old == 1 || mode == 1 {
                self.action(Action::Shuffle(mode == 1));
            }
            if changed
                && current.as_ref().is_some_and(|t| {
                    self.deck
                        .current
                        .as_ref()
                        .is_some_and(|c| c.source == t.source)
                })
            {
                self.mix.resume_queue = true;
                if !self.deck.paused {
                    self.resume_mix();
                }
            }
        }
    }

    pub(super) fn resume_mix(&mut self) {
        self.mix.resume_queue = false;
        let ids = self
            .deck
            .queue
            .iter()
            .skip(self.deck.pos)
            .filter(|t| t.available)
            .filter_map(|t| t.source.uri())
            .take(100)
            .collect::<Vec<_>>();
        if !ids.is_empty() {
            self.action(Action::Requeue(ids, self.deck.position()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str, artist: &str, album: &str) -> Item {
        Item {
            source: Source::Track(id.into()),
            title: id.into(),
            detail: artist.into(),
            album: album.into(),
            art: String::new(),
            duration: 120000,
            motion_hint: Default::default(),
            explicit: false,
            available: true,
        }
    }

    #[test]
    fn ranking_avoids_recent_tracks_and_gives_liked_and_frequent_a_boost() {
        let neutral = rank(false, false, 0, None);
        assert!(rank(true, false, 0, None) > neutral);
        assert!(rank(false, true, 0, None) > neutral);
        assert!(rank(false, false, 5, None) > neutral);
        assert!(rank(true, true, 9, Some(20)) + 100 < neutral);
        let mut mix = Mix::default();
        let t = Source::Track("1".into());
        mix.heard(&t);
        mix.heard(&t);
        assert_eq!(mix.plays[&t], 1);
        mix.heard(&Source::Track("2".into()));
        mix.heard(&t);
        assert_eq!(mix.plays[&t], 2);
        mix.sign_out();
        assert!(mix.plays.is_empty() && mix.recent.is_empty());
    }

    #[test]
    fn smart_mode_respects_the_selection_and_restores_the_original_local_queue() {
        let mut app = Studio::new(Prefs::default());
        let mut tracks = vec![
            track("a", "A", "one"),
            track("b", "B", "two"),
            track("c", "C", "three"),
            track("d", "D", "four"),
        ];
        for t in &mut tracks {
            t.source = Source::File(t.title.clone().into());
        }
        app.deck.queue = tracks.clone();
        app.deck.current = Some(tracks[1].clone());
        app.deck.pos = 1;
        app.mix.heard(&tracks[2].source);
        app.set_shuffle(2);
        assert_eq!(app.deck.pos, 0);
        assert_eq!(app.deck.queue[0], tracks[1]);
        assert_eq!(app.deck.queue.last(), Some(&tracks[2]));
        assert_eq!(app.next_index(true, true), Some(1));
        app.deck.repeat = 2;
        assert_eq!(app.next_index(true, true), Some(0));
        let prefs: Prefs =
            serde_json::from_slice(&serde_json::to_vec(&app.prefs).unwrap()).unwrap();
        assert_eq!(Studio::new(prefs).shuffle_mode(), 2);
        app.shuffle();
        assert_eq!(app.shuffle_mode(), 0);
        assert_eq!(app.deck.queue, tracks);
        assert_eq!(app.deck.pos, 1);
        app.shuffle();
        assert_eq!(app.shuffle_mode(), 1);
        app.shuffle();
        assert_eq!(app.shuffle_mode(), 2);
    }

    #[test]
    fn shared_credits_are_recognized_in_both_directions() {
        let a = Tags::of(&track("a", "İpek, Oya", "First"));
        let b = Tags::of(&track("b", "OYA", "Second"));
        let c = Tags::of(&track("c", "Cem, İPEK", "Third"));
        assert!(a.conflicts(&b) > 0 && b.conflicts(&a) > 0);
        assert!(c.conflicts(&a) > 0 && a.conflicts(&c) > 0);
        assert_eq!(b.conflicts(&c), 0);
    }

    #[test]
    fn repeated_primary_artist_or_album_loses_to_a_clean_match() {
        let mut app = Studio::new(Prefs::default());
        app.deck.queue = vec![
            track("a", "Ali", "One"),
            track("b", "Ali, Bob", "Two"),
            track("c", "Carol", "ONE"),
            track("d", "D", "Four"),
        ];
        app.set_shuffle(2);
        assert_eq!(app.deck.queue[1].title, "d");
        assert!(
            app.deck
                .queue
                .windows(2)
                .all(|w| Tags::of(&w[0]).conflicts(&Tags::of(&w[1])) == 0)
        );
    }

    #[test]
    fn playing_a_suggestion_preserves_its_marker_and_stopping_smart_keeps_the_song() {
        let mut app = Studio::new(Prefs::default());
        let (tx, rx) = mpsc::channel();
        app.session = Some(tx);
        app.logged = true;
        app.ready = true;
        let list = vec![
            track("a", "First", "1"),
            track("b", "Second", "2"),
            track("c", "Third", "3"),
        ];
        let extra = track("d", "First", "4");
        app.feeds.insert(
            Feed::Likes,
            Results {
                items: vec![extra.clone()],
                ..Default::default()
            },
        );
        app.set_shuffle(2);
        app.select_queue(list.clone(), &list[0].source);
        let index = app
            .deck
            .queue
            .iter()
            .position(|i| i.source == extra.source)
            .unwrap();
        app.play(index);
        app.playing(extra.clone(), false, 4321);
        assert!(app.is_suggestion(&extra.source));
        assert!(app.managed_mix());
        app.set_shuffle(0);
        assert!(!app.is_suggestion(&extra.source));
        assert_eq!(app.deck.queue[app.deck.pos], extra);
        assert_eq!(&app.deck.queue[1..], list);
        assert!(
            matches!(rx.try_iter().last(), Some(Action::Requeue(ids,4321)) if ids.first().unwrap()=="spotify:track:d")
        );
    }

    #[test]
    fn online_queue_uses_known_similar_songs_and_does_not_start_while_paused() {
        let mut app = Studio::new(Prefs::default());
        let (tx, rx) = mpsc::channel();
        app.session = Some(tx);
        app.logged = true;
        app.ready = true;
        let list = [
            track("a", "Ali", "One"),
            track("b", "B", "Two"),
            track("c", "C", "Three"),
        ];
        let suggested = track("d", "ALİ", "Four");
        let mut blocked = track("e", "Ali", "Five");
        blocked.available = false;
        app.feeds.insert(
            Feed::Top,
            Results {
                items: vec![
                    suggested.clone(),
                    blocked,
                    list[0].clone(),
                    track("f", "Other", "Six"),
                ],
                ..Default::default()
            },
        );
        app.set_shuffle(2);
        app.select(list[0].clone(), &list);
        assert!(
            matches!(rx.try_recv(),Ok(Action::Play(ids)) if ids.len()==4 && ids[0]=="spotify:track:a" && ids[2]=="spotify:track:d")
        );
        assert!(matches!(rx.try_recv(), Ok(Action::Shuffle(false))));
        assert!(app.is_suggestion(&suggested.source));
        app.playing(list[0].clone(), false, 12345);
        app.playing(list[0].clone(), true, 12345);
        assert!(matches!(rx.try_recv(), Ok(Action::Saved(_, None))));
        app.set_shuffle(0);
        assert!(!app.is_suggestion(&suggested.source));
        assert_eq!(app.deck.queue, list);
        assert!(rx.try_recv().is_err());
        app.toggle();
        assert!(matches!(rx.try_recv(),Ok(Action::Requeue(ids,12345)) if ids.len()==3));
        assert!(rx.try_recv().is_err());
    }
}
