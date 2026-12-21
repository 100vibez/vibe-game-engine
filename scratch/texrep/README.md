# Scratch prototype for #765 (not merged)

Measures the candidates of `devlog/research/study-texture-repeats.md` on a full-screen plane.

    cargo run --release -- quality ../../assets/textures out
    cargo run --release -- timing ../../assets/textures out

Run GPU work alone on the machine. Results go to `out/quality.txt` and `out/timing.txt`.
