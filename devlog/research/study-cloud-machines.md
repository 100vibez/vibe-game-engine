# Study: Cloud Machines to Measure the Renderer

| Field | Value |
|---|---|
| State | Read only. Nothing was rented, opened or tried |
| Started | 2026-12-09, issue #168 |
| Leads to | A proposal (section 9). Money and secrets are the maintainer's decision |

## Question

Which machines can be rented for a short time to run the picture tests and the benchmark, so that the renderer is measured on every platform it supports and on more than one graphics card?

## Today

The renderer was measured on an Apple M5 (ADR-0006) and on one NVIDIA GeForce RTX 2080 Super with Linux ([measurement](../measurements/2026-12-rtx-2080-super/README.md)). That measurement shows what one machine at hand cannot give:

- DirectX 12 was not measured: the machine has no Windows.
- No card of AMD or Intel, no integrated GPU, no card with more or less than 8 GB.
- The desktop could not be closed. Runs of the same kind differed by up to 10%, and one run was 22% to 33% slower because something else used the machine.

### What has to run

| Step | Command | Needs |
|---|---|---|
| Benchmark | `cargo run --release -p vibe-benchmark` ([README](../../tools/benchmark/README.md)) | A GPU. No window and no display. `WGPU_BACKEND` chooses `vulkan`, `dx12` or `metal`. Sponza needs `VIBE_SPONZA` |
| Comparison of two commits | The benchmark, five runs of each in turn, medians (REQ-RND-031, criterion 5) | Both commits built on the same machine |
| Pictures against the path tracer | `cargo run --release -p vibe-reference` ([README](../../tools/reference/README.md)) | A GPU and Blender 5.2. References are cached in `target/reference/cache` |
| GPU tests | `VIBE_REQUIRE_GPU=1 cargo test -p vibe-engine --test render_features` | A GPU. 108 tests in 36 s on the RTX 2080 Super |
| Window | `all-features-demo` | A display. Not part of an unattended round |

On the RTX 2080 Super, one benchmark run of a scene draws 450 + 300 frames and the passes of 20 more, at about 150 to 200 FPS. A run of all scenes is short; the build of the workspace in release is the longer part of a round. Its time on a cloud machine with 4 vCPUs was not measured.

## 1. Sources

All pages were read on 2026-12-09. Prices are in US dollars per hour, on demand, without tax, unless the row says otherwise.

| Source | Read |
|---|---|
| [GitHub: Actions runner pricing](https://docs.github.com/en/billing/reference/actions-runner-pricing) | Prices of GPU, macOS and arm64 runners |
| [GitHub: Machine sizes for larger runners](https://docs.github.com/en/actions/reference/runners/larger-runners) | The GPU runner and the macOS runners |
| [GitHub: Supported runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) | Standard macOS runner, "each GitHub-hosted runner is a new virtual machine" |
| [GitHub: Billing of Actions](https://docs.github.com/en/billing/concepts/product-billing/github-actions) | Free and paid runners for public repositories |
| [GitHub: Secure use](https://docs.github.com/en/actions/reference/security/secure-use) | Self-hosted runners and public repositories, just-in-time runners |
| [GitHub: Self-hosted runners](https://docs.github.com/en/actions/concepts/runners/self-hosted-runners) | Cost |
| [GitHub changelog, 2024-07-08](https://github.blog/changelog/2024-07-08-github-actions-gpu-hosted-runners-are-now-generally-available) | GPU runners for Linux and Windows. Search result only, the page was not opened |
| [AWS: G4 instances](https://aws.amazon.com/ec2/instance-types/g4/) | G4dn and G4ad |
| [AWS: G6 instances](https://aws.amazon.com/ec2/instance-types/g6/) | G6, G6f |
| [AWS: Accelerated computing instance specifications](https://docs.aws.amazon.com/ec2/latest/instancetypes/ac.html) | GPU and GPU memory of each size |
| [AWS: NVIDIA drivers](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/install-nvidia-driver.html) | Driver types, TCC and WDDM, APIs |
| [AWS: AMD drivers](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/install-amd-driver.html) | Operating systems and APIs of the V520 |
| AWS price file for US East (N. Virginia), `b0.p.awsstatic.com/pricing/2.0/meteredUnitMaps/ec2/USD/current/ec2-ondemand-without-sec-sel/…/{Linux,Windows}/index.json` | The data behind the [on-demand pricing page](https://aws.amazon.com/ec2/pricing/on-demand/), published 2026-12-08 |
| [AWS: Mac instances](https://aws.amazon.com/ec2/instance-types/mac/) | Types, chips, 24-hour minimum |
| [AWS: Dedicated Hosts pricing](https://aws.amazon.com/ec2/dedicated-hosts/pricing/) | 24-hour minimum. No price in the page text |
| [AWS Device Farm pricing](https://aws.amazon.com/device-farm/pricing/) | Real phones |
| [Azure: NVadsA10 v5](https://learn.microsoft.com/azure/virtual-machines/nva10v5-series) | Parts of an A10, GRID license |
| [Azure: NVv4](https://learn.microsoft.com/en-us/azure/virtual-machines/sizes/gpu-accelerated/nvv4-series) | Parts of an AMD MI25, retired |
| [Azure: NCasT4_v3](https://learn.microsoft.com/en-us/azure/virtual-machines/sizes/gpu-accelerated/ncast4v3-series) | T4, CUDA or GRID driver |
| [Azure: N-series driver setup for Windows](https://learn.microsoft.com/en-us/azure/virtual-machines/windows/n-series-driver-setup) | Which VM gets GRID drivers |
| [Azure Retail Prices API](https://prices.azure.com/api/retail/prices), East US | Prices of the sizes above |
| [Hetzner: GPU servers](https://www.hetzner.com/dedicated-rootserver/matrix-gpu/) | Dedicated servers with a GPU |
| [Intel: Graphics research samples](https://www.intel.com/content/www/us/en/developer/topic-technology/graphics-research/samples.html) | License and size of Sponza |
| GitHub API, `orgs/100vibez` | The organization has the plan `team` |

**Not read, only seen in search results (marked "search" below):** the prices of [Scaleway Mac mini](https://www.scaleway.com/en/pricing/apple-silicon/) (the page refused the request), the price of EC2 `mac-m4.metal` (from third-party lists such as [Vantage](https://instances.vantage.sh/aws/ec2/mac-m4.metal)), Google Cloud prices (the pages are drawn by script and gave no numbers), and GPU marketplaces such as Vast.ai.

## 2. What there is

| Provider | Machine | GPU | GPU memory | Whole card? | OS | Price per hour | Billing |
|---|---|---|---|---|---|---|---|
| GitHub Actions | GPU runner, 4 vCPU | Tesla T4 (Turing) | 16 GB | Not stated | Ubuntu, Windows | Linux $3.12 ($0.052/min), Windows $6.12 ($0.102/min) | Per minute |
| GitHub Actions | `macos-*-xlarge`, M2, 5 CPU | "8 GPU hardware acceleration" | Shared with the 14 GB RAM | Virtual machine | macOS | $6.12 ($0.102/min) | Per minute |
| GitHub Actions | `macos-latest`, M1, 3 CPU | Not stated | | Virtual machine | macOS | Free in public repositories | Per minute |
| AWS | `g4dn.xlarge` | NVIDIA T4 (Turing) | 16 GiB | 1 GPU | Linux, Windows | Linux 0.526, Windows 0.710 | Per second |
| AWS | `g4ad.xlarge` | AMD Radeon Pro V520 (shown as "V520 MxGPU") | 8 GiB | 1 GPU | Amazon Linux 2, Ubuntu 24.04, Windows Server | Linux 0.379, Windows 0.563 | Per second |
| AWS | `g5.xlarge` | NVIDIA A10G (Ampere) | 22 GiB | 1 GPU | Linux, Windows | Linux 1.006, Windows 1.190 | Per second |
| AWS | `g6.xlarge` | NVIDIA L4 (Ada) | 22 GiB | 1 GPU | Linux, Windows | Linux 0.805, Windows 0.989 | Per second |
| AWS | `g6f.large` to `g6f.4xlarge` | 1/8 to 1/2 of an L4 | 2.79 to 11.18 GiB | **No** | Linux, Windows | Linux 0.202 to 0.950 | Per second |
| AWS | `g7.2xlarge` | NVIDIA RTX PRO 4500 (Blackwell) | 32 GiB | 1 GPU | Linux, Windows | Linux 2.520, Windows 2.888 | Per second |
| AWS | `g4dn.metal` | 8 × T4 | 8 × 16 GiB | Whole machine | Linux, Windows | Linux 7.824 | Per second |
| AWS | `mac2.metal` … `mac-m4pro.metal` | Apple M1 to M4 Pro, M3 Ultra, M4 Max | Shared | Whole Mac (Dedicated Host) | macOS | `mac-m4.metal` about 1.23 (search) | **24 hours minimum** |
| Azure | `NC4as_T4_v3` | Tesla T4 | 16 GB | 1 GPU | Linux, Windows | Linux 0.526, Windows 0.710 | Per minute (not checked) |
| Azure | `NV6ads_A10_v5` … `NV36ads_A10_v5` | 1/6 to 1 of an A10 | 4 to 24 GB | Only `NV36ads` | Linux, Windows | `NV6ads` Linux 0.454, Windows 0.730 | |
| Azure | `NV4as_v4` … | 1/8 to 1 of an AMD MI25 | 2 to 16 GB | | Windows only | Retired on 2026-09-30 | |
| Google Cloud | `g2-standard-4` | NVIDIA L4 | | | Linux, Windows | About 0.71 (search) | |
| Scaleway | Mac mini M4 | Apple M4 | Shared | Whole Mac | macOS | €0.22 (search) | 24 hours minimum (search) |
| Hetzner | GEX45 | RTX PRO 4000 Blackwell SFF | 24 GB | Whole server | Linux | €214 per month, or €0.3429 per hour, plus €209 setup | Monthly server |

AWS and Azure prices are for US East. AWS prices are from the price file of 2026-12-08, Azure prices from the Retail Prices API (their start dates are 2021 to 2022, still valid on 2026-12-09).

**Intel Arc:** no provider of the list rents a machine with an Arc card. Intel's own cloud lists Data Center GPU Max and Flex cards, not Arc (search). One marketplace lists an Arc Pro B70 from a single host (search). An Intel GPU stays out of reach in the cloud.

**Integrated GPUs:** none of the providers offers a machine with an integrated GPU of Intel or AMD. The only integrated GPUs are those of Apple silicon.

## 3. Range of cards

| Wanted | Covered by | Comment |
|---|---|---|
| NVIDIA, several generations | T4 (Turing, same generation as the RTX 2080 Super), A10G and A10 (Ampere), L4 (Ada), RTX PRO 4500 (Blackwell) | All four generations since ray tracing |
| NVIDIA, less than 8 GB | Only parts of a card (`g6f`, `NV6ads_A10_v5`) | These share the card with others, see section 6 |
| NVIDIA, more than 8 GB | Every whole card: 16 to 32 GB | |
| AMD | `g4ad` only (V520, 8 GiB) | RDNA 1, without ray tracing hardware. The AMD cards of Azure are retired |
| Intel Arc, integrated GPUs | Nothing | |
| Apple silicon | GitHub (M1, M2, virtual machines), AWS and Scaleway (whole Mac minis, M1 to M4 Pro) | |

**How far data centre cards stand for players' cards.** Not measured. The T4, A10, A10G and L4 are cards for servers; their clocks and power limits were not on the pages read, and how they compare with desktop cards of the same generation is to be checked. Their numbers should be used to answer "does it run, are the pictures right, did a commit make it slower on this card", not "how fast is it for a player". The RTX 2080 Super at hand and the M5 stay the references for speed that a player would see.

## 4. Platforms and APIs

| API | Where | Real card or virtual? | What has to be checked |
|---|---|---|---|
| Vulkan on Linux | AWS G4dn, G5, G6, G7, G4ad. GitHub GPU runner (Ubuntu). Azure NC T4 | The whole card is passed to the VM in the sizes with "1 GPU". The V520 reports as "MxGPU", AMD's name for a card shared by hardware; with `g4ad.xlarge` one VM has one GPU | Does `wgpu` list the NVIDIA or AMD adapter and not `llvmpipe`? Not tried |
| DirectX 12 on Windows | AWS, Azure, GitHub (Windows GPU runner) | AWS: the Tesla driver runs the card in TCC mode, "dedicated to compute". The GRID and gaming drivers run it in WDDM mode, which "supports both compute and graphics". DirectX is listed only for WDDM. Azure: its driver extension installs CUDA drivers on NCasT4_v3; GRID drivers have to be installed by hand for graphics | **Which driver the Windows GPU runner of GitHub has is not stated.** If it is the CUDA driver in TCC mode, DirectX 12 does not reach the T4 there. First thing to try |
| Vulkan on Windows | Same as above | Same driver question | |
| Metal on macOS | AWS and Scaleway Mac minis (whole machine). GitHub macOS runners (VMs) | The GitHub XLarge runner lists "8 GPU hardware acceleration". Whether Metal in a macOS VM is the GPU of the host and how fast it is was not found on a page | Speed on a GitHub macOS runner, against a whole Mac |

**Surface.** The benchmark, the reference pictures and the GPU tests open no window. `wgpu` needs a surface only for a window, so they do not need one. On Windows, a card in TCC mode has no display at all (see above).

**Ray queries.** The RTX 2080 Super reports them with Vulkan. The T4 is of the same generation, and A10, L4 and RTX PRO 4500 are later; with the NVIDIA Linux driver they are expected to report them too. **Not verified**, and also not with the GRID driver or with DirectX 12. The V520 has no ray tracing hardware; whether its driver reports ray queries is not known.

## 5. Without a display

| Machine | What it needs | Source |
|---|---|---|
| Linux, NVIDIA | A driver with Vulkan. AWS lists Vulkan for all three NVIDIA driver types. No X or Wayland server for the benchmark | AWS NVIDIA drivers |
| Linux, AMD V520 | The AMD driver, on Amazon Linux 2 or Ubuntu 24.04 only. On Ubuntu AWS installs `--usecase=graphics --vulkan=radv` | AWS AMD drivers |
| Windows, NVIDIA | A GRID or gaming driver (WDDM), not Tesla (TCC). On AWS the GRID driver is "available only to AWS customers"; on Azure its license is included for NCasT4_v3 and NVadsA10_v5 | AWS and Azure driver pages |
| Windows license | Included in the hourly price on AWS and Azure (Windows costs $0.18 to $0.28 more per hour in the table) | Price lists |
| macOS | Apple requires a 24-hour minimum for rented Macs (AWS gives this reason). GitHub bills its macOS runners by the minute | AWS Mac page, GitHub pricing |
| A window (`all-features-demo`) | A virtual display. Not checked for any provider; left out of the unattended round | |

## 6. Repeatable numbers

What the pages say about being alone on the hardware:

- **Shared GPU:** `g6f` (1/8 to 1/2 of an L4), `NV*ads_A10_v5` below `NV36ads`, and NVv4 share one card between VMs. Others' work on the same card would change the numbers. **Do not measure speed on them.**
- **Whole GPU, shared host:** `g4dn.xlarge`, `g4ad.xlarge`, `g5.xlarge`, `g6.xlarge` and the GitHub GPU runner have one GPU each, but the CPU and the memory bus belong to a larger host. The benchmark on the RTX 2080 Super did not load the GPU to 100%, so the CPU limits it in part (guess from that measurement), and a busy neighbour on the CPU would show in the numbers.
- **Whole machine:** `g4dn.metal` ($7.82 per hour, eight T4), the Mac minis of AWS and Scaleway, and Hetzner servers.
- **Two machines of the same kind** may differ in clock, cooling and driver build. No page gives numbers for this. GitHub states that each job gets a new VM, so two weekly rounds always run on different machines.

**How much runs differ in the cloud: not known.** No measurement was found, and none was made. The first paid round should measure it: the same commit, ten runs in one machine, and the same on a second machine of the same kind.

Until that is known, the rule of REQ-RND-031 (five runs of each commit in turn, compare medians) is the right one for the cloud as well: both commits on the same machine, in the same round. Numbers of different rounds are not compared with each other.

## 7. Use without a person

| Way | One command? | Secret in the repository | Comment |
|---|---|---|---|
| GitHub-hosted GPU and macOS runners | Yes: a job with `runs-on:` the runner, started by `schedule` or `workflow_dispatch` | None | Larger runners are only for organizations with GitHub Team or Enterprise; the organization has `team`. "Larger runners are billed for public repositories", standard runners are free there |
| Self-hosted runner on a rented VM | A job starts the VM (cloud command line), the VM registers as a just-in-time runner, runs one job and is removed | Cloud credentials | GitHub: "self-hosted runners should almost never be used for public repositories", because a pull request could run code on them. Only safe with jobs that never run code of a pull request (schedule, dispatch by a maintainer) |
| A third-party service that starts AWS machines as runners (for example RunsOn) | Yes | Cloud credentials | Its GPU page lists T4, A10G, L4, L40S and the V520 for Ubuntu only. Price model not read |
| Hetzner monthly server as self-hosted runner | Always on | Runner token | €214 per month plus €209 setup. Too much for a weekly run |

**Time of one round:** not measured. A guess for one machine: about 20 minutes to build in release with 4 vCPUs (not measured), 10 to 15 minutes for the benchmark with five runs each of deferred and forward, a few minutes for tests and pictures. About **one hour per machine** is used for the costs below. Cargo's cache between rounds would shorten the build.

**Blender** for the reference pictures: the references are cached in `target/reference/cache` and drawn again only when a scene changes. They can be drawn once on the machine at hand and given to the cloud round as a stored file, so Blender is not needed there. Not tried.

## 8. The scenes

Intel's samples page: "Downloads are available under the Creative Commons Attribution license." The Sponza base scene is 3.71 GB. The page does not name the version of the license; the measurement of the RTX 2080 Super credits it as CC BY 4.0. A Creative Commons Attribution license allows copying and sharing with credit, so keeping a copy in a private bucket of a cloud provider or in a storage of GitHub (cache or artifact) is allowed. It is still not committed (rule of the issue).

Where it can be kept:

- A private bucket of the cloud provider, in the same region as the machines. Price of the storage not read.
- The cache of GitHub Actions. Its size limit was not read; at 3.71 GB it may not fit.
- Downloaded from Intel in each round. Slow, and depends on Intel's page staying the same.

## 9. Other ways

- **Real phones:** AWS Device Farm rents real phones at $0.17 per device minute, or $250 per month for one unlimited slot. Useful only when the engine runs on phones.
- **Consoles:** no service that rents consoles for this was found. (Console makers are believed to give development kits only to registered developers; not checked.)
- **Players' machines:** the benchmark writes one JSON report that names the machine, GPU and driver. People could run it and send the report; that gives AMD, Intel Arc and integrated GPUs, which the cloud does not. It needs a page that says how, and the scene download. No numbers for this; it costs nothing.
- **GPU marketplaces** (Vast.ai and others) rent consumer cards such as the RTX 4090 for about $0.20 to $0.50 per hour (search). They mostly give a container on someone's machine. Whether Vulkan works there and how quiet those machines are was not checked.

## 10. Proposal

**What:** one round each week, started by `schedule` in a workflow of its own (not on pull requests), and by hand before a release.

| Machine | API | Price per round (1 h) |
|---|---|---|
| GitHub GPU runner, Ubuntu, T4 | Vulkan | $3.12 |
| GitHub GPU runner, Windows, T4 | DirectX 12 and Vulkan, if the driver allows (section 4) | $6.12 |
| GitHub `macos-*-xlarge`, M2 | Metal | $6.12 |
| **Total per round** | | **$15.36** |

At 4.35 weeks per month: **about $67 per month**, with no cloud account and no secret. Rounds shorter than an hour cost less: GitHub bills by the minute.

**Later, for AMD:** AWS `g4ad.xlarge` as a just-in-time self-hosted runner, started only by `schedule`: Linux $0.38 and Windows $0.56 per hour, so about $4 per month for one hour of each per week, plus storage. It needs an AWS account and a secret in the repository: the maintainer's decision.

**Cheaper for NVIDIA:** the same T4 costs $0.53 (Linux) and $0.71 (Windows) per hour on AWS, against $3.12 and $6.12 at GitHub. With an AWS account, the NVIDIA rounds would cost about $5 per month in place of about $40. The price is the account and the secret, and the Windows driver must then be set up by us (GRID or gaming driver).

**Each pull request:** no. Even at GitHub's prices, about $0.25 to $0.50 per pull request for a short run on one machine; and REQ-RND-031 already runs on the machine at hand.

**What stays out of reach:** Intel Arc, integrated GPUs of Intel and AMD, AMD cards with ray tracing, cards of players' sizes and power, consoles. Players' reports (section 9) are the only way to some of these.

### Before money is spent

1. One manual run on the Windows GPU runner of GitHub: does `wgpu` get the T4 with `dx12`, and which driver is installed? If not, DirectX 12 needs AWS or Azure with a GRID driver.
2. On every machine: the adapter that `wgpu` reports, and whether ray queries are offered.
3. Ten runs of the same commit on one machine and on a second machine of the same kind, to know the noise.
4. The time of one round, and whether the Cargo cache shortens it.

### Issues the proposal needs

Not opened by this study; to be opened by the maintainer's choice:

- A trial round on GitHub's GPU and macOS runners (the four checks above). Costs a few dollars.
- A weekly workflow, once the trial is accepted.
- A place for Sponza and the reference cache that the round can read.
- Optional: an AWS account for AMD and cheaper NVIDIA rounds (money and a secret).
- Optional: a page that asks players to run the benchmark and send the report.

## 11. Tried and read

Nothing was tried: no account was opened, no machine was started. Every fact above is from a page read on 2026-12-09, except where it says "search" (only a search result was read) or "guess" or "not known".
