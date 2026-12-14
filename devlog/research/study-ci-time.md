# Study: The Time of the CI

| Field | Value |
|---|---|
| State | Steps 1 to 3 are done or in review. The rest are proposals |
| Decided | 2026-12-15, by the maintainer: a pull request runs the basics in a few minutes, and every test runs on `develop` every two hours |
| Started | 2026-12-14, issue #757 |
| Leads to | `.config/nextest.toml`, `CONTRIBUTING.md` 7.7 |

## Question

Why does a pull request wait half an hour for the CI, which tests have to run for each one, and what makes the rest faster?

## Today

The wait is one job, `Tests (nextest)`. All other jobs end within 2 to 5 minutes beside it. The median time of a run of a pull request that changes code:

| Day | Median | Longest |
|---|---|---|
| 2026-12-03 | 8.2 min | 25.3 min |
| 2026-12-09 | 8.4 min | 10.2 min |
| 2026-12-12 | 11.1 min | 14.2 min |
| 2026-12-13 | 12.4 min | 16.4 min |
| 2026-12-14 | 18.3 min | 27.9 min |

On 2026-12-14 several runs, also of `develop`, reached the limit of 30 minutes and were cancelled with no test failed.

### Where the time goes

One run takes about 1 minute to set up, 4 to 6.5 minutes to compile and 15 to 20 minutes to test. The average of four runs, 3,110 tests and 3,862 s of test time on 4 processors:

| Tests | Number | Time |
|---|---|---|
| Less than half a second each | 2,760 | 61 s |
| Half a second to 10 s | 288 | 1,275 s |
| 10 s and more | 62 | 2,524 s |

91% of the time is in two test programs that draw pictures on Mesa's software Vulkan driver: `render_features` (2,347 s) and the editor's (1,176 s).

### What the tests found

This job failed in 31 of about 960 runs between 2026-12-03 and 2026-12-14. By hand from their logs:

- Five did not compile. Two pull requests were merged that each passed alone and did not fit together.
- About ten were tests that fail now and then, most often `req_scene_041_cells_that_are_not_loaded_cost_no_more_for_what_is_in_them` and `req_editor_078_play_writes_the_open_scene_and_starts_the_game_on_it`.
- Four were picture tests of `render_features`, in three pull requests, and one was a crash in them.

The sessions run the tests on their machine before they push, so this counts only what that missed.

## What was wrong in our tests

**They draw a sky that they do not look at.** The engine gives a scene without a sky the one of a clear day. Its maps were 2.2 s of the 2.9 s of processor time of a test that draws one frame. With an even light in place of the sky, 2 of 283 tests failed because they missed it. About 15 tests need it.

**They make the engine again for each picture.** The 283 tests make 689 renderers. 167 tests make two or more, often for the same scene without and with an effect.

**They wait for probes.** Three tests of the editor drew 300 to 1,500 pictures each until the light was settled (#760).

**Nothing stopped the growth.** Each new picture test added seconds, and no check had a limit for one test.

| 283 tests of `render_features`, processor time on one machine | |
|---|---|
| 2026-12-14 | 2,664 s |
| An even light unless a test asks for a sky (#775), and the sky drawn once (#761) | 1,103 s |

### What does not help

- Fewer threads of the software driver (`LP_NUM_THREADS=1`): 2,628 s in place of 2,664 s.
- A pipeline cache file: Mesa's software driver writes an empty one. It keeps its compiled shaders on disk by itself, and the tests of one run share them.

## What other Rust projects do

Read on 2026-12-14 from their workflow files.

| Project | For a pull request | Later |
|---|---|---|
| [`wgpu`](https://github.com/gfx-rs/wgpu/blob/0652b199f3/.github/workflows/ci.yml) | Everything, also the tests on the software driver. The conformance tests are [built once and run in parts](https://github.com/gfx-rs/wgpu/pull/11253): 15 minutes became 6 | The same again before the merge |
| [The Rust compiler](https://rustc-dev-guide.rust-lang.org/tests/ci.html) | A small part, about 40 minutes | Everything before the merge |
| [A code editor](https://github.com/zed-industries/zed/blob/635c316ad0/.github/workflows/run_tests.yml) | The tests of the crates that changed and of those that use them | Everything on the main branch |
| [A CAD program](https://github.com/tangency-labs/solidcraft/blob/main/.github/workflows/ci.yml) with pictures on the software driver | The crates that changed, without the heavy tests | Nearly everything before the merge, everything at night |
| Another game engine in Rust | No pictures on the software driver | Pictures before the merge |

So there is no single practice. Those that run less for a pull request run everything somewhere else.

## Steps

| | Step | State | Wait for the tests |
|---|---|---|---|
| 0 | As it was | | 15 to 20 min |
| 1 | The editor's picture tests settle once, and the sky is drawn once (#761) | Merged | 15.6 min, one run |
| 2 | An even light unless a test asks for a sky (#775) | In review | 14 min for the whole job, one run |
| 3 | A pull request runs the basics. Every test runs on `develop` every two hours | This change | 1,803 tests: 30 s to build and 21 s to run on our machine |
| 4 | Fewer renderers in the tests of materials, light, settings and combinations of effects | Proposed | |
| 5 | A merge queue, so that two changes that do not fit together do not reach `develop` | Proposed, needs a decision | |

Leaving out only the 24 tests that take more than 15 seconds was tried first. It was not enough: the job would still have taken about 10 minutes, because compiling alone takes 4 to 6.5.

### What step 3 gives up

No pull request draws a picture. A mistake in the renderer that its author did not see on their own machine reaches `develop`, and is found within about two hours, among the commits merged since the last run. In the 12 days looked at, that would have been four failures in three pull requests and one crash. `Full tests` opens an issue when a test fails, and can be started by hand for a branch before the merge.
