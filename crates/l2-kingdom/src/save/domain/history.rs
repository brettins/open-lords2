use super::*;
use crate::kingdom::{History, HistoryEntry};
use crate::tables::{
    HISTORY_COUNTIES, HISTORY_SEASONS,
};
use l2_net::canonical::{Canonical, Encode, Reader};

impl Encode for History {
    fn encode(&self, out: &mut Canonical) {
        out.u32(self.head as u32);
        out.u32(self.tail as u32);
        out.u32(self.len as u32);
        out.u32(HISTORY_SEASONS as u32);
        out.u32(HISTORY_COUNTIES as u32);
        for season in &self.entries {
            for entry in season {
                out.i32(entry.population);
                out.i8(entry.happiness);
            }
        }
    }
}

pub(crate) fn decode_history(input: &mut Reader<'_>) -> Result<History, LoadError> {
    let head = input.u32()? as usize;
    let tail = input.u32()? as usize;
    let len = input.u32()? as usize;
    let seasons = input.u32()? as usize;
    let counties = input.u32()? as usize;
    if seasons != HISTORY_SEASONS || counties != HISTORY_COUNTIES {
        return Err(LoadError::CorruptHistory { head, tail, len });
    }
    let mut entries = vec![[HistoryEntry::default(); HISTORY_COUNTIES]; HISTORY_SEASONS];
    for slot in entries.iter_mut().flatten() {
        *slot = HistoryEntry { population: input.i32()?, happiness: input.i8()? };
    }
    History::restore(entries, head, tail, len).ok_or(LoadError::CorruptHistory { head, tail, len })
}
