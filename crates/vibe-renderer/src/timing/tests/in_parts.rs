//! A frame that a pass gives to the queue in parts (REQ-RND-107): when the queue refuses a
//! part, the frame is the error of the graph, also when the queue takes the parts after it.
//!
//! The first part is refused as in the tests of a refused frame: a pass uses a buffer that
//! is destroyed before the part is submitted, and the device lives on.

use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use super::refused::spoil_commands;
use super::*;
use crate::graph::{GraphExecuteError, GraphSubmission};

/// What the passes of the graph share with the test.
#[derive(Default)]
struct Shared {
    /// Whether the first pass spoils the part that it is in.
    spoil: AtomicBool,
    /// The token of the frame that is recorded.
    token: Mutex<Arc<GraphSubmission>>,
    /// The passes in the order in which they ran.
    ran: Mutex<Vec<&'static str>>,
}

impl Shared {
    fn note(&self, pass: &'static str) {
        self.ran.lock().expect("the order").push(pass);
    }
}

/// A graph of a pass that spoils what is recorded while `spoil` is set, a pass that gives
/// the queue what was recorded so far, and a pass of work, which is in the last part.
fn in_parts(device: &Device, shared: &Arc<Shared>) -> GraphExecutor {
    let step = Work::new(device).step(1);
    let mut graph = RenderGraph::new();
    let (owned, of_spoil) = (device.clone(), Arc::clone(shared));
    graph.add_compute_pass(ComputePassBuilder::new("spoil").build(), move |ctx| {
        of_spoil.note("spoil");
        if of_spoil.spoil.load(Ordering::Relaxed) {
            spoil_commands(&owned, ctx.encoder);
        }
    });
    let of_part = Arc::clone(shared);
    graph.add_compute_pass(ComputePassBuilder::new("hand over").build(), move |ctx| {
        of_part.note("hand over");
        let token = Arc::clone(&of_part.token.lock().expect("the token"));
        token.hand_over(ctx.device, ctx.queue, ctx.encoder, "The First Part");
    });
    let of_work = Arc::clone(shared);
    graph.add_compute_pass(ComputePassBuilder::new("work").build(), move |ctx| {
        of_work.note("work");
        step.run(ctx.encoder);
    });
    GraphExecutor::new(graph.compile().expect("the test graph compiles"))
}

struct Stage {
    device: Device,
    queue: Queue,
    executor: GraphExecutor,
    shared: Arc<Shared>,
}

impl Stage {
    fn new(timed: bool) -> Option<Self> {
        let (device, queue) = device(wgpu::Features::empty())?;
        let shared = Arc::new(Shared::default());
        let mut executor = in_parts(&device, &shared);
        executor.timer_mut().set_on(timed);
        Some(Self {
            device,
            queue,
            executor,
            shared,
        })
    }

    /// Runs frame `number`, pass by pass if `each` is set, and gives what the graph answered
    /// and the token of the frame.
    fn frame(&mut self, each: bool, number: u64) -> (bool, Arc<GraphSubmission>) {
        let token = Arc::new(GraphSubmission::default());
        *self.shared.token.lock().expect("the token") = Arc::clone(&token);
        self.shared.ran.lock().expect("the order").clear();
        let (textures, buffers) = (HashMap::new(), HashMap::new());
        let mut imports = GraphImports::new(&textures, &buffers);
        imports.submitted = Some(&token);
        self.executor.timer_mut().begin_frame(number);
        let (device, queue) = (&self.device, &self.queue);
        let answer = if each {
            let measured = self.executor.measure_with_imports(device, queue, &imports);
            measured.map(|_| ())
        } else {
            self.executor.execute_with_imports(device, queue, &imports)
        };
        let ran = self.shared.ran.lock().expect("the order").clone();
        assert_eq!(ran, ["spoil", "hand over", "work"]);
        match answer {
            Ok(()) => (true, token),
            Err(GraphExecuteError::SubmissionRefused) => (false, token),
            Err(other) => panic!("the graph answered {other}"),
        }
    }
}

// REQ-RND-107, criteria 1 to 3
#[test]
fn req_rnd_107_a_frame_whose_first_part_is_refused_is_an_error_of_the_graph() {
    for (timed, each) in [(false, false), (true, false), (false, true)] {
        let way = format!("timer {timed}, pass by pass {each}");
        let Some(mut stage) = Stage::new(timed) else {
            return;
        };
        let (taken, token) = stage.frame(each, 0);
        assert!(taken && token.accepted(), "{way}: a frame in two parts");
        assert_eq!(stage.executor.frame_index(), 1, "{way}");

        // The first part is refused. The queue takes the last part, with the pass of work.
        let scope = stage.device.push_error_scope(wgpu::ErrorFilter::Validation);
        stage.shared.spoil.store(true, Ordering::Relaxed);
        let (taken, token) = stage.frame(each, 1);
        stage.shared.spoil.store(false, Ordering::Relaxed);
        let error = pollster::block_on(scope.pop());
        assert!(error.is_some(), "{way}: the library refused the first part");
        assert!(!taken, "{way}: the frame is the error of the graph");
        assert!(token.refused() && !token.accepted(), "{way}: its token");
        assert_eq!(stage.executor.frame_index(), 1, "{way}: not counted");

        // The device lives on, and the timer has no report of the refused frame.
        for number in 2..2 + 2 * FRAMES_IN_FLIGHT as u64 {
            let (taken, token) = stage.frame(each, number);
            assert!(taken && token.accepted(), "{way}: frame {number}");
            wait(&stage.device);
            let last = stage.executor.timer().last().map(|times| times.frame);
            assert_ne!(last, Some(1), "{way}: a report of the refused frame");
        }
        let counted = 1 + 2 * FRAMES_IN_FLIGHT as u64;
        assert_eq!(stage.executor.frame_index(), counted, "{way}");
    }
}
