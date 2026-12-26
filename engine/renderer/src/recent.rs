//! A handful of large, reproducible GPU assets. The front was drawn
//! most recently. Inspecting metadata alone doesn't keep a buffer alive.
pub(super) struct Recent<T, const N: usize>(Vec<(u64, T)>);

impl<T, const N: usize> Recent<T, N> {
    pub fn new() -> Self {
        Self(Vec::with_capacity(N))
    }

    pub fn contains_key(&self, key: &u64) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }

    pub fn get(&self, key: &u64) -> Option<&T> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, t)| t)
    }

    pub fn touch(&mut self, key: &u64) -> Option<&T> {
        let pos = self.0.iter().position(|(k, _)| k == key)?;
        self.0[..=pos].rotate_right(1);
        Some(&self.0[0].1)
    }

    /// Make space before allocating the replacement.
    pub fn insert(&mut self, key: u64, create: impl FnOnce() -> T) {
        self.0.retain(|(k, _)| *k != key);
        if self.0.len() == N { self.0.pop(); }
        self.0.insert(0, (key, create()));
    }

    pub fn clear(&mut self) {
        self.0.clear()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl<T, const N: usize> std::ops::Index<&u64> for Recent<T, N> {
    type Output = T;
    fn index(&self, key: &u64) -> &T {
        self.get(key).expect("prepared for this frame")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_distant_visit_does_not_evict_the_universe_in_view() {
        let mut c = Recent::<u32, 3>::new();
        for k in 0..3 { c.insert(k, || k as u32) }
        for k in 3..100 {
            assert_eq!(c.touch(&0), Some(&0));
            assert!(c.get(&(k - 2)).is_some());
            c.insert(k, || k as u32);
            assert_eq!(c.len(), 3);
            assert!(!c.contains_key(&(k - 2)));
            assert_eq!(c[&0], 0);
        }
        c.insert(0, || 42);
        assert_eq!(c[&0], 42);
        assert_eq!(c.len(), 3);
        c.clear();
        assert_eq!(c.len(), 0);
    }
}
