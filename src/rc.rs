use std::{marker::PhantomData, ptr::NonNull};

use crate::arena::Arena;

#[derive(Debug)]
pub struct Ref<'arena, T> {
    id: usize,
    arena: NonNull<Arena<T>>,
    count: NonNull<RcTable>,

    _data: PhantomData<&'arena Arena<T>>,
}

impl<'arena, T> Ref<'arena, T> {
    pub fn new(id: usize, arena: NonNull<Arena<T>>, count: NonNull<RcTable>) -> Self {
        Self {
            id,
            arena,
            count,
            _data: PhantomData,
        }
    }
}

impl<'arena, T> Clone for Ref<'arena, T> {
    fn clone(&self) -> Self {
        let id = self.id;
        unsafe {
            let table = &mut *self.count.as_ptr();

            debug_assert!(table.counts[id].strong_count > 0);
            table.counts[id].inc();
        }
        Self {
            id: self.id,
            arena: self.arena,
            count: self.count,
            _data: self._data,
        }
    }
}

impl<'arena, T> Drop for Ref<'arena, T> {
    fn drop(&mut self) {
        let id = self.id;
        unsafe {
            let table = self.count.as_mut();
            let cnt = table.counts[id].dec();

            debug_assert!(cnt > 0);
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

    pub fn zero(&mut self, id: usize) {
        self.counts[id].zero();
    }

    pub fn get(&self, id: usize) -> Option<&RefCount> {
        self.counts.get(id)
    }

    pub fn get_mut(&mut self, id: usize) -> Option<&mut RefCount> {
        self.counts.get_mut(id)
    }

    pub fn get_strong(&self, id: usize) -> Option<&usize> {
        self.counts.get(id).map(|cnt| &cnt.strong_count)
    }
}

#[derive(Debug, Clone)]
pub struct RefCount {
    strong_count: usize,
}

impl RefCount {
    fn new() -> Self {
        Self { strong_count: 0 }
    }

    fn zero(&mut self) {
        self.strong_count = 0;
    }

    fn inc(&mut self) -> usize {
        let ans = self.strong_count;
        self.strong_count += 1;
        ans
    }

    fn dec(&mut self) -> usize {
        let ans = self.strong_count;
        if self.strong_count > 0 {
            self.strong_count -= 1;
        }
        ans
    }
}
