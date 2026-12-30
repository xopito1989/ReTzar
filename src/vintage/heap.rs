//! The memory the program asks for: blocks in lists by size, for its heap,
//! and pages.
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Heap {
    /// Where the memory never given begins, and where it ends.
    next: u32,
    end: u32,
    /// Freed blocks, by size.
    free: BTreeMap<u32, Vec<u32>>,
    /// The size of every block in use: that asked for, and that given.
    used: BTreeMap<u32, (u32, u32)>,
}
impl Heap {
    pub fn new(range: std::ops::Range<u32>) -> Self {
        Self {
            next: range.start,
            end: range.end,
            free: BTreeMap::new(),
            used: BTreeMap::new(),
        }
    }
    /// The sizes given: a few per power of two, so that blocks serve again.
    fn fit(size: u32, align: u32) -> u32 {
        let size = size.max(1).next_multiple_of(align);
        let step = (size.next_power_of_two() / 8).max(align);
        size.next_multiple_of(step)
    }
    /// A block of `size` bytes, at a multiple of `align` (16 or 4096).
    pub fn take(&mut self, size: u32, align: u32) -> Option<u32> {
        if size > 1 << 28 {
            return None;
        }
        // Pages and blocks never mix: their sizes tell them apart.
        let given = Self::fit(size, align) | u32::from(align > 16);
        let at = match self.free.get_mut(&given).and_then(Vec::pop) {
            Some(at) => at,
            None => {
                let at = self.next.next_multiple_of(align);
                let next = at.checked_add(given & !1)?;
                if next > self.end {
                    return None;
                }
                self.next = next;
                at
            }
        };
        self.used.insert(at, (size, given));
        Some(at)
    }
    pub fn give(&mut self, at: u32) -> bool {
        match self.used.remove(&at) {
            Some((_, given)) => {
                self.free.entry(given).or_default().push(at);
                true
            }
            None => false,
        }
    }
    pub fn size(&self, at: u32) -> Option<u32> {
        self.used.get(&at).map(|u| u.0)
    }
    /// The block `at` lies in, for the pages.
    pub fn holding(&self, at: u32) -> Option<(u32, u32)> {
        let (from, (size, _)) = self.used.range(..=at).next_back()?;
        (at < from + size).then_some((*from, *size))
    }
    pub fn top(&self) -> u32 {
        self.next
    }
}
