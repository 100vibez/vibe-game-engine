//! The records of the nodes of passes, kept beside the slots in which the frame keeps them.
//!
//! A node is made in the first frame of its pass and kept across frames that are put together
//! again (`KeptNode`); the features hold the slot, and some reach into it. Its record is kept
//! here, by the address of the slot, rather than in the slot, so that nothing else changes.
//! Each node is made through [`made`], which writes its record, so a slot whose address was
//! that of a dropped one never finds the old record.

use std::any::Any;
use std::sync::{Arc, Mutex, Weak};

use wgpu::Device;

use super::{live, Record};
use crate::KeptNode;

/// A slot, which the record must not keep alive.
type Slot = Weak<dyn Any + Send + Sync>;

static RECORDS: Mutex<Vec<(usize, Slot, Record)>> = Mutex::new(Vec::new());

fn key<N>(slot: &KeptNode<N>) -> usize {
    Arc::as_ptr(slot).cast::<()>() as usize
}

/// See [`super::made_node`].
pub(super) fn made<N: Send + 'static>(
    device: &Device,
    what: &str,
    slot: &KeptNode<N>,
    make: impl Fn() -> N,
) -> N {
    let (node, record) = live::made(device, what, make);
    if live::folder().is_some() {
        let mut records = RECORDS.lock().expect("shader records lock poisoned");
        records.retain(|(_, kept, _)| kept.strong_count() > 0);
        keep(&mut records, slot, record);
    }
    node
}

/// See [`super::remade_node`].
pub(super) fn remade<N: Send + 'static>(
    device: &Device,
    what: &str,
    slot: &KeptNode<N>,
    make: impl Fn() -> N,
) -> Option<N> {
    live::folder()?;
    let key = key(slot);
    let mut record = {
        let mut records = RECORDS.lock().expect("shader records lock poisoned");
        let at = records.iter().position(|(kept, _, _)| *kept == key)?;
        records.swap_remove(at).2
    };
    let node = live::remade(device, what, &mut record, make);
    let mut records = RECORDS.lock().expect("shader records lock poisoned");
    keep(&mut records, slot, record);
    node
}

fn keep<N: Send + 'static>(
    records: &mut Vec<(usize, Slot, Record)>,
    slot: &KeptNode<N>,
    record: Record,
) {
    let key = key(slot);
    records.retain(|(kept, _, _)| *kept != key);
    let weak: Slot = Arc::downgrade(slot) as Slot;
    records.push((key, weak, record));
}
