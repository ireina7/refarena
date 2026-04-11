use std::{iter, mem::MaybeUninit, ptr::NonNull};

use crate::{Ref, rc::RcTable};

pub struct Arena<T> {
    data: Vec<MaybeUninit<T>>,
    cursor: usize,

    ref_counts: Box<RcTable>,
    free_list: Vec<usize>,
}

impl<T> Arena<T> {
    pub fn new() -> Self {
        Self {
            data: Vec::new(),
            cursor: 0,
            ref_counts: Box::new(RcTable::new()),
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
            ref_counts: Box::new(RcTable::with_capacity(capacity)),
            free_list: Vec::with_capacity(capacity / 4),
        }
    }

    pub fn alloc(&mut self, value: T) -> Option<Ref<'_, T>> {
        let id = self.alloc_free_slot()?;
        self.data[id].write(value);

        debug_assert!(self.ref_counts.get_strong(id) == Some(&0));
        self.ref_counts.zero(id);

        Some(Ref::new(
            id,
            NonNull::from_mut(self),
            NonNull::from_mut(&mut self.ref_counts),
        ))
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
}
