//! The export and descriptor-send failure paths, and an incompatible graphics backend.

use super::*;

fn fd_count() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .expect("descriptors")
        .count()
}

#[test]
fn req_core_029_failed_descriptor_send_closes_exported_memory_and_latches_fallback() {
    if std::env::var_os("VGE_TEST_EXPORT_ISOLATED").is_none() {
        let status = Command::new(std::env::current_exe().expect("test program"))
            .args(["--exact", "editor_channel::vulkan_tests::fallback::req_core_029_failed_descriptor_send_closes_exported_memory_and_latches_fallback", "--nocapture", "--test-threads=1"])
            .env("VGE_TEST_EXPORT_ISOLATED","1").status().expect("isolated export test");
        assert!(status.success());
        return;
    }
    check_export_cleanup();
}

fn check_export_cleanup() {
    let Some((device, _)) = gpu() else {
        eprintln!("fallback only: no GPU");
        return;
    };
    let Some(gpu) = super::super::vulkan_frames::gpu_id(&device, true) else {
        eprintln!("fallback only: no Vulkan export");
        return;
    };
    let path = std::path::PathBuf::from("/tmp")
        .join(format!("vge-absent-{}", uuid::Uuid::new_v4().simple()));
    let baseline = fd_count();
    let mut exporter = super::super::vulkan_frames::VulkanSender::new(gpu, path.clone(), "key");
    assert!(
        exporter.make(&device, (64, 32), 1).is_err(),
        "descriptor socket does not exist"
    );
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU finishes");
    assert_eq!(
        fd_count(),
        baseline,
        "exported descriptors close on send failure while game lives"
    );
    let mut sender = ChosenSender::new("key");
    sender.offered(&[StoreKind::Vulkan { gpu, socket: path }, StoreKind::File]);
    for set in 1..=3 {
        assert!(matches!(
            sender
                .make(&device, (64, 32 + set * 16), set)
                .expect("file fallback")
                .store,
            FrameStore::File { .. }
        ));
    }
    eprintln!("shared export attempted; descriptor send failed; file fallback latched");
}

/// A game that draws with another API than Vulkan cannot share memory with the editor. The
/// engine offers no other API on Linux (issue #1268), so the device is of the back end of
/// `wgpu` that draws nothing, which only the tests are built with.
#[test]
fn req_core_029_another_backend_uses_the_file_store() {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = wgpu::Backends::NOOP;
    descriptor.backend_options.noop.enable = true;
    let instance = wgpu::Instance::new(descriptor);
    let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions::default());
    let adapter = pollster::block_on(adapter).expect("the adapter that draws nothing");
    let device = adapter.request_device(&wgpu::DeviceDescriptor::default());
    let (device, _) = pollster::block_on(device).expect("its device");
    assert_eq!(adapter.get_info().backend, wgpu::Backend::Noop);
    // Without this the ids below, which no GPU has, would send a Vulkan device to a file too.
    assert!(super::super::vulkan_frames::gpu_id(&device, true).is_none());
    let mut sender = ChosenSender::new("key");
    sender.offered(&[StoreKind::Vulkan {
        gpu: VulkanGpuId {
            device: [1; 16],
            driver: [2; 16],
        },
        socket: "/tmp/absent-vulkan-socket".into(),
    }]);
    assert!(matches!(
        sender
            .make(&device, (64, 32), 1)
            .expect("file fallback")
            .store,
        FrameStore::File { .. }
    ));
    eprintln!("fallback only: a game on another API");
}

fn vulkan_adapters() -> Vec<wgpu::Adapter> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN))
}

#[test]
fn program_that_clears_software_vulkan_frames() {
    let Ok(variable) = std::env::var(EDITOR_CHANNEL) else {
        return;
    };
    let adapter = vulkan_adapters()
        .into_iter()
        .find(|adapter| adapter.get_info().device_type == wgpu::DeviceType::Cpu)
        .expect("software Vulkan adapter");
    eprintln!("Software game adapter: {:?}", adapter.get_info());
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("software Vulkan device");
    serve_frames(&variable, &device, &queue, true);
}

#[test]
fn req_core_029_software_vulkan_game_beside_hardware_editor_uses_file() {
    let adapters = vulkan_adapters();
    let hardware = adapters
        .iter()
        .find(|adapter| is_hardware(&adapter.get_info()));
    let software = adapters
        .iter()
        .any(|adapter| adapter.get_info().device_type == wgpu::DeviceType::Cpu);
    let Some(hardware) = hardware.filter(|_| software) else {
        eprintln!("not run: separate hardware and software Vulkan adapters unavailable");
        return;
    };
    eprintln!("Hardware editor adapter: {:?}", hardware.get_info());
    let Ok((device, queue)) = pollster::block_on(hardware.request_device(&Default::default()))
    else {
        eprintln!("not run: hardware Vulkan device could not be opened");
        return;
    };
    if super::super::vulkan_frames::gpu_id(&device, false).is_none() {
        eprintln!("not run: hardware editor cannot import Vulkan memory");
        return;
    }
    let mut listener = GameListener::open().expect("listener");
    let mut game = start_game(
        &listener,
        "fallback::program_that_clears_software_vulkan_frames",
    );
    listener.expect_process(game.id());
    let stores = listener.stores(Some(FrameGpu::of(&device)));
    assert!(
        matches!(stores.first(), Some(StoreKind::Vulkan { .. })),
        "hardware sharing offered"
    );
    let mut link = accept(&listener);
    listener.check_hello(&next(&link)).expect("hello");
    link.send(&ToGame::Stores(stores)).expect("stores");
    let ToEditor::Frames(set) = next(&link) else {
        panic!("Frames");
    };
    assert!(
        matches!(set.store, FrameStore::File { .. }),
        "different devices must use files"
    );
    compare_frames(&listener, &mut link, &set, (&device, &queue), false);
    drop(link);
    assert!(game.wait().expect("game exits").success());
    eprintln!("fallback only: software Vulkan game and hardware Vulkan editor, ten frames matched every pixel");
}

fn is_hardware(info: &wgpu::AdapterInfo) -> bool {
    info.backend == wgpu::Backend::Vulkan
        && matches!(
            info.device_type,
            wgpu::DeviceType::DiscreteGpu | wgpu::DeviceType::IntegratedGpu
        )
}
