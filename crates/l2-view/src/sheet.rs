
use std::cell::RefCell;
use std::sync::Arc;

use l2_formats::{DecodedFrame, Pl8, Result};

pub struct Sheet {
    bytes: Vec<u8>,
    count: usize,
    largest: (i32, i32),
    frames: RefCell<Vec<Option<Arc<DecodedFrame>>>>,
}

impl Sheet {
    pub fn new(bytes: Vec<u8>) -> Result<Self> {
        let frames = Pl8::parse(&bytes)?.frames;
        let count = frames.len();
        // `Pl8::decode`: a decoded frame is at most `height + overhang_rows` high.
        let largest = frames.iter().fold((0, 0), |(w, h), f| {
            (w.max(f.width as i32), h.max(f.height as i32 + f.overhang_rows as i32))
        });
        l2_net::trace_do!(l2_net::trace_draw::sheet_born(bytes.as_ptr() as usize, &bytes););
        Ok(Sheet { bytes, count, largest, frames: RefCell::new(vec![None; count]) })
    }

    /// No frame is wider or higher.
    pub fn largest(&self) -> (i32, i32) {
        self.largest
    }

    pub fn frame_count(&self) -> usize {
        self.count
    }

    /// #232: shared, so a blit copies no frame.
    pub fn frame(&self, index: usize) -> Option<Arc<DecodedFrame>> {
        l2_net::trace_do!(l2_net::trace_draw::frame_of(self.bytes.as_ptr() as usize, index););
        if index >= self.count {
            return None;
        }
        if let Some(f) = &self.frames.borrow()[index] {
            return Some(f.clone());
        }
        let decoded = Arc::new(Pl8::parse(&self.bytes).ok()?.decode(index).ok()?);
        self.frames.borrow_mut()[index] = Some(decoded.clone());
        Some(decoded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_pl8() -> Vec<u8> {
        let mut v = vec![0u8; 8 + 16];
        v[0] = 0; // storage family: raw
        v[2] = 1; // one frame
        v[8] = 2; // width
        v[10] = 2; // height
        v[12..16].copy_from_slice(&24u32.to_le_bytes()); // data offset
        v[20] = 0; // shape 0, raw rectangle
        v.extend_from_slice(&[1, 2, 3, 4]);
        v
    }

    #[test]
    fn a_frame_decodes_once_and_reads_back_the_same() {
        let s = Sheet::new(tiny_pl8()).unwrap();
        assert_eq!(s.frame_count(), 1);
        let a = s.frame(0).unwrap();
        let b = s.frame(0).unwrap();
        assert_eq!(a.indices, vec![1, 2, 3, 4]);
        assert_eq!(a.indices, b.indices);
        assert!(s.frames.borrow()[0].is_some(), "the frame should be cached");
    }

    #[test]
    fn an_index_past_the_end_is_none_rather_than_a_panic() {
        let s = Sheet::new(tiny_pl8()).unwrap();
        assert!(s.frame(1).is_none());
        assert!(s.frame(9999).is_none());
    }
}
