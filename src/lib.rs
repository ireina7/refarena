pub mod arena;
pub mod rc;

pub use arena::Arena;
pub use rc::{RcTable, Ref, RefCount};

#[cfg(test)]
mod tests {
    use super::*;

    struct Data(usize);

    impl Drop for Data {
        fn drop(&mut self) {
            println!("dropping data with id {}", self.0);
        }
    }

    #[test]
    fn test_alloc() {
        let arena = Arena::with_capacity(10);
        let mut hs = Vec::new();
        for i in 0..20 {
            let h = arena.alloc(Data(i));
            hs.push(h);
        }

        println!("Left loop");
    }

    #[test]
    fn test_grow() {
        let mut arena = Arena::with_capacity(5);
        arena.grow(10);
        let mut refs = Vec::new();
        for i in 0..10 {
            if let Some(r) = arena.alloc(Data(i)) {
                refs.push(r);
            }
        }
        // refs should be valid
        assert_eq!(refs.len(), 10);
    }

    #[test]
    fn test_clone_drop() {
        let arena = Arena::with_capacity(1);
        let r1 = arena.alloc(Data(42)).unwrap();
        let r2 = r1.clone();
        // r1 and r2 both hold references
        drop(r1);
        // r2 still holds, data not dropped yet
        drop(r2);
        // now data should be dropped
    }

    #[test]
    fn test_deref() {
        let arena = Arena::with_capacity(1);
        let r = arena.alloc(Data(123)).unwrap();
        assert_eq!(r.0, 123);
    }

    #[test]
    fn test_alloc_failure() {
        let arena = Arena::with_capacity(2);
        let _r1 = arena.alloc(Data(1)).unwrap();
        let _r2 = arena.alloc(Data(2)).unwrap();
        assert!(arena.alloc(Data(3)).is_none());
    }

    #[test]
    fn test_slot_reuse() {
        let arena = Arena::with_capacity(2);
        let r1 = arena.alloc(Data(10)).unwrap();
        let r2 = arena.alloc(Data(20)).unwrap();
        drop(r1); // release slot 0
        let r3 = arena.alloc(Data(30)).unwrap(); // should reuse slot 0
        assert_eq!(r3.0, 30);
        drop(r2);
        drop(r3);
    }

    #[test]
    fn test_multiple_refs() {
        let arena = Arena::with_capacity(1);
        let r1 = arena.alloc(Data(42)).unwrap();
        let r2 = r1.clone();
        let r3 = r1.clone();
        // all three refs point to same data
        assert_eq!(r1.0, 42);
        assert_eq!(r2.0, 42);
        assert_eq!(r3.0, 42);
        drop(r1);
        drop(r2);
        // r3 still holds, data not dropped
        drop(r3);
        // now dropped
    }

    #[test]
    fn test_grow_preserves_refs() {
        let mut arena = Arena::with_capacity(2);
        arena.grow(5);
        let r1 = arena.alloc(Data(1)).unwrap();
        let r2 = arena.alloc(Data(2)).unwrap();
        let r3 = arena.alloc(Data(3)).unwrap();
        let r4 = arena.alloc(Data(4)).unwrap();
        // all refs valid
        assert_eq!(r1.0, 1);
        assert_eq!(r2.0, 2);
        assert_eq!(r3.0, 3);
        assert_eq!(r4.0, 4);
    }

    #[test]
    fn test_zero_capacity() {
        let arena = Arena::new();
        assert!(arena.alloc(Data(1)).is_none());
    }

    #[test]
    fn test_large_alloc() {
        let arena = Arena::with_capacity(1000);
        let mut refs = Vec::new();
        for i in 0..1000 {
            let r = arena.alloc(Data(i)).unwrap();
            refs.push(r);
        }
        assert!(arena.alloc(Data(1000)).is_none());
        // drop all
        drop(refs);
    }

    #[test]
    fn test_drop_order() {
        // Test that data is dropped when last ref is dropped
        let arena = Arena::with_capacity(1);
        let r = arena.alloc(Data(99)).unwrap();
        drop(r);
        // Data(99) should be dropped here
    }
}
