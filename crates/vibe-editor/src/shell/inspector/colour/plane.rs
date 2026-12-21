//! Saturation/value plane and hue strip for straight RGB, independent of opacity.
use egui::{ecolor::Hsva, pos2, vec2, Color32, Mesh, Rect, Sense, Ui};

fn gradient(ui: &Ui, rect: Rect, corners: [Color32; 4]) {
    let mut mesh = Mesh::default();
    let points = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for (p, c) in points.into_iter().zip(corners) {
        mesh.colored_vertex(p, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(mesh);
}

fn hue(ui: &mut Ui, colour: &mut Hsva) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(288., 18.), Sense::click_and_drag());
    let response = response.accessible_name("Hue");
    let at = |i: u8| Color32::from(Hsva::new(f32::from(i) / 6., 1., 1., 1.));
    for i in 0..6 {
        let min = pos2(r.left() + f32::from(i) * 48., r.top());
        gradient(
            ui,
            Rect::from_min_size(min, vec2(48., r.height())),
            [at(i), at(i + 1), at(i + 1), at(i)],
        );
    }
    let pointer = response.interact_pointer_pos();
    if let Some(p) = pointer {
        colour.h = ((p.x - r.left()) / r.width()).clamp(0., 1.);
    }
    ui.painter().circle_stroke(
        pos2(r.left() + colour.h * r.width(), r.center().y),
        6.,
        (2., Color32::WHITE),
    );
    pointer.is_some()
}

pub(super) fn show(ui: &mut Ui, items: &[f64], drag: Option<uuid::Uuid>) -> Option<[f64; 3]> {
    #[allow(clippy::cast_possible_truncation)]
    let mut colour = Hsva::from_rgb(std::array::from_fn(|i| items[i] as f32));
    let id = ui.make_persistent_id(("hue", drag));
    if colour.s == 0. {
        colour.h = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or_default();
    }
    let changed = hue(ui, &mut colour);
    ui.data_mut(|d| d.insert_temp(id, colour.h));
    let (r, response) = ui.allocate_exact_size(vec2(288., 120.), Sense::click_and_drag());
    let response = response.accessible_name("Saturation and brightness");
    let full = Color32::from(Hsva::new(colour.h, 1., 1., 1.));
    gradient(ui, r, [Color32::WHITE, full, full, Color32::WHITE]);
    gradient(
        ui,
        r,
        [
            Color32::TRANSPARENT,
            Color32::TRANSPARENT,
            Color32::BLACK,
            Color32::BLACK,
        ],
    );
    let pointer = response.interact_pointer_pos();
    if let Some(p) = pointer {
        colour.s = ((p.x - r.left()) / r.width()).clamp(0., 1.);
        colour.v = (1. - (p.y - r.top()) / r.height()).clamp(0., 1.);
    }
    let centre = pos2(
        r.left() + r.width() * colour.s,
        r.bottom() - r.height() * colour.v,
    );
    ui.painter().circle_stroke(centre, 5., (2., Color32::BLACK));
    ui.painter().circle_stroke(centre, 4., (1., Color32::WHITE));
    (changed || pointer.is_some()).then(|| colour.to_rgb().map(f64::from))
}
