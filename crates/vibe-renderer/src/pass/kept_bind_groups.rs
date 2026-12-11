//! The bind groups of a pass, made once and kept for as long as what they bind stays the same.

use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupLayout, BindingResource, Buffer, BufferSize, Device,
    Sampler, TextureView,
};

use crate::work::CountedDevice;

/// The bind groups of one pass, kept from frame to frame with what they were made from.
///
/// A pass asks with [`Self::get`] for each of its bind groups in every run, also when it then
/// finds nothing to draw. It gets the one of the run before if that has the same layout and
/// binds the same objects, and a new one otherwise. What a run did not ask for is dropped at
/// its end, so nothing is kept for longer than the pass uses it.
///
/// The key is the objects themselves, not their handles in the graph, which may stand for
/// another texture in the next frame. Two views of one texture are two objects: a pass that
/// binds a view of its own has to keep the view.
pub(crate) struct KeptBindGroups {
    device: Device,
    kept: Vec<Kept>,
    /// Where the next search begins. A pass asks in the same order in every run, so the group
    /// after the last one is nearly always the right one.
    next: usize,
}

/// A bind group and what it was made from.
struct Kept {
    layout: BindGroupLayout,
    bindings: Vec<(u32, Bound)>,
    group: BindGroup,
    /// Whether this run has asked for it.
    asked: bool,
}

/// What a binding of a bind group holds.
enum Bound {
    /// A buffer, with the offset and the size of the part that is bound.
    Buffer(Buffer, u64, Option<BufferSize>),
    Sampler(Sampler),
    View(TextureView),
}

impl Bound {
    /// `None` for a kind of resource that no pass of the renderer binds.
    fn new(resource: &BindingResource<'_>) -> Option<Self> {
        match resource {
            BindingResource::Buffer(part) => {
                Some(Self::Buffer(part.buffer.clone(), part.offset, part.size))
            }
            BindingResource::Sampler(sampler) => Some(Self::Sampler((*sampler).clone())),
            BindingResource::TextureView(view) => Some(Self::View((*view).clone())),
            _ => None,
        }
    }

    fn holds(&self, resource: &BindingResource<'_>) -> bool {
        match (self, resource) {
            (Self::Buffer(buffer, offset, size), BindingResource::Buffer(part)) => {
                (buffer, *offset, *size) == (part.buffer, part.offset, part.size)
            }
            (Self::Sampler(kept), BindingResource::Sampler(sampler)) => kept == *sampler,
            (Self::View(kept), BindingResource::TextureView(view)) => kept == *view,
            _ => false,
        }
    }
}

impl Kept {
    fn is_made_from(&self, desc: &BindGroupDescriptor<'_>) -> bool {
        self.layout == *desc.layout
            && self.bindings.len() == desc.entries.len()
            && self
                .bindings
                .iter()
                .zip(desc.entries)
                .all(|((binding, bound), entry)| {
                    *binding == entry.binding && bound.holds(&entry.resource)
                })
    }
}

impl KeptBindGroups {
    pub(crate) fn new(device: &Device) -> Self {
        Self {
            device: device.clone(),
            kept: Vec::new(),
            next: 0,
        }
    }

    /// The bind group that `desc` describes: a kept one, or a new one that is kept from now on.
    pub(crate) fn get(&mut self, desc: &BindGroupDescriptor<'_>) -> BindGroup {
        let count = self.kept.len();
        let mut order = (0..count).map(|step| (self.next + step) % count);
        let found = order.find(|&index| self.kept[index].is_made_from(desc));
        let index = match found {
            Some(index) => index,
            None => {
                let group = self.device.make_bind_group(desc);
                let bindings = desc.entries.iter();
                let bindings = bindings.map(|e| Some((e.binding, Bound::new(&e.resource)?)));
                let Some(bindings) = bindings.collect() else {
                    return group;
                };
                self.kept.push(Kept {
                    layout: desc.layout.clone(),
                    bindings,
                    group,
                    asked: false,
                });
                count
            }
        };
        self.next = index + 1;
        let kept = &mut self.kept[index];
        kept.asked = true;
        kept.group.clone()
    }

    /// Ends a run of the pass: drops the bind groups that it did not ask for.
    pub(crate) fn end_run(&mut self) {
        self.kept
            .retain_mut(|kept| std::mem::replace(&mut kept.asked, false));
        self.next = 0;
    }
}

#[cfg(test)]
mod tests;
