# Sources Not Read

These documents belong to the [sources of the Renderer Record](record-sources.md). No statement in the record rests on these. Documents the maintainer supplies are read and cited in a
later change.

"?" marks what the research did not find out.

### Tried and failed

These documents were looked for and could not be downloaded or read. The maintainer has been asked
to supply them.

| # | Title | Authors | Year | Venue | Address tried | What failed | Needed for |
|---|---|---|---|---|---|---|---|
| 1 | (title names an engine) | G. Wihlidal | 2024 | GDC 2024 | (URL names an engine) | Slide download via the engine vendor's blog post: HTTP 403. GDC Vault recording needs a subscription | Visibility buffer and GPU-driven rendering (materials) |
| 2 | Adventures with Deferred Texturing in Horizon Forbidden West | M. McLaren | 2022 | GDC 2022 | https://www.guerrilla-games.com/read/adventures-with-deferred-texturing-in-horizon-forbidden-west | HTTP 504 (twice) | Visibility buffer and deferred texturing |
| 3 | Triangle Visibility Buffer 2.0 | D. Erler, W. Engel | 2024 | I3D 2024 | web search | Only a video reference found (cited on slide 12 of [Hable 2024](record-sources-e-l.md#hable2024)); no paper or slides located | Visibility buffer and deferred texturing |
| 4 | ? (Render Pipeline Shaders talk) | Z. Chen (AMD) | 2024 | GDC 2024 | web search | Slides not located (only a search-result mention) | Render graphs / frame graphs |
| 5 | (title names an engine) | Y. O'Donnell | 2017 | GDC 2017 | https://www.gdcvault.com/play/1024612 | No PDF on GDC Vault; page shows a login limit. Only the SlideShare transcript was read ([O'Donnell 2017](record-sources-m-z.md#odonnell2017)) | Render graphs / frame graphs |
| 6 | Neural Supersampling for Real-time Rendering | Xiao, Nouri, Chapman, Fix, Lanman, Kaplanyan | 2020 | ACM TOG 39(4), SIGGRAPH 2020 | https://dl.acm.org/doi/pdf/10.1145/3386569.3392376 | HTML page instead of the PDF (checked again 2026-12-22) | Temporal upscaling (origin of neural upsampling) |
| 7 | Speeding up Path Tracing via ORCA (Online Radiance Cache Acceleration) | Greenberg (EA SEED) | 2026 | SIGGRAPH 2026 Advances | https://advances.realtimerendering.com/s2026/content/ORCA%20Siggraph%20r3.4_%20Advances.pptx | Only a 436 MB PPTX exists, no PDF; the PPTX was not read. Abstract seen only on the course page | Ray-traced and hybrid lighting (radiance cache) |
| 8 | Real-Time Polygonal-Light Shading with Linearly Transformed Cosines | E. Heitz, J. Dupuy, S. Hill, D. Neubelt | 2016 | ACM TOG 35(4), SIGGRAPH 2016; DOI 10.1145/2897824.2925895 | https://dl.acm.org/doi/pdf/10.1145/2897824.2925895 ; https://eheitz.github.io/ | ACM returned an HTML page, not the PDF; author site "Site not found". Only the Advances 2016 slides were read | Area lights and light units |
| 9 | Novel aspects of the Adobe Standard Material | P. Kutz, M. Hašan, P. Edmondson | 2021 | ? | web search | No PDF found; known only through Hoffman 2023 and OpenPBR notes | Specular BRDF (origin of the F82-tint form) |
| 10 | PBR Diffuse Lighting for GGX+Smith Microsurfaces | E. Hammon Jr. | 2017 | GDC 2017 | https://gdcvault.com/play/1024478/ | Only the session page found; slides not reachable without an account | Diffuse models |
| 11 | (title names an engine) | S. Hillaire, C. de Rousiers | 2023 | SIGGRAPH 2023 Advances in Real-Time Rendering | https://www.advances.realtimerendering.com/s2023/index.html | Course page lists no file link for the talk | Material models (layered slab material system) |
| 12 | Applying temporal antialiasing and upscaling using MetalFX (sample article) | Apple | 2022 | Apple developer documentation, WWDC22 | https://developer.apple.com/documentation/metalfx/applying-temporal-antialiasing-and-upscaling-using-metalfx | Documentation JSON returned only the header and configuration section; no motion-vector requirements readable | Motion vectors |
| 13 | Variance Shadow Maps | W. Donnelly, A. Lauritzen | 2006 | i3D 2006 | https://www.punkuser.net/vsm/vsm_paper.pdf | DNS: host could not be resolved | Sun shadows |
| 14 | Rendering Antialiased Shadows with Depth Maps | W. Reeves, D. Salesin, R. Cook | 1987 | SIGGRAPH 1987 | https://graphics.pixar.com/library/ShadowMaps/paper.pdf | HTML page, not the PDF | Sun shadows (origin of PCF) |
| 15 | Shadow Mapping: GPU-based Tips and Techniques | J. Isidoro | 2006 | GDC 2006 | https://developer.amd.com/wordpress/media/2012/10/Isidoro-ShadowMapping.pdf | HTML page, not the PDF | Sun shadows (receiver plane depth bias, cited in this engine's `sun_cascades.wgsl`) |
| 16 | Sample Distribution Shadow Maps | A. Lauritzen, M. Salvi, A. Lefohn | 2010 / 2011 | SIGGRAPH 2010 course / i3D 2011 | https://www.intel.com/content/dam/develop/external/us/en/documents/sampledistributionshadowmaps-siggraph2010-notes-183072.pdf | HTTP 403 | Sun shadows (cited in ADR-0117) |
| 17 | Parallel-split shadow maps for large-scale virtual environments | F. Zhang, H. Sun, L. Xu, L. K. Lun | 2006 | VRCIA 2006 | web search (none found open) | No open copy found; only the 2007 GPU Gems chapter was read | Sun shadows (origin of the practical split) |
| 18 | Shadow Techniques from Final Fantasy XVI | S. Fatnassi | 2023 | ? | web search | No copy found | Shadows (projecting caster bounds to limit dynamic shadow work, cited by a 2023 talk) |
| 19 | Screen space point sampled shadows | Kapralos, Hogue, Cowan, Khattak | 2015 | ? | web search | Named by a search summary; not found or read | Screen-space contact shadows (first publication) |
| 20 | The Fog Is Lifting: Volumetric Rendering in Enshrouded (title from the file name) | J. Krause (per the file name) | 2025 | Graphics Programming Conference 2025 | https://static.graphicsprogrammingconference.com/public/2025/slides/the-fog-is-lifting/Krause-the-fog-is-lifting-volumetric-rendering-enshrouded.pdf | curl returned an empty file; WebFetch returned HTTP 404 | Aerial perspective and volumetric fog |
| 21 | ? (REAC 2024 talk by the studio of a 2023 game, referenced in the speaker notes of [Mueller 2026](record-sources-m-z.md#mueller2026)) | ? | 2024 | REAC 2024 | ? (title and URL unknown) | Not located | Volumetric fog (mipping OIT moments to froxel resolution) |
| 22 | Radiance Caching with On-Surface Caches for Real-Time Global Illumination | W. Tatzgern, A. Weinrauch, P. Stadlbauer, J. H. Mueller, M. Winter, M. Steinberger | 2024 | PACMCGIT 7(3); DOI 10.1145/3675382 | https://dl.acm.org/doi/pdf/10.1145/3675382 | HTML page, not the PDF (blocked). Only the HPG slides were read | Alternatives and successors to the probe grid |
| 23 | The Evolution of Real-Time Global Illumination in ... (a mobile game; surfels plus 3D radiance cascades) | T. Ruan (Infold Games) | 2026 | GDC 2026 | https://gdcvault.com/play/1035619/The-Evolution-of-Real-Time | Only the search-result description reached; no slides found; GDC Vault may need an account | Alternatives and successors to the probe grid |
| 24 | Hi-Z Screen-Space Cone-Traced Reflections | Y. Uludag | 2014 | GPU Pro 5, pp. 149-192 (CRC Press) | https://www.oreilly.com/library/view/gpu-pro-5/9781482208641/chapter-39.html (found by search) | No open copy; the O'Reilly preview needs a subscription | Screen-space reflections (origin of Hi-Z SSR and the cone-mip resolve this engine cites) |
| 25 | Practical Realtime Strategies for Accurate Indirect Occlusion (course slides) | J. Jimenez, X. Wu, A. Pesce, A. Jarabo | 2016 | SIGGRAPH 2016 course | https://iryoku.com/downloads/Practical-Realtime-Strategies-for-Accurate-Indirect-Occlusion.pdf | Downloaded PDF damaged ("Invalid XRef entry", no trailer); no text. The Activision memo version was read instead | Ambient and specular occlusion (the version this engine cites) |
| 26 | ? (master's thesis on Vello CPU / sparse strips) | Laurenz Stampfl | 2025 | ETH Zürich master's thesis | https://ethz.ch/content/dam/ethz/special-interest/infk/inst-pls/plf-dam/documents/StudentProjects/MasterTheses/2025-Laurenz-Thesis.pdf | HTML page instead of the PDF | Text and glyph rendering / 2D vector rendering |
| 27 | Colored Stochastic Shadow Maps | McGuire, Enderton | 2011 | i3D 2011 | https://casual-effects.com/research/McGuire2011ColoredShadows/McGuire2011ColoredShadows.pdf | HTML page, not the PDF | Transparency |
| 28 | `FXAA3_11.h` (FXAA 3.11 source with its tuning comments) | NVIDIA | ? | source file | https://raw.githubusercontent.com/NVIDIAGameWorks/GraphicsSamples/master/samples/es3-kepler/FXAA/FXAA3_11.h ; https://raw.githubusercontent.com/NVIDIAGameWorks/D3DSamples/master/samples/FXAA/src/FXAA3_11.h ; .../GraphicsSamples/master/samples/es3-kepler/FXAA/assets/shaders/FXAA3_11.h | 404; empty response; hung (stopped) | Spatial anti-aliasing (this engine's "3.11" claim) |
| 29 | Next Generation Post Processing in Call of Duty: Advanced Warfare (slides) | J. Jimenez | 2014 | SIGGRAPH 2014 Advances | https://www.iryoku.com/downloads/Next-Generation-Post-Processing-in-Call-of-Duty-Advanced-Warfare-v18.pptx ; course copy `s2014/sledgehammer/…-v17.pptx` | Only .pptx offered (407.8 MB, 426 MB), no PDF; the .pptx was not read | Bloom |
| 30 | Real-time ray transfer for lens flare rendering using sparse polynomials | A. Bodonyi, I. Csoba, R. Kunkli | 2024 | The Visual Computer; DOI 10.1007/s00371-024-03625-7 | https://link.springer.com/article/10.1007/s00371-024-03625-7 | Redirected to a Springer login; the PDF URL returned a "Client Challenge" HTML page | Bloom (lens flare) |
| 31 | Bloom (shader pass documentation) | luma.gl | ? | luma.gl documentation | https://luma.gl/docs/api-reference/shadertools/shader-passes/bloom ; https://luma.gl/next/docs/api-reference/shadertools/shader-passes/bloom | Both HTTP 404 (a search snippet's FFT bloom sizes at 1080p are not used) | Bloom |
| 32 | Minimal AgX Implementation | B. Wrensch | 2023 or 2024 (not verified) | Blog post on an engine developer's website | (URL names an engine) | DNS lookup failed (ENOTFOUND) | Tone mapping and display output (source of this engine's AgX polynomial) |
| 33 | Beyond HDR (Japanese) | K. Suzuki, H. Uchimura, K. Yasutomi, Y. Hirota, C. Sugai | 2026 | CEDEC 2026 | https://s3.amazonaws.com/gran-turismo.com/pdi_publications/CEDEC_2026_Beyond_HDR_PUBLIC.pdf | S3 "AccessDenied" | Tone mapping and display output |
| 34 | Real Pixels | G. Ward | 1991 | Graphics Gems II, pp. 80-83 | web search | no open copy found | HDR sky pictures (origin of RGBE) |
| 35 | Efficient Environment Map Rendering Based on Decomposition | Y.-T. Wu | 2024 | Computer Graphics Forum; DOI 10.1111/cgf.15264 | https://kevincosner.github.io/publications/Wu2024EEM/paper.pdf ; https://diglib.eg.org/bitstream/handle/10.1111/cgf15264/06_cgf15264.pdf | 404; HTML page instead of the PDF; item page 403 | HDR sky pictures (splitting a sky into lights) |
| 36 | SkyGAN (conference version) | M. Mirbauer et al. | 2022 | EGSR 2022 | https://diglib.eg.org/bitstream/handle/10.2312/sr20221151/013-022.pdf | HTML page instead of the PDF; the 2024 journal version was read | HDR sky pictures |
| 37 | On the clear sky model of the ESRA (European Solar Radiation Atlas) | C. Rigollier, O. Bauer, L. Wald | 2000 | Solar Energy 68(1) | https://hal.science/hal-00361373 ; two web.archive.org copies | hal.science returned a bot-check page; the archive copies returned HTML, not the paper. The CIBSE Guide A annex that ADR-0040 also names is a paid publication | Sky and its atmosphere tables (the clear-sky model ADR-0040:38 compares the sky's light with) |
| 38 | A Relational Debugging Engine for the Graphics Pipeline (full text) | N. Duca, K. Niski, J. Bilodeau, M. Bolitho, Y. Chen, J. Cohen | 2005 | ACM SIGGRAPH 2005 (ACM TOG 24(3)); DOI 10.1145/1073204.1073213 | a typeset.io copy; university addresses guessed from the authors | The typeset.io copy returned an HTML page; the guessed addresses returned 404. Only the abstract ([Duca et al. 2005](record-sources.md#duca2005)) was read | Debug views (origin of pipeline debugging) |
| 39 | Conservative Morphological Anti-Aliasing 2.0 (whole article) | Intel | 2018 | Intel developer article | https://www.intel.com/content/www/us/en/developer/articles/technical/conservative-morphological-anti-aliasing-20.html | Direct download refused (HTTP 403 "Access Denied"); only Tables 1-2 and the cost sentences were read through the fetch tool ([Intel 2018](record-sources-e-l.md#intel2018)) | Fast smoothing (FXAA) |

### Other limits

1. Console platform documentation (Sony PlayStation 5 / 5 Pro, Microsoft Xbox Series SDK documents) is under
   developer NDA; console figures come from studio talks only.
2. Slide images of [Aldridge 2023](record-sources.md#aldridge2023) (its 13 notes pages were read), and speaker notes and slide images of the .pptx versions of [Narkowicz and Costa 2025](record-sources-m-z.md#narkowicz2025) and [Lempiäinen 2025](record-sources-e-l.md#lempiainen2025) were not seen; slide
   text was read from the PDF or slide XML.
3. Values only in images: performance bars in [Story 2016](record-sources-m-z.md#story2016) and output resolutions in [Lempiäinen 2025](record-sources-e-l.md#lempiainen2025);
   graphs in the decks of [Apers 2024](record-sources.md#apers2024), [Halen et al. 2021](record-sources-e-l.md#halen2021), Tatzgern et al. 2024 (the HPG slides) and [Wijetunga 2024](record-sources-m-z.md#wijetunga2024); the timing table of Ray Tracing Gems ch. 25,
   Fig. 25-31, [Barré-Brisebois et al. 2019](record-sources.md#barrebrisebois2019).
4. First publication of screen-space contact shadows is unknown; the earliest dated statement read is Days Gone,
   2019, via [Aldridge 2023](record-sources.md#aldridge2023).
5. Four web searches found no 2022-2026 paper on local reflection probes, screen-space ray marching or bitmask
   specular occlusion beyond the 2023 bitmask paper ([Therrien et al. 2023](record-sources-m-z.md#therrien2023)): a gap, not a document.

### Named by other sources, not opened

The sources read name these documents; the research did not open them. Documents of this kind that
were read for another page are in the table above and not repeated here.

| Title | Authors | Year | Venue | Named in (record area) |
|---|---|---|---|---|
| Sparse Virtual Textures (talk: video, 118 JPEG slides, text slides in a demo archive at http://silverspaceship.com/src/svt/) | S. Barrett | 2008 | GDC 2008 | architecture (only the author's page, [Barrett 2008](record-sources.md#barrett2008), was read) |
| Rearchitecting Spatiotemporal Resampling for Production | Wyman, Panteleev | 2021 | HPG 2021 | architecture (cited by [Wyman et al. 2023](record-sources-m-z.md#wyman2023), [Lin et al. 2026](record-sources-e-l.md#lin2026), [Narkowicz and Costa 2025](record-sources-m-z.md#narkowicz2025)) |
| Importance Sampling of Many Lights with Adaptive Tree Splitting | Conty Estevez, Kulla | 2018 | ? | architecture (cited by [Bitterli et al. 2020](record-sources.md#bitterli2020), [Tokuyoshi et al. 2024](record-sources-m-z.md#tokuyoshi2024-light-sampling)) |
| Radiance Caching for Real-Time Global Illumination | D. Wright | 2021 | SIGGRAPH 2021 Advances | architecture (as "Wright 2021, screen-space radiance caching", cited by [Sousa 2025](record-sources-m-z.md#sousa2025)); indirect light (predecessor of [Wright et al. 2022](record-sources-m-z.md#wright2022), cited in [Sousa 2025](record-sources-m-z.md#sousa2025)) |
| Your guide to Metal ray tracing | Apple | 2023 | WWDC | architecture (listed alongside [Apple n.d.](record-sources.md#applend)) |
| Maximize your Metal ray tracing performance | Apple | 2022 | WWDC | architecture (listed alongside [Apple n.d.](record-sources.md#applend)) |
| ? | Schlick | 1994 | CGF 13(3) | shading and lights |
| ? | Trowbridge, Reitz | 1975 | ? | shading and lights |
| ? | Oren, Nayar | 1994 | ? | shading and lights |
| ? | Fujii | 2013 | ? | shading and lights |
| ? | Kelemen, Szirmay-Kalos | 2001 | ? | shading and lights |
| Multiple-scattering microfacet BSDFs with the Smith model | Heitz, Hanika, d'Eon, Dachsbacher | 2016 | ACM TOG 35(4) | shading and lights |
| Real-Time Line- and Disk-Light Shading with LTC | Heitz, Hill | 2017 | ? | shading and lights |
| Efficient Rendering of Layered Materials using an Atomic Decomposition with Statistical Operators | Belcour | 2018 | ? | shading and lights |
| Production Friendly Microfacet Sheen BRDF | Conty, Kulla | 2017 | ? | shading and lights |
| Material advances in … (game title not recorded by the research) | Chan | 2018 | ? | shading and lights |
| Enterprise PBR Shading Model specification | ? | ? | ? | shading and lights |
| ? (octahedral normal vectors) | Meyer et al. | 2010 | ? | surfaces |
| ? (reverse reprojection) | Scherzer, Jeschke, Wimmer | 2007 | ? | surfaces |
| Practical Clustered Shading | Persson | 2013 | ? | surfaces |
| ? (96-bit G-buffer) | Tatarchuk et al. | 2013 | ? | surfaces |
| ? (thesis) | Meyer | 2012 | ? | surfaces |
| Implementing Virtual Shadow Maps [SRH24] | M. Sakmary et al. | 2024-2025 | ? | shadows (cited in the 2025 thesis as a published version; not located) |
| Resolution Matched Virtual Shadow Maps | M. Sakmary | 2024-2025 | ? | shadows (cited in the 2025 thesis as a published version; not located) |
| ? (the repo's fog origin) | Wenzel | 2006 | ? | sky and air |
| ? (the repo's filtered importance sampling origin) | Křivánek, Colbert | 2008 | ? | sky and air |
| ? (spectral precomputed atmospheres) | Elek | 2009 | ? | sky and air |
| ? (spectral precomputed atmospheres) | Elek, Kmoch | 2010 | ? | sky and air |
| ? (SIGGRAPH course slides) | Hillaire | 2020 | SIGGRAPH 2020 course | sky and air |
| ? (Prague sky model paper; only its summary inside [Vévoda et al. 2022](record-sources-m-z.md#vevoda2022) was read) | ? | 2021 | ? | sky and air |
| ? (surfel-based radiance cascades) | Coppen | 2025 | ? | indirect light (cited in [Freeman et al. 2026](record-sources-e-l.md#freeman2026)) |
| ? (3D radiance cascades shadertoy) | Mathis | 2024 | Shadertoy | indirect light (cited in [Freeman et al. 2026](record-sources-e-l.md#freeman2026)) |
| Real-Time Global Illumination using Precomputed Light Field Probes | M. McGuire, M. Mara, D. Nowrouzezahrai, D. Luebke | 2017 | i3D 2017 | indirect light (origin of DDGI's visibility) |
| On fast Construction of SAH-based Bounding Volume Hierarchies | I. Wald | 2007 | IEEE Symposium on Interactive Ray Tracing | indirect light (cited by this engine's BVH code) |
| Reflections and Volumetrics of … (game title not recorded by the research) | M. Valient | 2014 | SIGGRAPH Advances | reflections and occlusion (known only through [Stachowiak 2015](record-sources-m-z.md#stachowiak2015), slides 12-16) |
| AMD FidelityFX Reflections Denoiser documentation | AMD | 2020-2025 | GPUOpen | reflections and occlusion (not attempted: denoisers were researched for the architecture page) |
| Sort-Independent Alpha Blending | Meshkin | 2007 | GDC 2007 | transparency, sprites and text |
| Compositing Digital Images | Porter, Duff | 1984 | SIGGRAPH 1984 | transparency, sprites and text |
| Adaptive Transparency | Salvi, Montgomery, Lefohn | 2011 | HPG 2011 | transparency, sprites and text |
| Multi-Layer Alpha Blending | Salvi, Vaidyanathan | 2014 | i3D 2014 | transparency, sprites and text |
| Moment Transparency | Sharpe | 2018 | HPG 2018 | transparency, sprites and text |
| Exploring and Expanding the Continuum of OIT Algorithms | Wyman | 2016 | HPG 2016 | transparency, sprites and text |
| A Survey of Multifragment Rendering | Vasilakis et al. | 2020 | Eurographics 2020 STAR | transparency, sprites and text |
| Practical Order Independent Transparency | Köhler | 2016 | ? | transparency, sprites and text |
| Improved Moment Shadow Maps for Translucent Occluders, Soft Shadows and Single Scattering | Peters, Münstermann, Wetzstein, Klein | 2017 | JCGT 6(1) | transparency, sprites and text |
| Multi-fragment effects on the GPU using the k-buffer | Bavoil et al. | 2007 | i3D 2007 | transparency, sprites and text |
| Resolution Independent Curve Rendering Using Programmable Graphics Hardware | Loop, Blinn | 2005 | SIGGRAPH 2005 | transparency, sprites and text |
| Adaptively Sampled Distance Fields | Frisken et al. | 2000 | SIGGRAPH 2000 | transparency, sprites and text |
| Improved Corners with Multi-Channel Signed Distance Fields | Chlumský, Sloup, Šimeček | 2018 | CGF | transparency, sprites and text |
| ? (blog posts on manual texture filtering for pixelated games) | Santos | 2014 | blog | transparency, sprites and text |
| Shiny Pixels and Beyond: Real-Time Raytracing at SEED | SEED | 2018 | GDC 2018 | transparency, sprites and text (only on SlideShare, in a deck format that could not be read there) |
| Handling Translucency with Real-Time Ray Tracing | ? | 2021 | Ray Tracing Gems II | transparency, sprites and text (not attempted; would be the primary source for ray-traced transparency) |
| Amortized Supersampling | Yang, Nehab, Sander et al. | 2009 | ACM TOG 28(5) | post-processing and display (origin of exponential accumulation and per-pixel count) |
| Morphological Antialiasing | Reshetov | 2009 | HPG 2009 | post-processing and display |
| FidelityFX Super Resolution 2.0 | Riley, Arcila | 2022 | GDC 2022 | post-processing and display |
| Adaptive Temporal Antialiasing | Marrs et al. | 2018 | HPG 2018 | post-processing and display |
| SMPTE ST 2084 | SMPTE | ? | standard (paywalled) | post-processing and display (not attempted; BT.2100-3 Table 4 was used for the PQ constants) |
| Practical HDR and Wide Color Techniques in Gran Turismo SPORT | Uchimura, Suzuki | 2018 | SIGGRAPH Asia 2018 course | post-processing and display |
| ? (ACES fit) | Hill | 2016 | ? | post-processing and display |
| ? (NVIDIA HDR talk) | Hart | 2018 | GDC 2018 | post-processing and display (the URL found carries an expiring token) |
