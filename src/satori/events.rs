use std::collections::VecDeque;
use std::sync::Mutex;

use log::warn;
use tokio::sync::broadcast;

use crate::satori::types::Event;

pub struct EventPublisher {
    tx: broadcast::Sender<Event>,
    recovery: Mutex<VecDeque<Event>>,
    sn: Mutex<u32>,
}

impl EventPublisher {
    pub fn new() -> Self {
        EventPublisher {
            tx: broadcast::channel(100).0,
            recovery: Mutex::new(VecDeque::with_capacity(100)),
            sn: Mutex::new(0),
        }
    }

    pub fn publish(&self, mut event: Event) {
        let mut sn = self.sn.lock().unwrap();
        event.sn = *sn;
        *sn += 1;
        drop(sn);
        let mut recovery = self.recovery.lock().unwrap();
        if recovery.len() >= 100 {
            recovery.pop_front();
        }
        recovery.push_back(event.clone());
        drop(recovery);
        // Send will fail when no clients.
        let _ = self.tx.send(event);
    }

    pub fn recovery_from(&self, sn: u32) -> Vec<Event> {
        let recovery = self.recovery.lock().unwrap();
        recovery
            .iter()
            .filter(|event| event.sn > sn)
            .cloned()
            .collect()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.tx.subscribe()
    }
}
