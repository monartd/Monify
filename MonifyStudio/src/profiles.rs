// Session-only directory. Profiles come from Spotify metadata, never a web page.
use super::*;

#[derive(Default)]
pub(super) struct Directory {
    users: HashMap<String, Item>,
    public_lists: std::collections::VecDeque<Item>,
    verified: HashSet<String>,
    requested: HashSet<String>,
    in_flight: bool,
    blocked: bool,
}

impl Directory {
    pub fn remember(&mut self, item: &Item) {
        match &item.source {
            Source::User(id) => {
                self.verified.insert(id.clone());
                self.users.insert(id.clone(), item.clone());
            }
            Source::Playlist(_) if !self.verified.contains(&item.album) => {
                if let Some(owner) = spotify::user(&item.album, &item.detail)
                    && (!item.detail.is_empty() || !self.users.contains_key(&item.album))
                {
                    self.users.insert(item.album.clone(), owner);
                }
            }
            _ => return,
        }
        if self.users.len() > 2048
            && let Some(key) = self
                .users
                .keys()
                .find(|key| !self.verified.contains(*key))
                .or_else(|| self.users.keys().next())
                .cloned()
        {
            self.users.remove(&key);
            self.verified.remove(&key);
            self.requested.remove(&key);
        }
    }

    // Only publicly searchable catalog results belong on a profile.
    // Never infer a playlist's visibility from membership in the library.
    pub fn remember_search_results(&mut self, items: &[Item]) {
        for list in items
            .iter()
            .filter(|t| matches!(t.source, Source::Playlist(_)))
        {
            if !spotify::user_id(&list.album) {
                continue;
            }
            if let Some(i) = self
                .public_lists
                .iter()
                .position(|v| v.source == list.source)
            {
                self.public_lists.remove(i);
            }
            self.public_lists.push_front(list.clone());
            self.public_lists.truncate(250);
        }
    }

    pub fn lists(&self, owner: &str) -> Vec<Item> {
        self.public_lists
            .iter()
            .filter(|t| t.album == owner)
            .cloned()
            .collect()
    }

    pub fn matches(&self, query: &str) -> Vec<Item> {
        let term = query.trim();
        if let Some(id) = term.strip_prefix('@') {
            return self.users.get(id.trim()).cloned().into_iter().collect();
        }
        let folded = spotify::fold(term);
        if folded.is_empty() {
            return vec![];
        }
        let mut matches: Vec<_> = self
            .users
            .iter()
            .filter_map(|(id, user)| {
                let name = spotify::fold(&user.title);
                let key = spotify::fold(id);
                let rank = if name == folded {
                    0
                } else if key == folded {
                    1
                } else if name.starts_with(&folded) {
                    2
                } else if name.contains(&folded) || key.contains(&folded) {
                    3
                } else {
                    return None;
                };
                Some((rank, name, id, user))
            })
            .collect();
        matches.sort_unstable_by(|a, b| (a.0, &a.1, a.2).cmp(&(b.0, &b.1, b.2)));
        matches
            .into_iter()
            .map(|(_, _, _, user)| user.clone())
            .collect()
    }

    pub fn image_done(&mut self, blocked: bool) {
        self.in_flight = false;
        self.blocked |= blocked;
    }
}

impl Studio {
    pub(super) fn people_page(&mut self, f: &Feed, term: &str, next: usize, more: bool) {
        let items = self.people.matches(term);
        let limit = if self.prefs.low { 11 } else { 51 };
        let page = self.feeds.entry(f.clone()).or_default();
        let advance = more && next > page.offset && next <= 201;
        let scan =
            advance && next < limit && items.len() < 21 && self.page == Page::Spotify(f.clone());
        page.items = items;
        page.offset = next;
        page.busy = false;
        page.more = advance && (scan || !page.items.is_empty());
        if scan {
            self.feed(f.clone(), true);
        }
    }

    // Only request details for visible owners. A denied endpoint stops the
    // enrichment pass, leaving the real names and IDs usable.
    pub(super) fn request_avatar(&mut self, id: &str) {
        if self.prefs.low
            || self.people.in_flight
            || self.people.blocked
            || self.people.verified.contains(id)
            || !self.logged
            || self.session.is_none()
            || !self.people.requested.insert(id.to_owned())
        {
            return;
        }
        self.people.in_flight = true;
        self.action(Action::UserImage(id.to_owned()));
    }
}
