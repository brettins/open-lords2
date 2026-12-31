use super::*;
use crate::county::County;

impl History {
    pub fn new() -> History {
        History {
            entries: vec![
                [HistoryEntry::default(); crate::tables::HISTORY_COUNTIES];
                crate::tables::HISTORY_SEASONS
            ],
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    /// The ring and its three cursors as saved: ours or `g_saveBlocks` 10 and 66 to 68. `None` when a cursor leaves it.
    pub fn restore(
        entries: Vec<[HistoryEntry; crate::tables::HISTORY_COUNTIES]>,
        head: usize,
        tail: usize,
        len: usize,
    ) -> Option<History> {
        let seasons = crate::tables::HISTORY_SEASONS;
        (entries.len() == seasons && head < seasons && tail < seasons && len <= seasons)
            .then_some(History { entries, head, tail, len })
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn record(&mut self, counties: &[County]) {
        let slot = &mut self.entries[self.head];
        for c in 1..=crate::tables::HISTORY_COUNTIES {
            let county = &counties[c];
            slot[c - 1] = HistoryEntry {
                population: county.population,
                happiness: county.happiness as i8,
            };
        }
        self.len += 1;
        if self.len > crate::tables::HISTORY_SEASONS {
            self.len = crate::tables::HISTORY_SEASONS;
            self.tail += 1;
            if self.tail >= crate::tables::HISTORY_SEASONS {
                self.tail = 0;
            }
        }
        self.head += 1;
        if self.head >= crate::tables::HISTORY_SEASONS {
            self.head = 0;
        }
    }

    pub fn county(&self, county: usize) -> Vec<HistoryEntry> {
        if county < 1 || county > crate::tables::HISTORY_COUNTIES {
            return Vec::new();
        }
        (0..self.len)
            .map(|i| {
                let slot = (self.tail + i) % crate::tables::HISTORY_SEASONS;
                self.entries[slot][county - 1]
            })
            .collect()
    }

    pub fn latest(&self) -> Option<&[HistoryEntry; crate::tables::HISTORY_COUNTIES]> {
        if self.len == 0 {
            return None;
        }
        let slot =
            (self.head + crate::tables::HISTORY_SEASONS - 1) % crate::tables::HISTORY_SEASONS;
        Some(&self.entries[slot])
    }
}
