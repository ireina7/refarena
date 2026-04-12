use std::{marker::PhantomData, ptr::NonNull};

use crate::arena::{Arena, ArenaState};

/// A reference-counted handle to a value allocated in an `Arena`.
///
/// `Ref<'arena, T>` provides shared access to a `T` value stored in the arena.
/// The value is automatically deallocated when the last `Ref` is dropped.
///
/// # Safety
/// - The `'arena` lifetime ensures the arena outlives this reference.
/// - Cloning increases the reference count; dropping decreases it.
/// - When the count reaches zero, the value is deallocated.
#[derive(Debug)]
pub struct Ref<'arena, T> {
    id: usize,
    arena: NonNull<ArenaState<T>>,

    _data: PhantomData<&'arena Arena<T>>,
}

impl<'arena, T> Ref<'arena, T> {
    pub(crate) fn new(id: usize, arena: NonNull<ArenaState<T>>) -> Self {
        Self {
            id,
            arena,
            _data: PhantomData,
        }
    }
}

impl<'arena, T> Clone for Ref<'arena, T> {
    fn clone(&self) -> Self {
        let id = self.id;
        unsafe {
            let arena = &mut *self.arena.as_ptr();
            let table = &mut arena.ref_counts;

            assert!(
                table.counts[id].strong > 0,
                "Cloning Ref with zero count id {}",
                id
            );
            table.counts[id].inc();
        }
        Self {
            id: self.id,
            arena: self.arena,
            _data: self._data,
        }
    }
}

impl<'arena, T> Drop for Ref<'arena, T> {
    /// Drops the `Ref`, decreasing the reference count.
    ///
    /// If this is the last reference, the value is deallocated.
    /// Panics if the count would go negative (double drop).
    fn drop(&mut self) {
        let id = self.id;
        unsafe {
            let table = &mut self.arena.as_mut().ref_counts;
            let cnt = table.counts[id].dec();

            if cnt == 0 {
                panic!("Double drop detected for Ref id {}", self.id);
            }
            if cnt == 1 {
                self.arena.as_mut().release(self.id);
            }
        }
    }
}

#[derive(Debug)]
pub struct RcTable {
    counts: Vec<RefCount>,
}

impl RcTable {
    pub fn new() -> Self {
        Self { counts: Vec::new() }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            counts: vec![RefCount::new(); capacity],
        }
    }

    pub fn grow(&mut self, cap: usize) {
        self.counts.resize_with(cap, RefCount::new);
    }

    pub fn zero(&mut self, id: usize) {
        self.counts[id].zero();
    }

    pub fn init(&mut self, id: usize) {
        self.counts[id].strong = 1;
    }

    pub fn get(&self, id: usize) -> Option<&RefCount> {
        self.counts.get(id)
    }

    pub fn get_mut(&mut self, id: usize) -> Option<&mut RefCount> {
        self.counts.get_mut(id)
    }

    pub fn get_strong(&self, id: usize) -> Option<&usize> {
        self.counts.get(id).map(|cnt| &cnt.strong)
    }
}

#[derive(Debug, Clone)]
pub struct RefCount {
    pub strong: usize,
}

impl RefCount {
    fn new() -> Self {
        Self { strong: 0 }
    }

    fn zero(&mut self) {
        self.strong = 0;
    }

    /// increment the strongcount and return the old value
    fn inc(&mut self) -> usize {
        let ans = self.strong;
        self.strong += 1;
        ans
    }

    /// decrement the strongcount and return the old value
    /// if the strongcount is already zero, it will stay zero and return zero
    fn dec(&mut self) -> usize {
        let ans = self.strong;
        if self.strong > 0 {
            self.strong -= 1;
        }
        ans
    }
}

impl<'arena, T> std::ops::Deref for Ref<'arena, T> {
    type Target = T;

    /// Dereferences the `Ref` to access the underlying value.
    ///
    /// # Safety
    /// The value must be initialized and the arena must be valid.
    fn deref(&self) -> &Self::Target {
        unsafe {
            let arena = &*self.arena.as_ptr();
            arena.data[self.id].assume_init_ref()
        }
    }
}
