use std::{cell::UnsafeCell, iter, mem::MaybeUninit, ptr::NonNull};

use crate::{Ref, rc::RcTable};

/// A single-threaded arena allocator with reference counting.
///
/// `Arena<T>` manages a pool of `T` values and provides `Ref<'arena, T>` handles
/// that automatically manage the lifetime of the allocated values using reference counting.
/// When the last `Ref` to a value is dropped, the value is deallocated.
///
/// # Safety
/// - `Arena<T>` is not `Sync` and must be used in a single thread.
/// - `Ref<'arena, T>` ensures the arena outlives all references to its values.
#[derive(Debug)]
pub struct Arena<T> {
    state: UnsafeCell<ArenaState<T>>,
}

impl<T> Arena<T> {
    /// Creates a new arena with zero initial capacity.
    ///
    /// Allocations will fail until `grow` is called or `with_capacity` is used.
    pub fn new() -> Self {
        let state = ArenaState::new();
        Self {
            state: UnsafeCell::new(state),
        }
    }

    /// Creates a new arena with the specified initial capacity.
    ///
    /// # Parameters
    /// - `capacity`: The initial number of slots to allocate.
    pub fn with_capacity(capacity: usize) -> Self {
        let state = ArenaState::with_capacity(capacity);
        Self {
            state: UnsafeCell::new(state),
        }
    }

    /// Allocates a new value in the arena and returns a reference-counted handle.
    ///
    /// Returns `None` if the arena is full and cannot allocate more slots.
    /// The returned `Ref` will keep the value alive until all references are dropped.
    ///
    /// # Safety
    /// The lifetime `'arena` ensures the arena outlives all `Ref` instances.
    pub fn alloc(&self, value: T) -> Option<Ref<'_, T>> {
        let id = unsafe {
            let state = &mut *self.state.get();
            state.alloc(value)
        }?;

        unsafe {
            let arena = &*self.state.get();
            Some(Ref::new(id, NonNull::from_ref(arena)))
        }
    }

    /// Increases the capacity of the arena to at least `new_cap`.
    ///
    /// This allows allocating more values. Existing `Ref` instances remain valid.
    ///
    /// # Panics
    /// Panics if `new_cap` is less than the current capacity.
    pub fn grow(&mut self, new_cap: usize) {
        unsafe {
            let state = &mut *self.state.get();
            state.grow(new_cap);
        }
    }
}

/// Internal state of the arena, containing data storage and reference counts.
#[derive(Debug)]
pub(crate) struct ArenaState<T> {
    pub(crate) data: Vec<MaybeUninit<T>>,
    pub(crate) ref_counts: RcTable,
    cursor: usize,
    free_list: Vec<usize>,
}

impl<T> ArenaState<T> {
    pub(crate) fn new() -> Self {
        Self {
            data: Vec::new(),
            cursor: 0,
            ref_counts: RcTable::new(),
            free_list: Vec::new(),
        }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        let data = iter::repeat_with(MaybeUninit::<T>::uninit)
            .take(capacity)
            .collect();

        Self {
            data,
            cursor: 0,
            ref_counts: RcTable::with_capacity(capacity),
            free_list: Vec::with_capacity(capacity / 4),
        }
    }

    pub fn alloc(&mut self, value: T) -> Option<usize> {
        let id = self.alloc_free_slot()?;
        self.data[id].write(value);

        debug_assert!(self.ref_counts.get_strong(id) == Some(&0));
        self.ref_counts.init(id);

        Some(id)
    }

    fn alloc_free_slot(&mut self) -> Option<usize> {
        if let Some(id) = self.free_list.pop() {
            Some(id)
        } else if self.cursor < self.data.len() {
            let id = self.cursor;
            self.cursor += 1;
            Some(id)
        } else {
            None
        }
    }

    pub fn release(&mut self, id: usize) {
        unsafe {
            self.data[id].assume_init_drop();
        }

        self.free_list.push(id);
    }

    pub fn grow(&mut self, new_cap: usize) {
        let old_cap = self.data.len();
        assert!(new_cap > old_cap);

        // expand data
        self.data.resize_with(new_cap, MaybeUninit::uninit);

        // expand rc table
        self.ref_counts.grow(new_cap);
    }
}

impl<T> Drop for ArenaState<T> {
    fn drop(&mut self) {
        if std::mem::needs_drop::<T>() {
            let mut dropped = BitSet::new(self.cursor);
            for &id in &self.free_list {
                if id < self.cursor {
                    dropped.insert(id);
                }
            }

            for id in 0..self.cursor {
                if !dropped.contains(id) {
                    unsafe {
                        self.data[id].assume_init_drop();
                    }
                }
            }
        }
    }
}

/// A simple bitset for tracking which slots have been freed.
///
/// Uses `Vec<u8>` for compact storage (8 bits per byte).
struct BitSet {
    bits: Vec<u8>,
}

impl BitSet {
    /// Creates a new bitset with capacity for `capacity` bits.
    fn new(capacity: usize) -> Self {
        let num_bytes = (capacity + 7) / 8;
        Self {
            bits: vec![0; num_bytes],
        }
    }

    /// Sets the bit at `index` to 1.
    ///
    /// If `index` is out of bounds, does nothing.
    fn insert(&mut self, index: usize) {
        let byte_index = index / 8;
        if byte_index >= self.bits.len() {
            return; // out of bounds, ignore
        }
        let bit_index = index % 8;
        self.bits[byte_index] |= 1 << bit_index;
    }

    /// Returns true if the bit at `index` is set.
    ///
    /// Returns false if `index` is out of bounds.
    fn contains(&self, index: usize) -> bool {
        let byte_index = index / 8;
        if byte_index >= self.bits.len() {
            return false;
        }
        let bit_index = index % 8;
        (self.bits[byte_index] & (1 << bit_index)) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::BitSet;

    #[test]
    fn test_bitset_new() {
        let bs = BitSet::new(10);
        assert_eq!(bs.bits.len(), 2); // 10 bits need 2 bytes
    }

    #[test]
    fn test_bitset_insert_contains() {
        let mut bs = BitSet::new(10);
        assert!(!bs.contains(0));
        bs.insert(0);
        assert!(bs.contains(0));
        assert!(!bs.contains(1));
    }

    #[test]
    fn test_bitset_multiple_inserts() {
        let mut bs = BitSet::new(20);
        bs.insert(5);
        bs.insert(15);
        assert!(bs.contains(5));
        assert!(bs.contains(15));
        assert!(!bs.contains(10));
    }

    #[test]
    fn test_bitset_boundary() {
        let mut bs = BitSet::new(8);
        bs.insert(7);
        assert!(bs.contains(7));
        assert!(!bs.contains(8)); // out of capacity, but should not panic
    }

    #[test]
    fn test_bitset_large_index() {
        let mut bs = BitSet::new(100);
        bs.insert(99);
        assert!(bs.contains(99));
    }
}
