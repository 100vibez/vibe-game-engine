//! Which views the program offers, and the judgement of the one that is not ready.

use copper_cut::views::{by_key, by_setting, View};
use vibe_engine::prelude::*;

/// Whether a key or a setting of the program chooses a view: every key there is, pressed in each
/// view, and the numbers that a film can be asked for.
pub fn is_offered(view: View) -> bool {
    let by_a_key = KeyCode::ALL.iter().any(|key| {
        let mut keyboard = Keyboard::new();
        keyboard.process_key_event(*key, true);
        let mut from = View::ROUND.into_iter().chain([View::COMING]);
        from.any(|now| by_key(&keyboard, now) == Some(view))
    });
    let mut settings = (0..=20)
        .map(|number| Some(number.to_string()))
        .chain([None]);
    let by_a_setting = settings.any(|number| {
        [false, true]
            .iter()
            .any(|is_seat| by_setting(number.as_deref(), *is_seat) == view)
    });
    by_a_key || by_a_setting
}

/// Judges the view that is coming by its faults in the scrapes. With faults nothing may choose
/// it. Without any it has kept the limits of the others, and it goes into the round.
pub fn judge_the_coming(faults: usize) {
    let is_offered = is_offered(View::COMING);
    println!("the view that is coming: {faults} faults, offered: {is_offered}");
    assert_eq!(
        is_offered,
        faults == 0,
        "{:?} has {faults} faults. With faults no key and no setting may choose it, without any \
         it goes to the end of `View::ROUND`",
        View::COMING
    );
}
