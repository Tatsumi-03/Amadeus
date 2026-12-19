//! What plays, and in what order. The rules are in planning/tickets/05-library-vocabulary.md.

use crate::TrackId;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Repeat {
    #[default]
    Off,
    Lineup,
    Track,
}

/// A move the queue can make. The interface asks for one ahead of time, so the sound engine can join it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Pick,
    Lineup(usize),
    Again,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Heard {
    track: TrackId,
    pick: bool,
    /// Where the lineup stood. Unknown once the lineup has been replaced or reordered.
    upcoming: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Queue {
    picks: VecDeque<TrackId>,
    /// In the order it plays.
    lineup: Vec<TrackId>,
    /// The album or playlist's own order.
    normal: Vec<TrackId>,
    /// Where each `lineup` entry sits in `normal`, so a track listed twice stays two entries.
    places: Vec<usize>,
    /// The first lineup entry that hasn't started yet.
    upcoming: usize,
    current: Option<TrackId>,
    current_is_pick: bool,
    shuffle: bool,
    pub repeat: Repeat,
    pub lineup_name: String,
    pub lineup_is_album: bool,
    history: Vec<Heard>,
}

impl Queue {
    /// Replaces the lineup and starts at `start`. Picks stay.
    pub fn play(&mut self, tracks: Vec<TrackId>, start: usize, name: String, is_album: bool) {
        self.remember();
        self.forget_places();
        self.places = (0..tracks.len()).collect();
        self.normal = tracks.clone();
        self.current = tracks.get(start).copied();
        self.current_is_pick = false;
        self.upcoming = (start + 1).min(tracks.len());
        self.lineup = tracks;
        self.lineup_name = name;
        self.lineup_is_album = is_album;
        if self.shuffle {
            self.mix();
        }
    }

    pub fn current(&self) -> Option<TrackId> {
        self.current
    }
    pub fn current_is_pick(&self) -> bool {
        self.current_is_pick
    }
    pub fn shuffle(&self) -> bool {
        self.shuffle
    }
    pub fn picks(&self) -> impl ExactSizeIterator<Item = TrackId> + '_ {
        self.picks.iter().copied()
    }
    /// The rest of the lineup, after whatever is playing now.
    pub fn rest(&self) -> &[TrackId] {
        &self.lineup[self.upcoming..]
    }

    pub fn play_next(&mut self, track: TrackId) {
        self.picks.push_front(track);
    }
    pub fn add(&mut self, track: TrackId) {
        self.picks.push_back(track);
    }
    pub fn clear_picks(&mut self) {
        self.picks.clear();
    }

    /// What comes after the current track. `skipping` is the owner pressing next, which leaves a repeated track.
    pub fn next(&self, skipping: bool) -> Option<(Step, TrackId)> {
        if self.repeat == Repeat::Track && !skipping {
            return self.current.map(|t| (Step::Again, t));
        }
        if let Some(&t) = self.picks.front() {
            return Some((Step::Pick, t));
        }
        match self.lineup.get(self.upcoming) {
            Some(&t) => Some((Step::Lineup(self.upcoming), t)),
            None if self.repeat == Repeat::Lineup => self.lineup.first().map(|&t| (Step::Lineup(0), t)),
            None => None,
        }
    }

    pub fn take(&mut self, step: Step) {
        match step {
            Step::Again => {}
            Step::Pick => {
                self.remember();
                self.current = self.picks.pop_front();
                self.current_is_pick = true;
            }
            Step::Lineup(i) => {
                self.remember();
                self.current = self.lineup.get(i).copied();
                self.current_is_pick = false;
                self.upcoming = (i + 1).min(self.lineup.len());
            }
        }
    }

    /// Goes to a track further down the queue, dropping what was skipped over.
    pub fn jump(&mut self, pick: bool, i: usize) {
        if pick {
            self.picks.drain(..i.min(self.picks.len()));
            self.take(Step::Pick);
        } else {
            self.take(Step::Lineup(self.upcoming + i));
        }
    }

    /// Back to the track played before this one.
    pub fn previous(&mut self) -> Option<TrackId> {
        let before = self.history.pop()?;
        match before.upcoming {
            Some(upcoming) => {
                self.upcoming = upcoming;
                self.current_is_pick = before.pick;
            }
            // It isn't part of this lineup, so it plays like a pick and the lineup resumes after it.
            None => {
                if self.current.is_some() && !self.current_is_pick {
                    self.upcoming -= 1;
                }
                self.current_is_pick = true;
            }
        }
        self.current = Some(before.track);
        self.current
    }

    /// Everything has played. The lineup stays, so it can be started again.
    pub fn finish(&mut self) {
        self.remember();
        self.current = None;
    }

    pub fn set_shuffle(&mut self, on: bool) {
        if on == self.shuffle {
            return;
        }
        self.shuffle = on;
        self.forget_places();
        if on {
            self.mix();
        } else {
            if self.upcoming > 0 {
                self.upcoming = self.places[self.upcoming - 1] + 1;
            }
            self.places = (0..self.normal.len()).collect();
            self.lineup = self.normal.clone();
        }
    }

    /// Mixes the rest of the lineup once.
    fn mix(&mut self) {
        let mut seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
        let rest = &mut self.places[self.upcoming..];
        for i in (1..rest.len()).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            rest.swap(i, (seed % (i as u64 + 1)) as usize);
        }
        self.lineup = self.places.iter().map(|&p| self.normal[p]).collect();
    }

    fn forget_places(&mut self) {
        self.history.iter_mut().for_each(|h| h.upcoming = None);
    }

    fn remember(&mut self) {
        if let Some(track) = self.current {
            self.history.push(Heard { track, pick: self.current_is_pick, upcoming: Some(self.upcoming) });
            if self.history.len() > 200 {
                self.history.remove(0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(tracks: &[TrackId], start: usize) -> Queue {
        let mut q = Queue::default();
        q.play(tracks.to_vec(), start, "Album".into(), true);
        q
    }
    /// Lets every track finish by itself and lists what was heard.
    fn run(q: &mut Queue, most: usize) -> Vec<TrackId> {
        let mut heard: Vec<_> = q.current().into_iter().collect();
        while let Some((step, _)) = q.next(false) {
            if heard.len() == most {
                break;
            }
            q.take(step);
            heard.extend(q.current());
        }
        heard
    }

    #[test]
    fn starting_at_track_four_continues_from_there() {
        assert_eq!(run(&mut playing(&[1, 2, 3, 4, 5, 6], 3), 99), [4, 5, 6]);
    }

    #[test]
    fn picks_play_before_the_rest_and_only_once() {
        let mut q = playing(&[1, 2, 3], 0);
        q.add(10);
        q.add(11);
        q.play_next(12);
        q.repeat = Repeat::Lineup;
        assert_eq!(run(&mut q, 8), [1, 12, 10, 11, 2, 3, 1, 2]);
    }

    #[test]
    fn a_new_album_keeps_the_picks() {
        let mut q = playing(&[1, 2], 0);
        q.add(10);
        q.play(vec![5, 6], 0, "Other".into(), true);
        assert_eq!(run(&mut q, 99), [5, 10, 6]);
    }

    #[test]
    fn repeat_track_repeats_until_skipped() {
        let mut q = playing(&[1, 2], 0);
        q.repeat = Repeat::Track;
        assert_eq!(run(&mut q, 3), [1, 1, 1]);
        let (step, t) = q.next(true).unwrap();
        assert_eq!(t, 2);
        q.take(step);
        assert_eq!(q.current(), Some(2));
    }

    #[test]
    fn shuffle_plays_each_track_once_and_undoes_itself() {
        let all: Vec<TrackId> = (0..50).collect();
        let mut q = playing(&all, 10);
        q.set_shuffle(true);
        assert_eq!(q.current(), Some(10));
        assert_ne!(q.rest(), &all[11..]);
        let mut heard = run(&mut q.clone(), 999);
        heard.sort();
        assert_eq!(heard, &all[10..]);
        q.set_shuffle(false);
        assert_eq!(q.rest(), &all[11..]);
    }

    #[test]
    fn shuffle_keeps_a_track_that_is_listed_twice() {
        let mut q = playing(&[7, 8, 7, 9], 2);
        q.set_shuffle(true);
        q.set_shuffle(false);
        assert_eq!(q.rest(), [9]);
    }

    #[test]
    fn previous_walks_back_through_picks_and_the_lineup() {
        let mut q = playing(&[1, 2, 3], 0);
        q.add(10);
        for _ in 0..2 {
            let (s, _) = q.next(false).unwrap();
            q.take(s);
        }
        assert_eq!(q.current(), Some(2));
        assert_eq!(q.previous(), Some(10));
        assert_eq!(q.previous(), Some(1));
        assert_eq!(q.rest(), [2, 3]);
        assert_eq!(q.previous(), None);
    }

    #[test]
    fn going_back_past_a_new_album_resumes_that_album() {
        let mut q = playing(&[1, 2], 0);
        q.play(vec![5, 6], 0, "Other".into(), true);
        assert_eq!(q.previous(), Some(1));
        assert_eq!(run(&mut q, 99), [1, 5, 6]);
    }

    #[test]
    fn jumping_to_a_pick_drops_the_ones_before_it() {
        let mut q = playing(&[1, 2], 0);
        q.add(10);
        q.add(11);
        q.add(12);
        q.jump(true, 1);
        assert_eq!(q.current(), Some(11));
        assert_eq!(q.picks().collect::<Vec<_>>(), [12]);
        q.jump(false, 0);
        assert_eq!(q.current(), Some(2));
    }
}
