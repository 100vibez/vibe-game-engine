//! A grey kart on a track that is made from a line.
//!
//! The track is the `Road` of the engine, swept from the table of its centre line. The kart
//! is a `Vehicle` of the engine with the numbers of its build sheet. This program adds what
//! belongs to a game: the keys, the rules of the kart (how fast, how far the wheels turn at
//! a speed, the drift), the camera behind it, the gates and the clock.

pub mod autopilot;
pub mod chase;
pub mod dress;
pub mod driver;
pub mod driving;
pub mod exact;
pub mod film;
pub mod game;
pub mod kart;
pub mod kit;
pub mod shown;
pub mod sim;
pub mod survey;
pub mod track;
