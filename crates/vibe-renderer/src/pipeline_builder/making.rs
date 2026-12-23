//! What the passes of a frame still have to make before they can draw it (ADR-0172).
//!
//! A pass makes its shaders and pipelines the first time it runs, and some of them only for
//! what a scene has, such as thin glass. The frame that runs it waits for them. Whoever puts
//! the frame together can ask first ([`PassMakers::unmade`]) and make them on another thread.
//! The answer comes from the passes themselves, and the pass makes what is missing in the same
//! way when nobody did, so the two never differ.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use wgpu::{Device, Queue};

use super::frame::KeptNode;
use crate::pass::PassResources;
use crate::shader_files;

/// What a pass is made with.
#[derive(Clone, Copy)]
pub struct PassGpu<'a> {
    /// The device that makes its pipelines, textures and buffers.
    pub device: &'a Device,
    /// The queue that fills them.
    pub queue: &'a Queue,
}

/// Something that a pass needs for a frame and that is not made yet.
pub struct Unmade {
    name: String,
    make: Box<dyn FnOnce(PassGpu<'_>) + Send>,
}

impl Unmade {
    /// `make` makes what is missing and keeps it where the pass finds it. It may run on
    /// another thread, while the pass does not run.
    #[must_use]
    pub fn new(name: impl Into<String>, make: impl FnOnce(PassGpu<'_>) + Send + 'static) -> Self {
        Self {
            name: name.into(),
            make: Box::new(make),
        }
    }

    /// The pass, or the part of the scene that it is for.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Makes it. This takes as long as the driver needs for its shaders.
    pub fn make(self, gpu: PassGpu<'_>) {
        (self.make)(gpu);
    }
}

impl std::fmt::Debug for Unmade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Unmade").field(&self.name).finish()
    }
}

/// What a pass needs for a frame of these resources and does not have.
type Lack = Box<dyn Fn(&PassResources) -> Option<Unmade> + Send + Sync>;

/// The passes of a frame, which know what they still have to make.
#[derive(Default)]
pub struct PassMakers {
    passes: Vec<Lack>,
    /// Another frame takes the place of this one: what is made for it now is thrown away.
    retired: Arc<AtomicBool>,
}

impl PassMakers {
    /// What the passes would make if they drew a frame of `resources` now. Empty when that
    /// frame makes no shader and no pipeline of a pass.
    #[must_use]
    pub fn unmade(&self, resources: &PassResources) -> Vec<Unmade> {
        let unmade = self.passes.iter().filter_map(|lack| lack(resources));
        unmade.map(|part| self.unless_retired(part)).collect()
    }

    /// `part`, made only while no other frame has taken the place of this one.
    fn unless_retired(&self, part: Unmade) -> Unmade {
        let retired = Arc::clone(&self.retired);
        Unmade::new(part.name.clone(), move |gpu| {
            if !retired.load(Ordering::Acquire) {
                part.make(gpu);
            }
        })
    }

    /// Says that the frame is put together anew. Call it before that: a pass that is still
    /// made for the old settings must not turn up in the new frame, which has told the passes
    /// that are there of its settings.
    pub fn retire(&self) {
        self.retired.store(true, Ordering::Release);
    }

    /// Adds the pass `name`: its node, made by `init`, and what the node needs for a frame
    /// beyond that. Returns `init`, for the pass itself.
    pub(super) fn add<N, F>(
        &mut self,
        name: &str,
        node: &KeptNode<N>,
        init: F,
        more: fn(&N, &PassResources) -> Option<Unmade>,
    ) -> Arc<F>
    where
        N: Send + 'static,
        F: Fn(PassGpu<'_>) -> N + Send + Sync + 'static,
    {
        let init = Arc::new(init);
        let parts = Making {
            name: name.to_owned(),
            node: Arc::clone(node),
            init: Arc::clone(&init),
            retired: Arc::clone(&self.retired),
        };
        self.passes.push(Box::new(move |resources| {
            if let Some(node) = &*parts.node.lock().expect("graph pass lock poisoned") {
                return more(node, resources);
            }
            let parts = parts.clone();
            Some(Unmade::new(parts.name.clone(), move |gpu| parts.make(gpu)))
        }));
        init
    }
}

/// What makes the node of one pass.
struct Making<N, F> {
    name: String,
    node: KeptNode<N>,
    init: Arc<F>,
    retired: Arc<AtomicBool>,
}

impl<N, F> Clone for Making<N, F> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            node: Arc::clone(&self.node),
            init: Arc::clone(&self.init),
            retired: Arc::clone(&self.retired),
        }
    }
}

impl<N: Send + 'static, F: Fn(PassGpu<'_>) -> N> Making<N, F> {
    fn make(&self, gpu: PassGpu<'_>) {
        // Not under the lock: a frame that looks at the pass does not wait for it.
        let init = || (self.init)(gpu);
        let made = shader_files::made_node(gpu.device, &self.name, &self.node, init);
        let mut kept = self.node.lock().expect("graph pass lock poisoned");
        // Under the lock: the new frame tells the passes of its settings under it too.
        if !self.retired.load(Ordering::Acquire) {
            kept.get_or_insert(made);
        }
    }
}

impl std::fmt::Debug for PassMakers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PassMakers")
            .field("passes", &self.passes.len())
            .finish()
    }
}
