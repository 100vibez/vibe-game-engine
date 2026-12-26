// Sharpening of the picture (REQ-RND-135, ADR-0207), for tone mapping.
//
// The weight and its limits are those of RCAS (Robust Contrast Adaptive Sharpening) of AMD
// FidelityFX Super Resolution 1.0, `ffx_fsr1.h`, written anew in WGSL and changed: it works on the
// brightness of light that is squeezed before and spread after, and the result has a limit above
// white. By colour, as the source has it, the picture is as good and takes twice as long.
//
// Copyright (c) 2021 Advanced Micro Devices, Inc. All rights reserved.
//
// Permission is hereby granted, free of charge, to any person obtaining a copy of this software
// and associated documentation files (the "Software"), to deal in the Software without
// restriction, including without limitation the rights to use, copy, modify, merge, publish,
// distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the
// Software is furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all copies or
// substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING
// BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
// NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
// DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

// The most that each of the four neighbours is taken away: a quarter would divide by 0, and near it
// the picture looks unnatural.
const MOST_SHARPENED: f32 = 0.1875;
// Up to here a pixel can get brighter than the five that are read, in squeezed light: 9 times white.
const BRIGHT_ENOUGH: f32 = 0.9;

/// The brightness of exposed light in the range of the display, about as the eye sees its steps.
fn squeezed_light(light: vec3<f32>, exposure: f32) -> f32 {
    let bright = exposure * max(luminance(light), 0.0);
    return sqrt(bright / (1.0 + bright));
}

/// The same for a pixel of the picture.
fn squeezed_at(place: vec2<i32>, exposure: f32) -> f32 {
    return squeezed_light(textureLoad(hdr_texture, place, 0).rgb, exposure);
}

/// The light of a pixel, with more contrast to the four beside it. `strength` is from 0 to 1.
fn sharpened(light: vec3<f32>, pixel: vec2<i32>, exposure: f32, strength: f32) -> vec3<f32> {
    if strength <= 0.0 || exposure <= 0.0 {
        return light;
    }
    let before = max(pixel - 1, vec2<i32>(0));
    let after = min(pixel + 1, vec2<i32>(textureDimensions(hdr_texture)) - 1);
    let middle = squeezed_light(light, exposure);
    let above = squeezed_at(vec2<i32>(pixel.x, before.y), exposure);
    let left = squeezed_at(vec2<i32>(before.x, pixel.y), exposure);
    let right = squeezed_at(vec2<i32>(after.x, pixel.y), exposure);
    let below = squeezed_at(vec2<i32>(pixel.x, after.y), exposure);
    let least = min(min(above, left), min(right, below));
    let most = max(max(above, left), max(right, below));

    // The weight with which the result reaches 0, and that with which it reaches 1.
    let to_black = min(least, middle) / max(4.0 * most, 1e-6);
    let to_white = (1.0 - max(most, middle)) / max(4.0 - 4.0 * least, 1e-6);
    let weight = strength * clamp(min(to_black, to_white), 0.0, MOST_SHARPENED);
    let sum = middle - weight * (above + left + right + below);
    let sharp = max(sum / (1.0 - 4.0 * weight), 0.0);

    // Back to light. A value of 1 would be light without end. The colour is scaled, so that its hue
    // stays.
    let brightest = max(most, middle);
    let held = min(sharp * sharp, max(BRIGHT_ENOUGH, brightest * brightest));
    let was = middle * middle;
    return light * (held * (1.0 - was) / max(was * (1.0 - held), 1e-9));
}
