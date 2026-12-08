// Часть проекта Lemma с открытым исходным кодом.
// Лицензия EPL 2.0, подробнее в файле LICENSE. Copyright (c) 2026 Lemma

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

pub struct Id<T> {
    pub(crate) index: u32,
    pub(crate) generation: u32,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.generation == other.generation
    }
}

impl<T> Eq for Id<T> {}

impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.index.hash(state);
        self.generation.hash(state);
    }
}

impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({}:v{})", self.index, self.generation)
    }
}

impl<T> Id<T> {
    pub(crate) fn new(index: u32, generation: u32) -> Self {
        Self {
            index,
            generation,
            _marker: PhantomData,
        }
    }

    pub fn index(self) -> usize {
        self.index as usize
    }
}

/// Аллокатор поколенческих id для SoA массивов
pub struct IdAllocator<T> {
    generations: Vec<u32>,
    alive: Vec<bool>,
    free_list: Vec<u32>,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Default for IdAllocator<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> IdAllocator<T> {
    pub fn new() -> Self {
        Self {
            generations: Vec::new(),
            alive: Vec::new(),
            free_list: Vec::new(),
            _marker: PhantomData,
        }
    }

    /// Возвращает (id, переиспользован ли слот)
    pub fn alloc(&mut self) -> (Id<T>, bool) {
        if let Some(index) = self.free_list.pop() {
            let idx = index as usize;
            self.alive[idx] = true;
            let gen = self.generations[idx];
            (Id::new(index, gen), true)
        } else {
            let index = self.generations.len() as u32;
            self.generations.push(0);
            self.alive.push(true);
            (Id::new(index, 0), false)
        }
    }

    pub fn free(&mut self, id: Id<T>) -> bool {
        if !self.is_alive(id) {
            return false;
        }
        let idx = id.index as usize;
        self.alive[idx] = false;
        self.generations[idx] = self.generations[idx].wrapping_add(1);
        self.free_list.push(id.index);
        true
    }

    pub fn is_alive(&self, id: Id<T>) -> bool {
        let idx = id.index as usize;
        idx < self.alive.len() && self.alive[idx] && self.generations[idx] == id.generation
    }

    pub fn capacity(&self) -> usize {
        self.alive.len()
    }

    pub fn get_id_at(&self, index: usize) -> Option<Id<T>> {
        if index < self.alive.len() && self.alive[index] {
            Some(Id::new(index as u32, self.generations[index]))
        } else {
            None
        }
    }
}

/// Плотный пул ресурсов на базе поколений айдишниеов
pub struct Arena<T, M = T> {
    alloc: IdAllocator<M>,
    items: Vec<Option<T>>,
}

impl<T, M> Default for Arena<T, M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, M> Arena<T, M> {
    pub fn new() -> Self {
        Self {
            alloc: IdAllocator::new(),
            items: Vec::new(),
        }
    }

    pub fn insert(&mut self, value: T) -> Id<M> {
        let (id, reused) = self.alloc.alloc();
        if reused {
            self.items[id.index()] = Some(value);
        } else {
            self.items.push(Some(value));
        }
        id
    }

    pub fn remove(&mut self, id: Id<M>) -> Option<T> {
        if self.alloc.free(id) {
            self.items[id.index()].take()
        } else {
            None
        }
    }

    pub fn get(&self, id: Id<M>) -> Option<&T> {
        if self.alloc.is_alive(id) {
            self.items[id.index()].as_ref()
        } else {
            None
        }
    }

    pub fn get_mut(&mut self, id: Id<M>) -> Option<&mut T> {
        if self.alloc.is_alive(id) {
            self.items[id.index()].as_mut()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestTag;

    #[test]
    fn allocator_rejects_stale_ids_on_slot_reuse() {
        let mut alloc = IdAllocator::<TestTag>::new();

        let (id1, reused1) = alloc.alloc();
        assert!(!reused1);
        assert!(alloc.is_alive(id1));
        assert_eq!(alloc.get_id_at(0), Some(id1));

        assert!(alloc.free(id1));
        assert!(!alloc.is_alive(id1));
        assert!(!alloc.free(id1)); // Повторное удаление невозможно
        assert_eq!(alloc.get_id_at(0), None);

        let (id2, reused2) = alloc.alloc();
        assert!(reused2);
        assert_eq!(id2.index(), id1.index());
        assert_ne!(id2, id1);
        assert!(alloc.is_alive(id2));
        assert!(!alloc.is_alive(id1)); // Старый айди мёртв даже после переиспользования слота
    }

    #[test]
    fn arena_insert_get_remove_and_reuse() {
        let mut arena = Arena::<String>::new();

        let a = arena.insert("first".to_string());
        let b = arena.insert("second".to_string());

        assert_eq!(arena.get(a).map(String::as_str), Some("first"));
        assert_eq!(arena.get(b).map(String::as_str), Some("second"));

        if let Some(val) = arena.get_mut(a) {
            val.push_str("_edited");
        }
        assert_eq!(arena.get(a).map(String::as_str), Some("first_edited"));

        assert_eq!(arena.remove(a), Some("first_edited".to_string()));
        assert_eq!(arena.get(a), None);
        assert_eq!(arena.remove(a), None);

        let c = arena.insert("reused".to_string());
        assert_eq!(c.index(), a.index());
        assert_eq!(arena.get(c).map(String::as_str), Some("reused"));
        assert_eq!(arena.get(a), None);
    }
}
