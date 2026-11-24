use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

pub trait Event: Clone + Send + Sync + 'static {}
impl<T: Clone + Send + Sync + 'static> Event for T {}

const CAPACITY: usize = 1024;

type Topics = HashMap<TypeId, Box<dyn Any + Send>>;

/// Typed in-process event bus. The event type is the topic, so `core` does not
/// need to know the events that feature crates define.
#[derive(Clone, Default)]
pub struct EventBus {
    topics: Arc<Mutex<Topics>>,
}

impl EventBus {
    pub fn new() -> Self {
        Self::default()
    }

    fn sender<E: Event>(&self) -> broadcast::Sender<E> {
        let mut topics = self.topics.lock().expect("bus poisoned");
        topics
            .entry(TypeId::of::<E>())
            .or_insert_with(|| Box::new(broadcast::channel::<E>(CAPACITY).0))
            .downcast_ref::<broadcast::Sender<E>>()
            .expect("topic type")
            .clone()
    }

    /// Publishing without subscribers is fine: modules can be disabled.
    pub fn publish<E: Event>(&self, event: E) {
        let _ = self.sender::<E>().send(event);
    }

    pub fn subscribe<E: Event>(&self) -> broadcast::Receiver<E> {
        self.sender::<E>().subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct A(u8);
    #[derive(Clone, Debug, PartialEq)]
    struct B(u8);

    #[tokio::test]
    async fn delivers_by_type_to_every_subscriber() {
        let bus = EventBus::new();
        let mut a1 = bus.subscribe::<A>();
        let mut a2 = bus.subscribe::<A>();
        let mut b = bus.subscribe::<B>();
        bus.publish(A(1));
        bus.publish(B(2));
        assert_eq!(a1.recv().await.unwrap(), A(1));
        assert_eq!(a2.recv().await.unwrap(), A(1));
        assert_eq!(b.recv().await.unwrap(), B(2));
    }

    #[test]
    fn publish_without_subscribers_is_ok() {
        EventBus::new().publish(A(1));
    }
}
