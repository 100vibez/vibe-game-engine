# Sound files of the tests

`tone.ogg` (3.8 KB): 0.25 s of a 440 Hz sine with an amplitude of 0.5, mono, 22,050 samples per second, Ogg Vorbis. It was made for these tests on 2026-12-13 with libsndfile 1.2.2, through the Python package `soundfile`:

```python
import numpy as np, soundfile as sf
rate = 22050
t = np.arange(rate // 4) / rate
sf.write("tone.ogg", (0.5 * np.sin(2 * np.pi * 440 * t)).astype("float32"), rate,
         format="OGG", subtype="VORBIS")
```

The WAV files of the tests are written by the tests themselves (`common/mod.rs`).
