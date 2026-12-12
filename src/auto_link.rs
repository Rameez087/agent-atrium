// Match Claude's local submission timestamps against stable foreground tab observations.
use crate::{discovery::session_id, integration::session_key};
use serde::Deserialize;
use std::{
    collections::{HashMap, VecDeque},
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

const HISTORY_TAIL: u64 = 64 * 1024;
const OBSERVATION_WINDOW_MS: u64 = 6_000;
const MAX_SAMPLE_GAP_MS: u64 = 1_250;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Submission<'a> {
    session_id: &'a str,
    timestamp: u64,
}

fn submissions(bytes: &[u8]) -> impl Iterator<Item = (u64, String)> + '_ {
    bytes
        .split_inclusive(|byte| *byte == b'\n')
        .filter_map(|line| {
            if line.last() != Some(&b'\n') {
                return None;
            }
            let submission = serde_json::from_slice::<Submission<'_>>(line).ok()?;
            session_id(submission.session_id)
                .then(|| (submission.timestamp, session_key(submission.session_id)))
        })
}

#[derive(Default)]
pub struct History {
    files: HashMap<PathBuf, (SystemTime, u64)>,
}

impl History {
    pub fn changes(&mut self, paths: impl Iterator<Item = PathBuf>) -> Vec<(u64, String)> {
        let mut events = Vec::new();
        for path in paths {
            let Some((revision, bytes)) = read_changed(&path, self.files.get(&path).copied())
            else {
                continue;
            };
            self.files.insert(path, revision);
            events.extend(submissions(&bytes));
        }
        events.sort_unstable();
        events.dedup();
        events
    }
}

type Revision = (SystemTime, u64);

fn read_changed(path: &Path, previous: Option<Revision>) -> Option<(Revision, Vec<u8>)> {
    let mut file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    let revision = (meta.modified().ok()?, meta.len());
    if previous == Some(revision) {
        return None;
    }
    let start = meta.len().saturating_sub(HISTORY_TAIL);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.take(HISTORY_TAIL).read_to_end(&mut bytes).ok()?;
    if start != 0 {
        let boundary = bytes.iter().position(|byte| *byte == b'\n')? + 1;
        bytes.drain(..boundary);
    }
    Some((revision, bytes))
}

pub struct Observations<T> {
    samples: VecDeque<(u64, Option<T>)>,
    last_submission: HashMap<String, u64>,
    proposals: HashMap<String, T>,
}

impl<T> Default for Observations<T> {
    fn default() -> Self {
        Self {
            samples: VecDeque::new(),
            last_submission: HashMap::new(),
            proposals: HashMap::new(),
        }
    }
}

impl<T: Clone + Eq> Observations<T> {
    pub fn sample(&mut self, time: u64, selected: Option<T>) {
        self.samples.push_back((time, selected));
        while self
            .samples
            .front()
            .is_some_and(|(sampled, _)| time.saturating_sub(*sampled) > OBSERVATION_WINDOW_MS)
            || self.samples.len() > 40
        {
            self.samples.pop_front();
        }
    }

    pub fn observe(&mut self, id: &str, submitted: u64) -> Option<T> {
        let previous = self.last_submission.entry(id.into()).or_default();
        if submitted <= *previous {
            return None;
        }
        let (after, second) = self.samples.iter().find(|(time, _)| *time >= submitted)?;
        *previous = submitted;
        let (before, first) = self
            .samples
            .iter()
            .rev()
            .find(|(time, _)| *time < submitted)?;
        if after.saturating_sub(*before) > MAX_SAMPLE_GAP_MS || first != second {
            self.proposals.remove(id);
            return None;
        }
        let Some(selected) = second.as_ref() else {
            self.proposals.remove(id);
            return None;
        };
        if self
            .proposals
            .iter()
            .any(|(chat, tab)| chat != id && tab == selected)
        {
            self.proposals.retain(|_, tab| tab != selected);
            return None;
        }
        let earlier = self.proposals.insert(id.into(), selected.clone());
        (earlier.as_ref() == Some(selected)).then(|| selected.clone())
    }

    #[cfg(windows)]
    pub fn retain(&mut self, mut active: impl FnMut(&str) -> bool) {
        self.last_submission.retain(|id, _| active(id));
        self.proposals.retain(|id, _| active(id));
    }

    #[cfg(windows)]
    pub fn forget(&mut self, id: &str) {
        self.proposals.remove(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn learns_two_tabs_without_titles_and_rejects_repeated_history() {
        let mut samples = Observations::default();
        for (time, tab) in [
            (1000, "a"),
            (1400, "a"),
            (1800, "b"),
            (2200, "b"),
            (2600, "a"),
            (3000, "a"),
            (3400, "b"),
            (3800, "b"),
        ] {
            samples.sample(time, Some(tab));
        }
        assert_eq!(samples.observe("chat1", 1200), None);
        assert_eq!(samples.observe("chat1", 1200), None);
        assert_eq!(samples.observe("chat2", 2000), None);
        assert_eq!(samples.observe("chat1", 2800), Some("a"));
        assert_eq!(samples.observe("chat2", 3600), Some("b"));
        assert_eq!(samples.observe("chat3", 3200), None);
    }

    #[test]
    fn declines_to_learn_two_sessions_seen_in_the_same_tab() {
        let mut samples = Observations::default();
        for time in [1000, 1400, 1800, 2200, 2600] {
            samples.sample(time, Some("same tab"));
        }
        assert_eq!(samples.observe("first", 1200), None);
        assert_eq!(samples.observe("second", 1600), None);
        assert_eq!(samples.observe("first", 2000), None);
        assert_eq!(samples.observe("second", 2400), None);
    }

    #[test]
    fn reads_only_completed_submission_metadata() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("history.jsonl");
        let id = "00000000-0000-0000-0000-000000000001";
        let event =
            format!(r#"{{"display":"Example prompt","sessionId":"{id}","timestamp":1200}}"#);
        fs::write(&path, format!("{event}\n{event}")).unwrap();
        let mut history = History::default();
        assert_eq!(
            history.changes([path.clone()].into_iter()),
            vec![(1200, session_key(id))]
        );
        assert!(history.changes([path].into_iter()).is_empty());
    }
}
