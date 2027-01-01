# Ignored tests and documentation examples

This page records why each test that `cargo test` skips does not run by default: what it needs, how to run it and where the decision came from. The policy is in [CONTRIBUTING.md, section 7.8](../../CONTRIBUTING.md#78-ignored-tests).

`python3 scripts/ignored_tests.py` checks this page against the code. CI runs it for every pull request, in the job "Requirements and book":

- every `#[ignore]` and `#[cfg_attr(miri, ignore)]` gives a reason and is listed here, also when the attribute spans several lines;
- every documentation example marked `ignore` is listed, under its heading or item;
- no entry names a test that runs by default, and every row has its cells.

To find a decision, use the tool:

- From a test name, a source file or a line of a test log: `python3 scripts/ignored_tests.py --find '<text>'`.
- For every ignored entry of a saved log: `python3 scripts/ignored_tests.py --log <file>`.

At `60d98aad` the two Linux runs (`cargo test` and `cargo test --workspace --all-features`) each reported 135 ignored entries:

- 33 tests with `#[ignore]` (the first part of this page);
- 102 documentation examples marked `ignore` (the last part).

The runs are the same set, because the root of the workspace has no package of its own. Both runs had a display. Without one, the six window tests of the editor are ignored as well (the second part).

Pull requests after that commit added and removed entries, so the page lists more tests than those runs reported. The page is checked against the code, not against these numbers.

## Ignored tests

A test is ignored when it is a measurement, a tool, or needs something that a test run does not have. **A passed run of one of these is not a check.** Most of them only print numbers. Read the numbers against the notes of the requirement that asked for them.

Each row gives the command that runs the test alone. It is the one written in the test's source or requirement, with the test's name as the filter.

"Added" is the pull request whose commit last wrote the `#[ignore]` line (`git blame`). None of them has a decision record of its own: the reason is the one in the attribute and in that pull request. Where the attribute was moved or reworded later, the first decision is in the history of the line (`git log -L`).

### `measure-cpu`: measurements of processor time

- **Why:** they measure and print times, for the notes of a requirement or of an issue. The times depend on the machine, so they cannot be a limit in a check.
- **Needs:** a release build (`[profile.release]` has `lto = true`) and a quiet machine, except as noted below.
- **Exceptions:**
  - The four measurements of `vibe-audio` run with `--test-threads 1`. `processor_time_of_computing_a_step_on_the_game_thread` prints the time to compute one step of each shipped surface (REQ-AUDIO-024, ADR-0162).
  - `time_of_the_steps` prints the time of each of the four steps that make the tile of the film grain (ADR-0180). Its source gives no command; the row follows its reason, "in a release build".
  - `tile_collider_cost` and `measure_req_phys_022_the_cost_of_the_ground_under_a_character` have no `--release` in their instructions; the rows give them as written.
  - `req_asset_012` writes 32 files of 1 MiB and their pack under `CARGO_TARGET_TMPDIR/asset_012_time`, and removes them at the end.
  - `req_scene_030` writes its scenes under `CARGO_TARGET_TMPDIR`.
  - `req_asset_014` reads the folder that `VIBE_VMETA_FOLDER` names, three times, and measures nothing without it. A folder that is not there is made first, with 10,000 `.vmeta` files, and stays. For a first reading the folder has to be on a file system that is mounted anew before the run (ADR-0189, the amendment on the first reading).
  - `req_scene_039` takes about a minute, as its reason says.
- **Asserts:**
  - `req_core_004` fails when the time grows more than 12 times for 5 times the children, which depends on the load of the machine.
  - `req_asset_012` checks which builds write the pack and how many files each keeps.
  - `req_scene_033`, `req_scene_030` and `req_scene_039` check counts or results as well.

  These checks run only when the measurement runs.
- **Decision:** the pull request in the table, and the notes of the requirement in the test's name.
- **Revisit:** when the code measured changes, or when the requirement's notes are measured again.

| Test | Source | Command | Added |
|---|---|---|---|
| `processor_time_of_a_voice_on_the_device_thread` | `crates/vibe-audio/src/cost.rs` | `cargo test -p vibe-audio --release --lib processor_time_of_a_voice_on_the_device_thread -- --ignored --nocapture --test-threads 1` | #1043 |
| `processor_time_of_computing_a_step_on_the_game_thread` | `crates/vibe-audio/src/cost.rs` | `cargo test -p vibe-audio --release --lib processor_time_of_computing_a_step_on_the_game_thread -- --ignored --nocapture --test-threads 1` | #1225 |
| `processor_time_of_computed_voices` | `crates/vibe-audio/tests/computed_sounds.rs` | `cargo test -p vibe-audio --release --test computed_sounds processor_time_of_computed_voices -- --ignored --nocapture --test-threads 1` | #986 |
| `processor_time_of_an_impact` | `crates/vibe-audio/tests/impacts.rs` | `cargo test -p vibe-audio --release --test impacts processor_time_of_an_impact -- --ignored --nocapture --test-threads 1` | #1002 |
| `req_core_004_time_for_many_children_of_one_parent` | `crates/vibe-ecs/tests/many_children.rs` | `cargo test --release -p vibe-ecs --test many_children req_core_004_time_for_many_children_of_one_parent -- --ignored --nocapture` | #885 |
| `req_scene_033_time_of_the_boxes_of_a_large_scene` | `crates/vibe-scene/tests/entity_boxes_time.rs` | `cargo test --release -p vibe-scene --test entity_boxes_time req_scene_033_time_of_the_boxes_of_a_large_scene -- --ignored --nocapture` | #548 |
| `req_asset_012_time_of_a_build_over_the_pack_of_an_earlier_build` | `crates/vibe-assets/tests/pack_build_again.rs` | `cargo test --release -p vibe-assets --test pack_build_again req_asset_012_time_of_a_build_over_the_pack_of_an_earlier_build -- --ignored --nocapture` | #539 |
| `req_asset_014_time_of_reading_the_identities_under_a_folder` | `crates/vibe-assets/tests/identities_time.rs` | `VIBE_VMETA_FOLDER=<folder> cargo test --release -p vibe-assets --test identities_time req_asset_014_time_of_reading_the_identities_under_a_folder -- --ignored --nocapture` | #1562 |
| `req_scene_028_time_to_load_a_scene_both_ways` | `crates/vibe-engine/tests/runtime_spawn.rs` | `cargo test --release -p vibe-engine --test runtime_spawn req_scene_028_time_to_load_a_scene_both_ways -- --ignored --nocapture` | #486 |
| `req_scene_030_time_of_a_build_that_keeps_its_scene` | `crates/vibe-engine/tests/scene_build_kept.rs` | `cargo test --release -p vibe-engine --test scene_build_kept req_scene_030_time_of_a_build_that_keeps_its_scene -- --ignored --nocapture` | #531 |
| `req_scene_039_measurement_a_load_point_crosses_a_world` | `crates/vibe-engine/tests/world_crossing.rs` | `cargo test --release -p vibe-engine --test world_crossing req_scene_039_measurement_a_load_point_crosses_a_world -- --ignored --nocapture` | #597 |
| `time_of_ten_thousand_playing_sprites` | `crates/vibe-engine/tests/sprite_animation.rs` | `cargo test --release -p vibe-engine --all-features --test sprite_animation time_of_ten_thousand_playing_sprites -- --ignored --nocapture` | #690 |
| `req_demo_005_no_frame_of_a_change_takes_longer_than_a_thirtieth_of_a_second` | `demo/game/tests/frame_limit.rs` | `cargo test --release -p vibe-demo --test frame_limit -- --ignored --nocapture` | #1234 |
| `tile_collider_cost` | `crates/vibe-engine/src/tile_colliders/tests/cost.rs` | `cargo test -p vibe-engine --features physics-2d --lib tile_collider_cost -- --ignored --nocapture` | #884 |
| `measure_req_phys_022_the_cost_of_the_ground_under_a_character` | `crates/vibe-physics/tests/character_ground_cost.rs` | `cargo test -p vibe-physics --test character_ground_cost measure_req_phys_022_the_cost_of_the_ground_under_a_character -- --ignored --nocapture` | #1411 |
| `time_of_the_steps` | `crates/vibe-renderer/src/film/tile.rs` | `cargo test -p vibe-renderer --release --lib time_of_the_steps -- --ignored --nocapture` | #1352 |

### Drives on Fern Weir

- **Why:** they drive the whole road of Fern Weir, or hold the car into its walls and its rock. The pack of that road is not in the repository, so GitHub has never run them. Before this they returned at once without it and counted as passed.
- **Needs:** the folder of the pack in `COPPER_ROUTE`.
- **Asserts:** the limits of each drive. With the pack they are checks.
- **Decision:** the pull request in the table.
- **Known:** on 1 January 2027 seven of them pass. `every_view_keeps_its_limits_in_the_scrapes` fails in the view Far and high, at the slate at 163 m (see the comment in #1589).
- **Revisit:** when a small pack for tests is in the repository.

| Test | Source | Command | Added |
|---|---|---|---|
| `the_car_stands_at_the_start_of_the_route_in_its_lane` | `examples/copper-cut/tests/route_drive.rs` | `COPPER_ROUTE=<pack> cargo test -p copper-cut --test route_drive the_car_stands_at_the_start_of_the_route_in_its_lane -- --ignored --nocapture` | #1654 |
| `the_car_drives_the_route_from_the_start_to_the_end_in_its_lane` | `examples/copper-cut/tests/route_drive.rs` | `COPPER_ROUTE=<pack> cargo test -p copper-cut --test route_drive the_car_drives_the_route_from_the_start_to_the_end_in_its_lane -- --ignored --nocapture` | #1654 |
| `driven_off_the_road_to_either_side_the_car_stays_in_the_world` | `examples/copper-cut/tests/route_drive.rs` | `COPPER_ROUTE=<pack> cargo test -p copper-cut --test route_drive driven_off_the_road_to_either_side_the_car_stays_in_the_world -- --ignored --nocapture` | #1654 |
| `the_barrier_at_the_end_of_the_drive_is_not_passed` | `examples/copper-cut/tests/route_drive.rs` | `COPPER_ROUTE=<pack> cargo test -p copper-cut --test route_drive the_barrier_at_the_end_of_the_drive_is_not_passed -- --ignored --nocapture` | #1654 |
| `every_view_keeps_its_limits_on_the_whole_route` | `examples/copper-cut/tests/views.rs` | `COPPER_ROUTE=<pack> cargo test -p copper-cut --test views every_view_keeps_its_limits_on_the_whole_route -- --ignored --nocapture` | #1654 |
| `every_view_keeps_its_limits_in_the_scrapes` | `examples/copper-cut/tests/views.rs` | `COPPER_ROUTE=<pack> cargo test -p copper-cut --test views every_view_keeps_its_limits_in_the_scrapes -- --ignored --nocapture` | #1654 |
| `the_wheel_held_into_a_wall_of_the_pack_does_not_stop_the_car_at_a_joint` | `examples/copper-cut/tests/joints.rs` | `COPPER_ROUTE=<pack> cargo test -p copper-cut --test joints the_wheel_held_into_a_wall_of_the_pack_does_not_stop_the_car_at_a_joint -- --ignored --nocapture` | #1654 |
| `a_car_held_into_the_rock_stays_on_its_wheels` | `examples/copper-cut/tests/stones.rs` | `COPPER_ROUTE=<pack> cargo test -p copper-cut --test stones a_car_held_into_the_rock_stays_on_its_wheels -- --ignored --nocapture` | #1654 |

### Retained lamp shadow maps

- **Why:** compares frame times before and after retention.
- **Needs:** a quiet GPU with timestamps and `VIBE_MOVERS=0`, `1` and `512` on both revisions. For the 1440p neighbour comparison, alternate `VIBE_NEIGHBOUR=absent`, `unshadowed` and `shadowed`.
- **Decision:** #1293, REQ-RND-092.
- **Revisit:** when face invalidation or drawing changes.

| Test | Source | Command | Added |
|---|---|---|---|
| `measure_req_rnd_092_lamp_map_cost` | `crates/vibe-engine/tests/render_features/lamp_map_cost.rs` | `cargo test -p vibe-engine --test render_features measure_req_rnd_092_lamp_map_cost -- --ignored --nocapture` | #1293 |
| `measure_req_rnd_092_still_neighbour` | `crates/vibe-engine/tests/render_features/neighbour_lamp_cost.rs` | `cargo test -p vibe-engine --test render_features measure_req_rnd_092_still_neighbour -- --ignored --nocapture` | #1293 |
| `measure_req_rnd_093_harbour` | `crates/vibe-engine/tests/render_features/level_water.rs` | `VIBE_WATER=off cargo test -p vibe-engine --test render_features measure_req_rnd_093_harbour -- --ignored --nocapture`, then repeat with `VIBE_WATER=on` on a quiet GPU | #1323 |

### Sized-lamp ray shadow comparisons

- **Why:** the quality comparison writes images and per-frame errors against many-sample references; the timing comparison measures 60 Hz frame costs and depends on the GPU and its clocks.
- **Needs:** a checked ray-query device, GPU timing support for the paced test, a quiet machine for timing, and `VIBE_RAY_SHADOW_EVIDENCE` naming a directory on disk for quality images. The real-bowl test also needs `VIBE_RAY_BOWL_MODEL` naming the external shadow GLB.
- **Decision:** #1260, REQ-RND-027, PR2.
- **Revisit:** when the sampling, filtering or ray shadow pass changes.

| Test | Source | Command | Added |
|---|---|---|---|
| `measure_req_rnd_027_sized_lamp_filter_quality` | `crates/vibe-engine/src/render/state/shadow_tests/compare.rs` | `cargo test -p vibe-engine --lib measure_req_rnd_027_sized_lamp_filter_quality -- --ignored --nocapture --test-threads 1` | #1260 |
| `measure_req_rnd_027_sized_lamp_paced` | `crates/vibe-engine/src/render/state/shadow_tests/timing.rs` | `cargo test -p vibe-engine --lib measure_req_rnd_027_sized_lamp_paced -- --ignored --nocapture --test-threads 1` | #1260 |
| `measure_req_rnd_027_real_bowl_shadow` | `crates/vibe-engine/src/render/state/shadow_tests/cup.rs` | `cargo test -p vibe-engine --lib measure_req_rnd_027_real_bowl_shadow -- --ignored --nocapture --test-threads 1` | #1260 |

### Ray cache while meshes change

- **Why:** it prints paced CPU and GPU times of frames at 60 Hz and 1920×1080 while the cache of ray geometry works: meshes that it knows stay or change their list, with ray shadows on and off, and 1,000 new meshes arrive one after the other. The times depend on the GPU and its clocks.
- **Needs:** a device with hardware ray queries and GPU timestamps, and a quiet machine. Without them the test panics ("timing needs ray hardware", "GPU timestamp"). `VIBE_RAY_CACHE_BLOCK` runs one block: `static`, `churn`, `static-off`, `churn-off` or `stream`; unset, all five run. The source gives no command; the row follows the other measurements of REQ-RND-027.
- **Asserts:** an edit of the list of known meshes builds no acceleration structure, copies no geometry and packs no coverage, and the meshes that arrived are released with their raster models. These checks run only when the measurement runs.
- **Decision:** #1291, REQ-RND-027.
- **Revisit:** when the cache of ray geometry or the admission of meshes changes.

| Test | Source | Command | Added |
|---|---|---|---|
| `measure_req_rnd_027_ray_cache_churn` | `crates/vibe-engine/src/render/state/shadow_tests/churn/timing.rs` | `cargo test -p vibe-engine --lib measure_req_rnd_027_ray_cache_churn -- --ignored --nocapture --test-threads 1` | #1291 |

### `measure-gpu`: measurements of the time of passes on the GPU

- **Why:** they print CPU and GPU times of the sprite passes for the notes of the sprite work, and of the pass that measures the light probes for criterion 8 of REQ-RND-102. They set no limit.
- **Needs:**
  - a GPU;
  - all features;
  - a release build, except for `time_of_layers_that_follow_the_camera`, whose instructions have no `--release`.

  `time_of_many_bullets` is run as criterion 5 of REQ-RND-067 gives it, with two `CARGO_PROFILE_RELEASE_*` variables. The comment of the test gives it without them. `time_of_hollow_bullets_with_temporal_smoothing` is run "as `time_of_many_bullets` is run"; its row gives the command of that comment.

  Without a GPU adapter, `gpu_driver::open` (`tests/gpu_driver/mod.rs`) prints "skipped" and makes no renderer. `require_gpu!` then returns early and the test passes. With `VIBE_REQUIRE_GPU=1`, `gpu_driver::open` panics instead.
- **Asserts:** none in these tests.
- **Decision:** the pull request in the table.
- **Revisit:** when these passes change.

| Test | Source | Command | Added |
|---|---|---|---|
| `time_of_ten_thousand_moving_sprites` | `crates/vibe-engine/tests/render_features/sprites/cost.rs` | `cargo test --release -p vibe-engine --all-features --test render_features time_of_ten_thousand_moving_sprites -- --ignored --nocapture` | #684 |
| `time_of_facing_trees` | `crates/vibe-engine/tests/render_features/sprites/facing_cost.rs` | `cargo test --release -p vibe-engine --all-features --test render_features time_of_facing_trees -- --ignored --nocapture` | #879 |
| `time_of_many_bullets` | `crates/vibe-engine/tests/render_features/sprites/many.rs` | `CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo test --release -p vibe-engine --all-features --test render_features -- --ignored --nocapture many_bullets` | #874 |
| `time_of_hollow_bullets_with_temporal_smoothing` | `crates/vibe-engine/tests/render_features/sprites/many.rs` | `cargo test --release -p vibe-engine --all-features --test render_features -- --ignored --nocapture hollow_bullets` | #917 |
| `time_of_layers_that_follow_the_camera` | `crates/vibe-engine/tests/render_features/sprites/parallax_cost.rs` | `cargo test -p vibe-engine --all-features --test render_features -- --ignored --nocapture layers_that_follow` | #888 |
| `time_of_a_large_map` | `crates/vibe-engine/tests/render_features/sprites/tile_cost.rs` | `cargo test --release -p vibe-engine --all-features --test render_features -- --ignored --nocapture large_map` | #813 |
| `time_of_measuring_with_glowing_bodies` | `crates/vibe-engine/tests/render_features/glowing_cost.rs` | `cargo test --release -p vibe-engine --all-features --test render_features time_of_measuring_with_glowing_bodies -- --ignored --nocapture` | #1414 |

### `measure-glow-beside`: the glow beside the picture

- **Why:** it measures what the border around the picture costs bloom at 2560×1440, for criterion 7 of REQ-RND-106: without a lamp beside the edge, with 30, with 1,000 bodies that may hide one lamp, and with 1,000 and 10,000 lamps, each at one depth and at seven, where they are before each other. The second test does the same for criterion 5 of REQ-RND-111: sprites, a pane over the whole picture and the sun. The times depend on the GPU and its clocks: with 10,000 lamps an RTX 2080 SUPER is a fifth slower while the processor is busy.
- **Needs:** a GPU with timestamps, all features, and a quiet machine. It measures the GPU alone, so a release build is not needed. Without a GPU the test passes and prints "skipped"; with `VIBE_REQUIRE_GPU=1` it panics.
- **Asserts:** the limits of these criteria, which are those of an RTX 2080 SUPER. It fails when the GPU gives no times. On another GPU the test prints its times and may fail.
- **Decision:** ADR-0187, REQ-RND-106, ADR-0193, REQ-RND-111.
- **Revisit:** when bloom or the small picture beside it changes.

| Test | Source | Command | Added |
|---|---|---|---|
| `time_of_the_glow_beside_the_picture` | `crates/vibe-engine/tests/render_features/glow_at_the_edge/cost.rs` | `cargo test -p vibe-engine --all-features --test render_features time_of_the_glow_beside_the_picture -- --ignored --nocapture` | #1445 |
| `time_of_the_glow_of_what_is_seen_through_beside_the_picture` | `crates/vibe-engine/tests/render_features/glow_at_the_edge/cost.rs` | `cargo test -p vibe-engine --all-features --test render_features time_of_the_glow_of_what_is_seen_through -- --ignored --nocapture` | #1442 |
| `time_of_the_frame_with_the_first_lamp` | `crates/vibe-engine/tests/render_features/glow_at_the_edge/kept.rs` | `cargo test -p vibe-engine --all-features --test render_features time_of_the_frame_with_the_first_lamp -- --ignored --nocapture` | #1459 |

### `measure-surface-looks`: the time of a look on every pixel

- **Why:** it measures what a look on every pixel costs the G-buffer and the light of the surfaces at 2560×1440, for criterion 9 of REQ-RND-144: without a look in the scene, with a look that the wall does not name, and with the look on the wall, under the sun alone and with eight lamps that each reach every pixel. The times depend on the GPU and its clocks.
- **Needs:** a GPU with timestamps, all features, and a quiet machine. It measures the GPU alone, so a release build is not needed. Without a GPU the test passes and prints "skipped"; with `VIBE_REQUIRE_GPU=1` it panics.
- **Asserts:** the limits of the criterion under the sun alone, which are those of an RTX 2080 SUPER. It fails when the GPU gives no times. On another GPU the test prints its times and may fail.
- **Decision:** ADR-0218, REQ-RND-144.
- **Revisit:** when the shader of surfaces or the looks change.

| Test | Source | Command | Added |
|---|---|---|---|
| `time_of_a_look_on_every_pixel` | `crates/vibe-engine/tests/render_features/surface_looks/cost.rs` | `cargo test -p vibe-engine --all-features --test render_features time_of_a_look_on_every_pixel -- --ignored --nocapture` | #1606 |

### `measure-clear-coat`: the time of a clear coat on every pixel

- **Why:** it measures what a clear coat on every pixel adds to the passes of a frame together at 1920×1080, for criterion 9 of REQ-RND-152: without a coat, with the coat of the lowest level and with all of it, under the sun alone and with eight lamps that each reach every pixel. The times depend on the GPU and its clocks.
- **Needs:** a GPU with timestamps, all features, and a quiet machine. It measures the GPU alone, so a release build is not needed. Without a GPU the test passes and prints "skipped"; with `VIBE_REQUIRE_GPU=1` it panics.
- **Asserts:** the limit of the criterion under the sun alone, which is that of an Apple M5. It fails when the GPU gives no times. On another GPU the test prints its times and may fail.
- **Decision:** ADR-0223, REQ-RND-152.
- **Revisit:** when the shader of surfaces, the reflections on the screen or the clear coat change.

| Test | Source | Command | Added |
|---|---|---|---|
| `time_of_a_clear_coat_on_every_pixel` | `crates/vibe-engine/tests/render_features/clear_coat/cost.rs` | `cargo test -p vibe-engine --all-features --test render_features time_of_a_clear_coat_on_every_pixel -- --ignored --nocapture` | #1515 |

### `measure-rounding`: what the rounding to the display leaves with film grain

- **Why:** it prints what is left of the rounding on a dark wall with film grain when the picture is rounded once after the grain, as the engine does, and for the two forms that round twice and were not taken. The numbers are those of the amendment of ADR-0188 of 2026-12-26. The forms that round twice read a picture of 8 bits through a filter, and what that leaves differs from driver to driver, so the numbers cannot be a limit.
- **Needs:** a GPU. Without one the test passes and draws nothing.
- **Asserts:** none.
- **Decision:** ADR-0188, the amendment of 2026-12-26; REQ-RND-108, criterion 8.
- **Revisit:** when the pass that writes the display or the picture between it and tone mapping changes.

| Test | Source | Command | Added |
|---|---|---|---|
| `left_of_the_rounding_with_grain_in_three_ways` | `crates/vibe-renderer/src/rounding/tests/last_pass.rs` | `cargo test -p vibe-renderer --all-features --lib left_of_the_rounding_with_grain_in_three_ways -- --ignored --nocapture` | #1560 |

### `measure-memory`: the memory of a large world

- **Why:** they print the memory in use for REQ-SCENE-041. The test program has an allocator that counts for the whole program, so its tests run one at a time (`world_memory/main.rs`).
- **Needs:**
  - the command at the top of `world_memory/measure.rs`, which has no `--release`;
  - memory: the notes at the top of that file give 0.82 GB in use at the most for 100 000 entities and 8.1 GB for 1 000 000. The second needs **more than 8 GB**.

  They write a text scene, a pack and its index under `CARGO_TARGET_TMPDIR/world_memory`, and remove them when the test ends (`measure.rs`, `plots.rs`).
- **Asserts:** none.
- **Decision:** #637, and the notes of REQ-SCENE-041.
- **Revisit:** when the loading of worlds or the layout of entities changes.

| Test | Source | Command | Added |
|---|---|---|---|
| `req_scene_041_measurement_memory_of_a_world_of_100_000_entities` | `crates/vibe-engine/tests/world_memory/measure.rs` | `cargo test -p vibe-engine --test world_memory req_scene_041_measurement_memory_of_a_world_of_100_000_entities -- --ignored --nocapture` | #637 |
| `req_scene_041_measurement_memory_of_a_world_of_1_000_000_entities` | `crates/vibe-engine/tests/world_memory/measure.rs` | `cargo test -p vibe-engine --test world_memory req_scene_041_measurement_memory_of_a_world_of_1_000_000_entities -- --ignored --nocapture` | #637 |

### `listen-wav`: sounds written as WAV files

- **Why:** they are tools that write sounds to listen to, into `target/computed-sounds`, `target/impacts`, `target/vsound`, `target/footsteps` or the explicit water evidence directory. Judging a sound by ear is not a check.
- **Needs:** someone to listen. The source of `req_audio_026_walks_are_written_as_wav_files` gives no command; its row follows the others.
- **Asserts:** the one of `vsound` checks the peak level and that each sound ends at silence. The others only write. These checks run only when the files are written.
- **Decision:** the pull request in the table.
- **Revisit:** none while they stay tools.

| Test | Source | Command | Added |
|---|---|---|---|
| `the_jump_the_pick_up_and_the_explosion_are_written_as_wav_files` | `crates/vibe-audio/tests/computed_sounds.rs` | `cargo test -p vibe-audio --test computed_sounds the_jump_the_pick_up_and_the_explosion_are_written_as_wav_files -- --ignored --nocapture` | #986 |
| `the_shipped_surfaces_are_written_as_wav_files` | `crates/vibe-audio/tests/impacts.rs` | `cargo test -p vibe-audio --test impacts the_shipped_surfaces_are_written_as_wav_files -- --ignored --nocapture` | #1002 |
| `the_jump_and_the_pick_up_are_written_as_wav_files_through_the_output` | `crates/vibe-audio/tests/vsound.rs` | `cargo test -p vibe-audio --test vsound the_jump_and_the_pick_up_are_written_as_wav_files_through_the_output -- --ignored --nocapture` | #1036 |
| `req_audio_014_a_box_and_a_pile_are_written_as_wav_files` | `crates/vibe-engine/tests/impact_landings.rs` | `cargo test -p vibe-engine --test impact_landings req_audio_014_a_box_and_a_pile_are_written_as_wav_files -- --ignored --nocapture` | #977 |
| `req_audio_026_walks_are_written_as_wav_files` | `crates/vibe-engine/tests/footsteps/mixed.rs` | `cargo test -p vibe-engine --test footsteps req_audio_026_walks_are_written_as_wav_files -- --ignored --nocapture` | #1225 |
| `req_audio_027_to_029_first_renders` | `crates/vibe-audio/src/synth/water/render.rs` | `VIBE_WATER_EVIDENCE="$PWD/target/water" cargo test -p vibe-audio --lib req_audio_027_to_029_first_renders -- --ignored --nocapture` | #980 |

### `measure-sound`: the levels of the shipped steps

- **Why:** it prints the level of each shipped step at three forces, its highest peak and the centre of its spectrum, to tune the files of the steps (REQ-AUDIO-024). It is a tool: it prints and checks nothing.
- **Needs:** someone to read the numbers against the criteria of REQ-AUDIO-024. No file and no device. The source gives no command; the row runs the test alone.
- **Asserts:** none. The tests of the same file that run check the levels.
- **Decision:** #1225.
- **Revisit:** when the files of the shipped steps change.

| Test | Source | Command | Added |
|---|---|---|---|
| `measures_of_the_shipped_steps` | `crates/vibe-audio/src/synth/steps/tests.rs` | `cargo test -p vibe-audio --lib measures_of_the_shipped_steps -- --ignored --nocapture` | #1225 |

### `sound-device`: the latency of the sound device

- **Why:** it opens the default output device and plays silence for about two minutes, for issue #940 and ADR-0122. A test run has no sound device.
- **Needs:**
  - a sound output device, which the test holds open for about two minutes;
  - the agreement of whoever uses the machine, because it takes their device.

  `VIBE_AUDIO_LOAD=<threads>` adds busy threads.
- **Asserts:** it fails without a device, when a measurement is not valid (see the top of `latency.rs`), and when the device opens with none of the sizes (#1150).
- **Decision:** #958; #1150 made a run without a device or without a valid measurement fail.
- **Revisit:** when the buffer sizes of `AudioSettings` change.

| Test | Source | Command | Added |
|---|---|---|---|
| `latency_of_each_device_buffer` | `crates/vibe-audio/tests/latency.rs` | `cargo test -p vibe-audio --test latency latency_of_each_device_buffer -- --ignored --nocapture` | #958 |

### `fetched-content`: the content of the demo that git does not keep

- **Why:** the content is fetched by `scripts/fetch_demo_content.py` and is not in git (ADR-0023).
- **Needs:**
  - `python3 scripts/fetch_demo_content.py` first; `--check` says whether every file is in place;
  - for `each_level_looks_as_its_kept_picture`, a GPU as well. Leave `VIBE_UPDATE_DEMO_PICTURE` unset. Set to the name of a view, it replaces the kept picture of that view and compares nothing (the top of `pictures.rs`);
  - for `req_editor_287_the_courtyard_sun`, only the sky picture of the Courtyard. `VIBE_TEST_SKY_HDR` names another file to read in its place. Its source gives no command; the row runs it alone in the test program `editor`.
- **Asserts:**
  - they read every model, picture, sky and sound, and pack the levels;
  - `each_level_looks_as_its_kept_picture` compares each level with its kept picture in `demo/game/tests/pictures/`. A missing kept picture fails;
  - `req_editor_287_the_courtyard_sun` presses the two buttons of the editor that align the sun and the sky picture, and checks the angles that they give for the Courtyard (REQ-EDITOR-287).
- **Decision:** #613, #679 and #1198.
- **Revisit:** if CI fetches the content.

| Test | Source | Command | Added |
|---|---|---|---|
| `each_model_is_read_with_its_meshes_materials_and_pictures` | `demo/game/tests/fetched_content.rs` | `cargo test -p vibe-demo --test fetched_content each_model_is_read_with_its_meshes_materials_and_pictures -- --ignored` | #613 |
| `each_picture_of_a_material_is_read_as_the_renderer_reads_it` | `demo/game/tests/fetched_content.rs` | `cargo test -p vibe-demo --test fetched_content each_picture_of_a_material_is_read_as_the_renderer_reads_it -- --ignored` | #613 |
| `the_sky_is_read_as_a_picture_of_the_whole_sphere` | `demo/game/tests/fetched_content.rs` | `cargo test -p vibe-demo --test fetched_content the_sky_is_read_as_a_picture_of_the_whole_sphere -- --ignored` | #613 |
| `each_sound_plays_in_the_demo_game` | `demo/game/tests/fetched_content.rs` | `cargo test -p vibe-demo --test fetched_content each_sound_plays_in_the_demo_game -- --ignored` | #613 |
| `a_build_packs_the_fetched_content_of_the_levels` | `demo/game/tests/levels.rs` | `cargo test -p vibe-demo --test levels a_build_packs_the_fetched_content_of_the_levels -- --ignored` | #679 |
| `each_level_looks_as_its_kept_picture` | `demo/game/tests/pictures.rs` | `cargo test -p vibe-demo --test pictures each_level_looks_as_its_kept_picture -- --ignored` | #679 |
| `req_editor_287_the_courtyard_sun` | `crates/vibe-editor/tests/picture_sun.rs` | `cargo test -p vibe-editor --test editor req_editor_287_the_courtyard_sun -- --ignored` | #1198 |

### `measure-demo`: frame times of scenes of the demo with the fetched content

- **Why:** they time 300 frames of each view at 2560×1440, of the Archive (REQ-DEMO-016, criterion 9) and of the showcase scene next to the Archive. The times depend on the machine. The showcase also writes its pictures to look at.
- **Needs:**
  - the fetched content (`python3 scripts/fetch_demo_content.py`), a GPU and a release build;
  - for `req_demo_016_measure_archive_frames`, `VIBE_MEASURE_ARCHIVE=1` and an Apple M5. Without the variable it fails at once, and so do a debug build and another GPU;
  - for `the_showcase_next_to_the_archive`, `VIBE_SHOWCASE_OUT` naming a folder. Without it the test fails at once. It writes a picture of each view, lit and dark, a picture of the changes between frames and `times.txt` there.
- **Asserts:** the Archive measurement checks which lamps are active and own shadow maps in each view. The showcase checks only that each view settles.
- **Decision:** #1219 and REQ-DEMO-016 for the Archive; #1261 for the showcase; #1368 for the failure when nothing is measured.
- **Revisit:** when criterion 9 of REQ-DEMO-016 is measured, and when the showcase scene changes.

| Test | Source | Command | Added |
|---|---|---|---|
| `req_demo_016_measure_archive_frames` | `demo/game/tests/pictures/archive.rs` | `VIBE_MEASURE_ARCHIVE=1 cargo test -p vibe-demo --release --test pictures req_demo_016_measure_archive_frames -- --ignored --nocapture` | #1219 |
| `the_showcase_next_to_the_archive` | `demo/game/tests/pictures/showcase.rs` | `VIBE_SHOWCASE_OUT=<folder> cargo test -p vibe-demo --release --test pictures the_showcase_next_to_the_archive -- --ignored --nocapture` | #1261 |

### `built-demo`: the program of a build of the demo

- **Why:** they run the program of a build of the demo, made as File > Build of the editor makes it, with the recording of the whole game (REQ-DEMO-018, criterion 5). A test run has no such build.
- **Needs:** `VIBE_DEMO_BUILD` naming the folder of the build, which holds `Demo.vproject`. The build is of the commit that is checked out, without changes, and the checkout has no changes. Without the variable both tests fail at once, by design (the top of `program.rs`).
- **Asserts:**
  - `req_demo_018_built_program_plays_as_in_ci`: the program plays the recording with the route, the steps and the credits of the run in CI, and exits with 0;
  - `req_demo_018_built_program_fails_at_a_wrong_destination`: with the project of the fixture whose Courtyard leads to the Room, the program names the other route and exits with 1.
- **Decision:** #1243, REQ-DEMO-018.
- **Revisit:** if a scheduled job makes a build of the demo.

| Test | Source | Command | Added |
|---|---|---|---|
| `req_demo_018_built_program_plays_as_in_ci` | `demo/game/tests/playthrough/program.rs` | `VIBE_DEMO_BUILD=<folder> cargo test -p vibe-demo --test playthrough req_demo_018_built_program_plays_as_in_ci -- --ignored --nocapture` | #1243 |
| `req_demo_018_built_program_fails_at_a_wrong_destination` | `demo/game/tests/playthrough/program.rs` | `VIBE_DEMO_BUILD=<folder> cargo test -p vibe-demo --test playthrough req_demo_018_built_program_fails_at_a_wrong_destination -- --ignored --nocapture` | #1243 |

### `make-a-file`: tests that write a tracked file

- **Why:** each makes a recording of input in `demo/game/tests/recordings/` again from the acts written in the tests: `courtyard.json`, `archive.json`, `tower.json` and `whole_game.json`. The tests that run play these files.
- **Needs:** a reason to make a recording again: its level or its acts changed. Commit the new file. The source of `make_the_tower_recording` gives no command; its row follows the others.
- **Asserts:** none.
- **Decision:** #606 for the Courtyard, #1219 for the Archive, #1227 for the Tower, #1241 for the whole game.
- **Revisit:** none while the recordings are kept in git.

| Test | Source | Command | Added |
|---|---|---|---|
| `make_the_recording` | `demo/game/tests/playthrough.rs` | `cargo test -p vibe-demo --test playthrough -- --ignored make_the_recording` | #606 |
| `make_recording` | `demo/game/tests/archive.rs` | `cargo test -p vibe-demo --test archive -- --ignored make_recording` | #1219 |
| `make_the_tower_recording` | `demo/game/tests/tower_route.rs` | `cargo test -p vibe-demo --test tower_route -- --ignored make_the_tower_recording` | #1227 |
| `make_the_whole_game_recording` | `demo/game/tests/playthrough/whole_game.rs` | `cargo test -p vibe-demo --test playthrough -- --ignored make_the_whole_game_recording` | #1241 |

### `long-check`: a check with more cases than a test run needs

- **Why:** each has a smaller one of its kind that runs by default.
  - `req_phys_018` makes 504,000 random casts, which takes 7 seconds. The same check with 42,000 of them is `req_phys_018_random_casts_end_where_they_should`.
  - `req_input_021` runs 642,092 sequences of what gamepads, the focus and recordings do, up to four operations long, which takes 198 seconds on four threads in the dev profile. The same check with the 43,743 of up to three is in the 24 `req_input_021_every_short_sequence_…`.
- **Needs:** nothing.
- **Asserts:** for the casts, that no cast misses, that each stops within 0.5 mm of the surface or of the distance it keeps, and that no search is left without an end; for the sequences, that each frame is as a model of the machine has it, and each recording plays as it was made.
- **Decision:** #1488; #1764.
- **Revisit:** none; run it after a change of `crates/vibe-physics/src/cast/search.rs`, or of `crates/vibe-input/src/gamepad_line.rs`.

| Test | Source | Command | Added |
|---|---|---|---|
| `req_phys_018_many_random_casts_end_where_they_should` | `crates/vibe-physics/src/cast/tests/random.rs` | `cargo test -p vibe-physics --lib req_phys_018_many_random_casts_end_where_they_should -- --ignored --nocapture` | #1489 |
| `req_input_021_every_longer_sequence_is_as_the_machine_and_as_its_replay` | `crates/vibe-input/src/gamepad_source/device/sequence_tests.rs` | `cargo test -p vibe-input --lib req_input_021_every_longer_sequence_is_as_the_machine_and_as_its_replay -- --ignored --nocapture` | #1764 |

### `kept-measurement`: a measurement kept with its results, outside the crates

- **Why:** it counts the work that lamps cause when all, half or a few of them are active (REQ-CORE-028, criterion 4). The file is in no crate, so no `cargo test` of the workspace compiles it: it is kept next to its results in `devlog/measurements/2026-12-activation/`. The steps of that folder's README, "Reproduce", copy it into `vibe-engine` in an export of the measured commit, with the counters of `counters.patch`.
- **Needs:** the steps of the README, in an empty folder and not in a checkout; a release build; a GPU that does nothing else.
- **Asserts:** which lamps are visited, packed and drawn in each case, and that a case counts the same work in every order. These checks run only when the measurement runs.
- **Decision:** #1214, REQ-CORE-028.
- **Revisit:** when criterion 4 of REQ-CORE-028 is measured again.

| Test | Source | Command | Added |
|---|---|---|---|
| `req_core_028_lamp_work` | `devlog/measurements/2026-12-activation/lamp_work.rs` | `CARGO_INCREMENTAL=0 cargo test --locked --release -j4 -p vibe-engine --lib render::lamp_work::req_core_028_lamp_work -- --exact --ignored --nocapture` | #1214 |

### `real-games`: games compiled and opened by the editor or a tool

- **Why:**
  - The editor tests compile new games, present real frames in the viewport or open their windows (REQ-EDITOR-275). That takes the time of several builds.
  - The relay test needs Node.js and a GPU.
- **Needs:**
  - for the editor tests: a GPU for both, and a display for `req_editor_275_build_and_run_both_templates`, which opens the windows of the games it packages (REQ-EDITOR-275). Run them from the root of the repository. Leave `CARGO_TARGET_DIR` unset for fresh timing runs, as REQ-EDITOR-275 says. They are modules of the one test program `editor` (`autotests = false` in `crates/vibe-editor/Cargo.toml`);
  - for the relay test: Node.js and a GPU, run from a checkout.
- **Asserts:** they play, build and run, and check the frames and the saved state.
- **Decision:** #1102 and #1089.
- **Revisit:** if a scheduled job is to compile and open whole games.

| Test | Source | Command | Added |
|---|---|---|---|
| `req_editor_275_first_and_repeat_play` | `crates/vibe-editor/tests/new_project_game.rs` | `cargo test -p vibe-editor --test editor req_editor_275_first_and_repeat_play -- --ignored --nocapture --test-threads=1` | #1102 |
| `req_editor_275_build_and_run_both_templates` | `crates/vibe-editor/tests/new_project_game.rs` | `cargo test -p vibe-editor --test editor req_editor_275_build_and_run_both_templates -- --ignored --nocapture --test-threads=1` | #1102 |
| `req_editor_291_cargo_play_and_shared_frame_timings` | `crates/vibe-editor/tests/play_game/shared_frames/linux/cargo_play.rs` | `cargo test -p vibe-editor --test editor req_editor_291_cargo_play_and_shared_frame_timings -- --ignored --nocapture --test-threads=1` (Linux Vulkan GPU and Cargo-built demo; set `VGE_MEASURE_VULKAN_FRAMES=1` for timing on a quiet machine) | #861 |
| `generated_project_preserves_edits_and_renders_the_opening_frame` | `examples/game-from-scene/src/bin/relay/tests.rs` | `cargo test -p game-from-scene --bin relay generated_project_preserves_edits_and_renders_the_opening_frame -- --ignored` | #1089 |

## Ignored without a display

- **What these are:** the window tests of the editor, a program with its own harness. Without `DISPLAY` or `WAYLAND_DISPLAY` on Linux and the other Unix systems but macOS, `has_display()` marks each trial ignored (`with_ignored_flag(!has_display())` in `crates/vibe-editor/tests/window.rs`). The log then lists them as ignored, with no reason. They are not among the 135, because those runs had a display.
- **Why:** each opens a real window and presents frames.
- **Needs:** a display, real or virtual, and a GPU or a software driver.
- **Run:** a local `cargo test` with a display runs them. Without one, use the command in the table. The scheduled "Full tests" run them under `xvfb-run` with `VIBE_REQUIRE_GPU=1` (`.github/workflows/full-tests.yml`).
- **Decision:** #94 added the window test (7488033f); #146 made it ignored without a display (4aa4215e). "Added" is the pull request that wrote the name of each trial.
- **Revisit:** if the trials can run without a display.

| Test | Source | Command | Added |
|---|---|---|---|
| `req_editor_005_window_presents_frames` | `crates/vibe-editor/tests/window.rs` | `xvfb-run -a cargo test -p vibe-editor --test window req_editor_005_window_presents_frames` | #94 |
| `req_editor_005_idle_window_draws_no_frames` | `crates/vibe-editor/tests/window.rs` | `xvfb-run -a cargo test -p vibe-editor --test window req_editor_005_idle_window_draws_no_frames` | #146 |
| `req_editor_257_idle_window_with_a_watched_game_draws_no_frames` | `crates/vibe-editor/tests/window.rs` | `xvfb-run -a cargo test -p vibe-editor --test window req_editor_257_idle_window_with_a_watched_game_draws_no_frames` | #904 |
| `req_editor_052_idle_window_autosaves` | `crates/vibe-editor/tests/window.rs` | `xvfb-run -a cargo test -p vibe-editor --test window req_editor_052_idle_window_autosaves` | #555 |
| `req_editor_052_minimised_window_autosaves` | `crates/vibe-editor/tests/window.rs` | `xvfb-run -a cargo test -p vibe-editor --test window req_editor_052_minimised_window_autosaves` | #555 |
| `req_editor_048_the_window_shows_the_title_of_the_project_and_the_scene` | `crates/vibe-editor/tests/window.rs` | `xvfb-run -a cargo test -p vibe-editor --test window req_editor_048_the_window_shows_the_title_of_the_project_and_the_scene` | #552 |

## Skipped only under Miri

- **What these are:** tests that run in every `cargo test`, but that Miri cannot run (CONTRIBUTING.md, 7.3). They are not among the 135.
- **Why:** each attribute says why, in `#[cfg_attr(miri, ignore = "...")]`. `--find` shows the reason from the code.
- **Needs:** nothing. They run without Miri.
- **Run:** `cargo test` runs them. The command in the table runs one alone; it has no `--ignored`, because the test is not ignored there. Miri skips them in the nightly workflow.
- **Not listed:** the two files under `#![cfg(not(miri))]`, `crates/vibe-input/tests/bindings_file.rs` and `crates/vibe-engine/tests/repository_scenes.rs`. Under Miri they are not compiled at all, so no test of theirs is reported as ignored.
- **Decision:** the pull request in the table.
- **Revisit:** when Miri can run what they do.

| Test | Source | Command | Added |
|---|---|---|---|
| `req_input_014_every_number_keeps_its_bits` | `crates/vibe-input/src/recording.rs` | `cargo test -p vibe-input --lib req_input_014_every_number_keeps_its_bits` | #858 |
| `req_input_013_without_a_window_a_recorded_frame_does_not_wait` | `crates/vibe-input/tests/recording.rs` | `cargo test -p vibe-input --test recording req_input_013_without_a_window_a_recorded_frame_does_not_wait` | #858 |
| `req_input_014_a_recording_written_and_read_again_is_the_same` | `crates/vibe-input/tests/recording_file.rs` | `cargo test -p vibe-input --test recording_file req_input_014_a_recording_written_and_read_again_is_the_same` | #858 |
| `req_input_014_a_missing_file_is_missing` | `crates/vibe-input/tests/recording_file.rs` | `cargo test -p vibe-input --test recording_file req_input_014_a_missing_file_is_missing` | #858 |
| `req_input_020_a_failed_last_load_refuses_to_write` | `crates/vibe-input/tests/recording_file.rs` | `cargo test -p vibe-input --test recording_file req_input_020_a_failed_last_load_refuses_to_write` | #1239 |
| `req_input_020_a_failed_middle_load_refuses_to_write` | `crates/vibe-input/tests/recording_file.rs` | `cargo test -p vibe-input --test recording_file req_input_020_a_failed_middle_load_refuses_to_write` | #1239 |
| `req_phys_019_a_ray_tests_the_colliders_near_it_and_not_the_others` | `crates/vibe-physics/src/query/cost.rs` | `cargo test -p vibe-physics --lib req_phys_019_a_ray_tests_the_colliders_near_it_and_not_the_others` | #567 |
| `req_phys_019_a_shape_cast_tests_the_colliders_near_it_and_not_the_others` | `crates/vibe-physics/src/query/cost.rs` | `cargo test -p vibe-physics --lib req_phys_019_a_shape_cast_tests_the_colliders_near_it_and_not_the_others` | #567 |
| `req_phys_019_many_far_colliders_do_not_change_the_hit` | `crates/vibe-physics/tests/queries.rs` | `cargo test -p vibe-physics --test queries req_phys_019_many_far_colliders_do_not_change_the_hit` | #567 |
| `req_scene_016_a_newer_file_is_refused_when_loaded_from_disk` | `crates/vibe-scene/tests/format.rs` | `cargo test -p vibe-scene --test format req_scene_016_a_newer_file_is_refused_when_loaded_from_disk` | #527 |
| `req_scene_018_the_default_source_is_a_file_and_the_caller_can_replace_it` | `crates/vibe-scene/tests/instances/placing.rs` | `cargo test -p vibe-scene --test instances req_scene_018_the_default_source_is_a_file_and_the_caller_can_replace_it` | #527 |

## Ignored documentation examples

- **Effect of `ignore`:** rustdoc neither compiles nor runs these examples.
- **Which code blocks count:** the blocks of library crates, and of the book pages that `vibe-engine` includes as documentation (`rendering_guide`, `book` and `readme` in `crates/vibe-engine/src/lib.rs`).
  - **How the log names them:** an example of an included page is listed under `crates/vibe-engine/src/lib.rs` and its module, for example `book::systems_physics (line 817)`. That line counts from the `#[doc = include_str!(...)]` line of `lib.rs`. The tool turns it into the line of the page and finds the example.
  - **Blocks that are not tests:** blocks in binaries (`examples/*/src/main.rs`) and in pages that no crate includes. rustdoc never tests them, so they are not listed here.
- **Rows:** each row is one example, named by the heading above it (in a page) or the item it documents (in a source file; `module` for the documentation of a module). Where one heading or item has several, `#1`, `#2`… count them in order. `--find` shows the current line of each, and the `git blame` command for it.
- **Categories:** each example was sorted by reading its text, not by compiling it. Whether an example would compile without `ignore` has not been checked.
- **History:** "Written in" is the commit that last wrote the opening fence, from `git blame -M -C -L <line>,<line> -- <file>` at `60d98aad`. It is the pull request where that commit names one (22 of the 102), else the commit (80, mostly the early work of January 2026).
  - **No explicit reason for an `ignore` was found in the records examined**: the commit messages, and the lines around each fence at its commit. #39, which last wrote the fence of `quick-start.md`, describes how its `no_run` blocks were checked, not why that block is ignored. #153, which made the included book pages doctests, says of the samples marked `ignore` there that it did not look into why each is ignored.
  - The groups below give the reason that the text shows today.
  - The fence of `crates/vibe-renderer/src/context.rs` comes from the first commit of the history, so nothing earlier can be traced.
  - Two blocks of `docs/scenes/` were moved from `docs/architecture/`.
  - blame gives the last commit that wrote the fence line, which may only have changed its info string.

### `doc-checked-elsewhere`: compiled by another check

- **Why:** `scripts/check_guides.py` finds the block "Physics in 2D" by its heading and its fence, and compiles it as the example `collider`. Changing the fence needs a change of the script.
- **Needs:** nothing.
- **Run:** `python3 scripts/check_guides.py`, the job "Verify guide examples".
- **Decision:** not recorded.
- **Revisit:** when `check_guides.py` changes.

| Source | Heading or item | Written in |
|---|---|---|
| `docs/systems/physics.md` | `Physics in 2D` | #810 |

### `doc-feature`: need the feature `physics-2d`

- **Why:** they are doctests of `vibe-engine`, the umbrella crate, which includes the page. There `vibe_physics_2d` is an optional dependency that only the feature `physics-2d` turns on (`crates/vibe-engine/Cargo.toml`), and `TileColliders` and `TileCollidersPlugin` exist only with that feature (`crates/vibe-engine/src/lib.rs`).
  - In a game of the reader, it is not the same. `vibe-physics-2d` is a dependency of its own and needs no feature of `vibe-engine`. Only `TileColliders` and `TileCollidersPlugin` need `physics-2d` (the page, "Physics in 2D" and "Colliders from tile maps").
  - All three examples use `vibe_physics_2d`. "Colliders from tile maps" also uses `TileColliders` and `TileCollidersPlugin`.
- **Needs:** for the doctest of the umbrella crate, `--features physics-2d`. In a game of the reader: a dependency on `vibe-physics-2d`, and, for `TileColliders` and `TileCollidersPlugin`, the feature.
- **Run:** none.
- **Decision:** not recorded.
- **Revisit:** when the page changes.

| Source | Heading or item | Written in |
|---|---|---|
| `docs/systems/physics.md` | `A character in 2D` | #901 |
| `docs/systems/physics.md` | `Colliders from tile maps` | #884 |
| `docs/systems/physics.md` | `One-way colliders` | #901 |

### `doc-reader-files`: read files of the reader's project

- **Why:** they read files that exist only in the reader's game. `include_str!("../assets/main.vscene")` embeds a scene. `build_asset_pack_files` packs files under `assets`.
- **Needs:** a project of the reader.
- **Run:** none.
- **Decision:** not recorded. #39 last wrote the fence of `quick-start.md`; the reason given here is the scene file of the reader that the example reads today.
- **Revisit:** when the API shown changes.

| Source | Heading or item | Written in |
|---|---|---|
| `crates/vibe-engine/src/game/start.rs` | `scene_embedded` | 4a7e17d1 |
| `docs/getting-started/quick-start.md` | `A scene from a file` | #39 |
| `docs/rendering/basics.md` | `A file is read once #2` | #452 |

### `doc-private`: a private module

- **Why:** `vibe_editor::commands` is a private module (`mod commands;`), which a documentation example cannot reach.
- **Needs:** a test inside the module.
- **Run:** none.
- **Decision:** not recorded.
- **Revisit:** when the module changes.

| Source | Heading or item | Written in |
|---|---|---|
| `crates/vibe-editor/src/commands/mod.rs` | `module` | 9791baaf |

### `doc-no-reason`: no outside need found

- **Why:** none is recorded. Read as text, they need only the CPU. Examples:
  - one only imports `RenderContext`;
  - one only sets a resource on a `Game` without running it;
  - two read or write files: the packer in `vibe-assets` and the scene manager of the editor.
- **Needs:** not known.
- **Run:** none.
- **Decision:** not recorded.
- **Revisit:** when the file is next changed.

| Source | Heading or item | Written in |
|---|---|---|
| `crates/vibe-assets/src/lib.rs` | `module` | 6335a34b |
| `crates/vibe-editor/src/scene/mod.rs` | `module` | e1170653 |
| `crates/vibe-engine/src/lib.rs` | `advanced` | 4a7e17d1 |
| `crates/vibe-engine/src/lib.rs` | `prelude` | 4a7e17d1 |
| `crates/vibe-renderer/src/culling/frustum.rs` | `module` | d6b2e7fb |
| `crates/vibe-renderer/src/fog.rs` | `module` | 232718c0 |
| `crates/vibe-renderer/src/graph/handle.rs` | `BufferHandle` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/handle.rs` | `TextureHandle` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/handle.rs` | `module` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/mod.rs` | `module #2` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/pass.rs` | `ComputePassBuilder` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/pass.rs` | `RenderPassBuilder` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/pass.rs` | `module` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/resource.rs` | `BufferDesc` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/resource.rs` | `TextureDesc` | d6b2e7fb |
| `crates/vibe-renderer/src/material/textures.rs` | `MaterialTextures` | cdc0a4cf |
| `crates/vibe-renderer/src/pass/mod.rs` | `module` | 56af34e4 |
| `crates/vibe-scene/src/builder.rs` | `module` | 4a7e17d1 |
| `crates/vibe-scene/src/registry.rs` | `module` | 4a7e17d1 |
| `docs/rendering/basics.md` | `When a game changes a store itself` | #1430 |
| `docs/rendering/basics.md` | `When an asset is removed #1` | #407 |
| `docs/rendering/basics.md` | `When an asset is removed #2` | #407 |
| `docs/rendering/basics.md` | `Whether an asset is loaded` | #386 |
| `docs/rendering/overview.md` | `Times of the passes` | #355 |
| `docs/scenes/scene-driven-games.md` | `More scenes while the game runs` | #419 |
| `docs/scenes/scene-driven-games.md` | `The scene` | #238 |
| `docs/scenes/scene-format.md` | `Tags` | #235 |
| `docs/systems/audio.md` | `Sounds are assets` | #610 |
| `docs/systems/audio.md` | `Sounds made by the game` | #610 |
| `docs/systems/text.md` | `Text on the screen` | #506 |

### `doc-runs-a-game`: start a game

- **Why:** they call `Game::new()` … `.run()` or build an app that loops, which would open a window or not end.
- **Needs:** a window.
- **Run:** none.
- **Decision:** not recorded.
- **Revisit:** when the API shown changes.

| Source | Heading or item | Written in |
|---|---|---|
| `crates/vibe-engine/src/game.rs` | `module #1` | 4a7e17d1 |
| `crates/vibe-engine/src/game.rs` | `module #2` | 4a7e17d1 |
| `docs/rendering/basics.md` | `A file is read once #1` | #370 |
| `docs/rendering/basics.md` | `A file is read once #3` | #452 |
| `docs/rendering/basics.md` | `Where files are read from` | #356 |
| `docs/scenes/scene-driven-games.md` | `Scenes from a pack` | #528 |

### `doc-gpu`: need a GPU device, a queue, a surface or a window

- **Why:** they use a `wgpu` device, queue, encoder, surface or window that the example does not make.
- **Needs:** a GPU.
- **Run:** none.
- **Decision:** not recorded.
- **Revisit:** when the API shown changes.

| Source | Heading or item | Written in |
|---|---|---|
| `crates/vibe-renderer/src/bloom.rs` | `BloomPipeline` | ae10d24e |
| `crates/vibe-renderer/src/bloom.rs` | `module` | ae10d24e |
| `crates/vibe-renderer/src/bloom.rs` | `new` | ae10d24e |
| `crates/vibe-renderer/src/bloom.rs` | `resize` | ae10d24e |
| `crates/vibe-renderer/src/brdf_lut.rs` | `module` | c728ecc0 |
| `crates/vibe-renderer/src/context.rs` | `new_from_arc` | 19804beb |
| `crates/vibe-renderer/src/depth_prepass/mod.rs` | `module` | 0d55350d |
| `crates/vibe-renderer/src/fxaa.rs` | `FxaaPipeline` | ae10d24e |
| `crates/vibe-renderer/src/fxaa.rs` | `module` | ae10d24e |
| `crates/vibe-renderer/src/graph/compiler.rs` | `module` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/executor.rs` | `ResourcePool` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/executor.rs` | `execute` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/executor.rs` | `execute_into` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/executor.rs` | `execute_with_pool` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/executor.rs` | `module` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/graph.rs` | `RenderGraph` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/graph.rs` | `compile` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/graph.rs` | `import_texture` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/graph.rs` | `module` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/mod.rs` | `module #1` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/mod.rs` | `module #4` | d6b2e7fb |
| `crates/vibe-renderer/src/hdr_target.rs` | `HdrRenderTarget` | ae10d24e |
| `crates/vibe-renderer/src/hdr_target.rs` | `module` | ae10d24e |
| `crates/vibe-renderer/src/hdr_target.rs` | `new` | ae10d24e |
| `crates/vibe-renderer/src/hdr_target.rs` | `resize` | ae10d24e |
| `crates/vibe-renderer/src/pass/bloom_pass.rs` | `module` | 0ef59206 |
| `crates/vibe-renderer/src/pass/depth_prepass.rs` | `module` | 0ef59206 |
| `crates/vibe-renderer/src/pass/gbuffer_pass.rs` | `module` | 09f80d5f |
| `crates/vibe-renderer/src/pass/motion_vectors_pass.rs` | `module` | 09f80d5f |
| `crates/vibe-renderer/src/pass/node.rs` | `Node` | 56af34e4 |
| `crates/vibe-renderer/src/pass/opaque_pass.rs` | `module` | 0ef59206 |
| `crates/vibe-renderer/src/pass/ssao_pass.rs` | `module` | 0ef59206 |
| `crates/vibe-renderer/src/pass/ssr_pass.rs` | `module` | 0ef59206 |
| `crates/vibe-renderer/src/pass/tonemap_pass.rs` | `module` | 0ef59206 |
| `crates/vibe-renderer/src/pass/transparent_pass.rs` | `module` | 0ef59206 |
| `crates/vibe-renderer/src/pbr/forward.rs` | `PbrPipeline` | 46896534 |
| `crates/vibe-renderer/src/pbr/mod.rs` | `module` | 46896534 |
| `crates/vibe-renderer/src/ssr/mod.rs` | `module` | 0d55350d |
| `crates/vibe-renderer/src/texture_utils.rs` | `create_default_normal_texture` | cdc0a4cf |
| `crates/vibe-renderer/src/texture_utils.rs` | `create_solid_color_texture` | cdc0a4cf |
| `crates/vibe-renderer/src/texture_utils.rs` | `module` | cdc0a4cf |
| `crates/vibe-renderer/src/tonemapping.rs` | `ToneMappingPipeline` | ae10d24e |
| `crates/vibe-renderer/src/tonemapping.rs` | `module` | ae10d24e |

### `doc-fragment`: a fragment that uses values from its surroundings

- **Why:** they are one or a few lines on a value made elsewhere, such as `graph`, `overlay`, `registry` or a game's own component.
- **Needs:** the surroundings that the text describes.
- **Run:** none.
- **Decision:** not recorded.
- **Revisit:** when the API shown changes.

| Source | Heading or item | Written in |
|---|---|---|
| `crates/vibe-engine/src/convenience.rs` | `create_app` | 4a7e17d1 |
| `crates/vibe-engine/src/render/overlay/times.rs` | `add_frame_times` | #355 |
| `crates/vibe-renderer/src/fog.rs` | `FogSettings` | 232718c0 |
| `crates/vibe-renderer/src/graph/graph.rs` | `add_compute_pass` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/graph.rs` | `add_render_pass` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/graph.rs` | `create_buffer` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/graph.rs` | `create_texture` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/graph.rs` | `import_buffer` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/graph.rs` | `new` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/handle.rs` | `new` | d6b2e7fb |
| `crates/vibe-renderer/src/graph/mod.rs` | `module #3` | d6b2e7fb |
| `crates/vibe-renderer/src/taa/jitter.rs` | `apply_jitter_to_projection` | 46896534 |
| `crates/vibe-renderer/src/tonemapping.rs` | `new` | ae10d24e |
| `crates/vibe-scene/src/registry.rs` | `register` | 4a7e17d1 |
| `docs/systems/physics.md` | `Collision groups` | #317 |
| `docs/systems/text.md` | `Debug overlay` | #339 |

## Not ignored, but skipped elsewhere

These tests run in `cargo test` and are not among the 135. They are listed here so that they are not mistaken for ignored tests.

- **The pull request job.** `.config/nextest.toml`, profile `pr`, leaves out the editor's tests that need a graphics driver (`default-filter`). They run in "Full tests" (CONTRIBUTING.md, 7.7) and in a local `cargo test`. That file is the one list of them.
- **Tests that draw.** Without a GPU adapter, the tests of `render_features` return early and pass, unless `VIBE_REQUIRE_GPU` is set (`render_features/main.rs`). The scheduled "Full tests" set it.
- **Slow tests.** A test that is only slow is not ignored. It runs in "Full tests", and the pull request job stops one that takes 30 seconds.
