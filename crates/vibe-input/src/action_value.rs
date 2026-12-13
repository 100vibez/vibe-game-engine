//! The value of an action: from keys and buttons (REQ-INPUT-009) and from the motion of the
//! mouse (REQ-INPUT-010).

use crate::{InputActions, InputBinding, KeyCode, Keyboard, Mouse, Touches};

impl InputActions {
    /// The value of an action in one dimension: the x of [`Self::vector`].
    ///
    /// An action of two keys (`with_axis`) gives -1, 0 or 1; a button gives 1 while it is
    /// down; the motion of the mouse gives its motion to the right.
    #[must_use]
    pub fn axis(&self, name: &str, keyboard: &Keyboard, mouse: &Mouse, touches: &Touches) -> f32 {
        self.vector(name, keyboard, mouse, touches).0
    }

    /// The value of an action in two dimensions, x to the right and y up.
    ///
    /// The values of the keys, buttons and touch of the action are added, and a sum that is
    /// longer than 1 is shortened to 1. So two bindings of the same direction, such as W and
    /// the up arrow, do not move faster than one. The motion of the mouse is added to that,
    /// with no limit. An action that was not added has the value (0, 0).
    #[must_use]
    pub fn vector(
        &self,
        name: &str,
        keyboard: &Keyboard,
        mouse: &Mouse,
        touches: &Touches,
    ) -> (f32, f32) {
        let Some(action) = self.actions.get(name) else {
            return (0.0, 0.0);
        };
        let mut keys = (0.0, 0.0);
        let mut motion = (0.0, 0.0);
        for binding in &action.bindings {
            if let InputBinding::MouseMotion {
                sensitivity,
                invert_y,
            } = *binding
            {
                let (x, y) = mouse_motion(mouse, sensitivity, invert_y);
                motion = (motion.0 + x, motion.1 + y);
            } else {
                let (x, y) = key_value(binding, keyboard, mouse, touches);
                keys = (keys.0 + x, keys.1 + y);
            }
        }
        let keys = at_most_one(keys);
        (keys.0 + motion.0, keys.1 + motion.1)
    }
}

/// The value of a binding that is not the motion of the mouse.
fn key_value(
    binding: &InputBinding,
    keyboard: &Keyboard,
    mouse: &Mouse,
    touches: &Touches,
) -> (f32, f32) {
    let down = |key: KeyCode| if keyboard.pressed(key) { 1.0 } else { 0.0 };
    let button = |pressed: bool| if pressed { (1.0, 0.0) } else { (0.0, 0.0) };
    match *binding {
        InputBinding::Key(key) => button(keyboard.pressed(key)),
        InputBinding::MouseButton(mouse_button) => button(mouse.pressed(mouse_button)),
        InputBinding::Touch => button(touches.is_touching()),
        InputBinding::Axis { negative, positive } => (down(positive) - down(negative), 0.0),
        InputBinding::Vector {
            up,
            down: down_key,
            left,
            right,
        } => at_most_one((down(right) - down(left), down(up) - down(down_key))),
        InputBinding::MouseMotion { .. } => (0.0, 0.0),
    }
}

/// The motion of the mouse in this frame times a sensitivity, with y up.
fn mouse_motion(mouse: &Mouse, sensitivity: f32, invert_y: bool) -> (f32, f32) {
    let (x, down) = mouse.raw_delta();
    let up = if invert_y { down } else { -down };
    (x * sensitivity, up * sensitivity)
}

/// The value, shortened to length 1 when it is longer.
fn at_most_one((x, y): (f32, f32)) -> (f32, f32) {
    let length = x.hypot(y);
    if length > 1.0 {
        (x / length, y / length)
    } else {
        (x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ActionBindings, MouseButton};
    use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Space, A, D, S, W};

    /// The input state of one frame, and the actions of a first-person game.
    struct Frame {
        actions: InputActions,
        keyboard: Keyboard,
        mouse: Mouse,
        touches: Touches,
    }

    impl Frame {
        fn new() -> Self {
            let mut actions = InputActions::new();
            actions.add_action("Turn", ActionBindings::new().with_axis(A, D));
            actions.add_action("Move", ActionBindings::new().with_vector(W, S, A, D));
            actions.add_action("Look", ActionBindings::new().with_mouse_motion(0.5));
            Self {
                actions,
                keyboard: Keyboard::new(),
                mouse: Mouse::new(),
                touches: Touches::new(),
            }
        }

        fn press(&mut self, keys: &[KeyCode]) -> &mut Self {
            self.keyboard.clear_just_states();
            for &key in keys {
                self.keyboard.process_key_event(key, true);
            }
            self
        }

        fn release_all(&mut self) -> &mut Self {
            self.keyboard.release_all();
            self
        }

        fn axis(&self, name: &str) -> f32 {
            let Self {
                actions,
                keyboard,
                mouse,
                touches,
            } = self;
            actions.axis(name, keyboard, mouse, touches)
        }

        fn vector(&self, name: &str) -> (f32, f32) {
            let Self {
                actions,
                keyboard,
                mouse,
                touches,
            } = self;
            actions.vector(name, keyboard, mouse, touches)
        }
    }

    fn assert_near((x, y): (f32, f32), (ex, ey): (f32, f32)) {
        assert!((x - ex).abs() < 1e-6 && (y - ey).abs() < 1e-6, "({x}, {y})");
    }

    #[test]
    fn req_input_009_two_keys_give_an_axis_from_minus_one_to_one() {
        let mut frame = Frame::new();
        assert_eq!(frame.axis("Turn"), 0.0);
        assert_eq!(frame.press(&[D]).axis("Turn"), 1.0);
        assert_eq!(frame.release_all().press(&[A]).axis("Turn"), -1.0);
        assert_eq!(frame.press(&[D]).axis("Turn"), 0.0, "both keys");
        assert_eq!(frame.vector("Turn"), (0.0, 0.0));
    }

    #[test]
    fn req_input_009_four_keys_give_a_vector_with_a_diagonal_of_length_one() {
        let mut frame = Frame::new();
        assert_eq!(frame.vector("Move"), (0.0, 0.0));
        assert_eq!(frame.press(&[W]).vector("Move"), (0.0, 1.0));
        assert_eq!(frame.release_all().press(&[S]).vector("Move"), (0.0, -1.0));
        assert_eq!(frame.release_all().press(&[A]).vector("Move"), (-1.0, 0.0));

        let diagonal = frame.release_all().press(&[W, D]).vector("Move");
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert_near(diagonal, (half, half));
        assert_near((diagonal.0.hypot(diagonal.1), 0.0), (1.0, 0.0));

        assert_eq!(frame.press(&[S, A]).vector("Move"), (0.0, 0.0), "all four");
        assert_eq!(frame.axis("Move"), 0.0);
    }

    #[test]
    fn req_input_009_a_button_gives_one_while_it_is_down() {
        let mut frame = Frame::new();
        let bindings = ActionBindings::new()
            .with_key(Space)
            .with_mouse_button(MouseButton::Left)
            .with_touch();
        frame.actions.add_action("Jump", bindings);
        assert_eq!(frame.vector("Jump"), (0.0, 0.0));
        assert_eq!(frame.press(&[Space]).vector("Jump"), (1.0, 0.0));
        frame.release_all();
        frame.mouse.process_button(MouseButton::Left, true);
        assert_eq!(frame.axis("Jump"), 1.0);
        frame.mouse.release_all();
        frame
            .touches
            .process_touch(1, (5.0, 5.0), crate::TouchPhase::Started);
        assert_eq!(frame.axis("Jump"), 1.0);
    }

    #[test]
    fn req_input_009_the_keys_of_an_action_together_give_at_most_one() {
        let mut frame = Frame::new();
        let bindings = ActionBindings::new()
            .with_vector(W, S, A, D)
            .with_vector(ArrowUp, ArrowDown, ArrowLeft, ArrowRight)
            .with_key(Space);
        frame.actions.add_action("Move", bindings);
        assert_eq!(frame.press(&[W, ArrowUp]).vector("Move"), (0.0, 1.0));

        let length = |(x, y): (f32, f32)| x.hypot(y);
        let all = frame.press(&[D, ArrowRight, Space]).vector("Move");
        assert!((length(all) - 1.0).abs() < 1e-6, "{all:?}");
    }

    #[test]
    fn req_input_009_keys_of_a_value_do_not_make_the_action_pressed() {
        let mut frame = Frame::new();
        frame.press(&[W, D]);
        frame.mouse.process_raw_motion(3.0, 0.0);
        let Frame {
            actions,
            keyboard,
            mouse,
            touches,
        } = &frame;
        for name in ["Turn", "Move", "Look"] {
            assert!(!actions.pressed(name, keyboard, mouse, touches), "{name}");
            assert!(
                !actions.just_pressed(name, keyboard, mouse, touches),
                "{name}"
            );
        }
        assert!(InputBinding::Key(W).is_button());
        assert!(!InputBinding::Axis {
            negative: A,
            positive: D
        }
        .is_button());
    }

    #[test]
    fn req_input_009_an_action_that_was_not_added_has_no_value() {
        let mut frame = Frame::new();
        frame.press(&[W, Space]);
        assert_eq!(frame.vector("Missing"), (0.0, 0.0));
        assert_eq!(frame.axis("Missing"), 0.0);
    }

    #[test]
    fn req_input_010_the_motion_of_the_mouse_times_the_sensitivity_with_y_up() {
        let mut frame = Frame::new();
        // The cursor moves too, but only the motion of the device counts.
        frame.mouse.process_motion(100.0, 100.0);
        frame.mouse.process_motion(150.0, 150.0);
        frame.mouse.process_raw_motion(6.0, -2.0);
        frame.mouse.process_raw_motion(4.0, -2.0);
        assert_eq!(frame.vector("Look"), (5.0, 2.0));

        let inverted = ActionBindings {
            bindings: vec![InputBinding::MouseMotion {
                sensitivity: 0.5,
                invert_y: true,
            }],
        };
        frame.actions.add_action("Look", inverted);
        assert_eq!(frame.vector("Look"), (5.0, -2.0));

        frame.mouse.clear_frame_state();
        assert_eq!(frame.vector("Look"), (0.0, 0.0), "the next frame");
    }

    #[test]
    fn req_input_010_the_motion_of_the_mouse_has_no_limit_and_adds_to_the_keys() {
        let mut frame = Frame::new();
        let bindings = ActionBindings::new()
            .with_mouse_motion(2.0)
            .with_vector(ArrowUp, ArrowDown, ArrowLeft, ArrowRight);
        frame.actions.add_action("Look", bindings);
        frame.mouse.process_raw_motion(300.0, 0.0);
        assert_eq!(frame.vector("Look"), (600.0, 0.0));
        assert_eq!(frame.press(&[ArrowUp]).vector("Look"), (600.0, 1.0));
    }
}
