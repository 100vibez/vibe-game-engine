//! The loop of a game that the editor plays in its Viewport: it runs the frames of the app
//! without a window, as the editor's messages allow (REQ-CORE-019, REQ-INPUT-019), until the
//! editor closes the channel or the game asks to end (REQ-CORE-024).

use std::time::Duration;

use vibe_core::ecs::World;
use vibe_core::{App, CursorGrab, InputGate, WindowReport};
use vibe_renderer::RenderChoices;

use super::chosen::ChosenSender;
use super::edits::Edits;
use super::frames::FrameSender;
use super::in_editor::PlayInEditor;
use super::rereads::Rereads;
use super::sight::all_places;
use super::{link, Link, Received, ToEditor, ToGame, EDITOR_CHANNEL};
use crate::render::{RenderConfigResource, RenderState};

mod startup_failure;

/// How long the loop waits for a message while it may not draw, before it looks again.
const WAIT: Duration = Duration::from_millis(100);

/// How long the loop waits for a message after a frame that drew nothing, such as the first,
/// which makes the renderer; so that a renderer that cannot draw does not keep a core busy.
const WAIT_AFTER_NOTHING: Duration = Duration::from_millis(10);

/// How long the loop waits for the GPU, and then for the editor, in turns, while it may not
/// start a frame and frames are being read back.
const STEP: Duration = Duration::from_millis(1);

/// Runs `app`: for the editor, when [`EDITOR_CHANNEL`] names its channel, or in a window of
/// its own.
pub(crate) fn run_app(app: App) {
    let failure = app
        .world()
        .get_resource::<crate::render::GraphicsFailure>()
        .cloned();
    let title = app
        .world()
        .get_resource::<vibe_core::WindowConfig>()
        .map(|config| config.title.clone())
        .unwrap_or_default();
    let channel = std::env::var(EDITOR_CHANNEL)
        .ok()
        .filter(|value| !value.trim().is_empty());
    let standalone = channel.is_none() && std::env::var_os(crate::REPORT_SHOWN).is_none();
    match channel {
        Some(channel) => run(app, &channel),
        None => app.run(),
    }
    if failure.is_some_and(|failure| failure.0.get().is_some()) {
        startup_failure::report(&title, standalone);
        std::process::exit(1);
    }
}

/// Runs `app` for the editor at the other end of `variable`, the value of
/// [`EDITOR_CHANNEL`], without a window, until the editor closes the channel or the game asks
/// to end. A game that cannot reach the editor ends the process with the exit code 1.
fn run(app: App, variable: &str) {
    let link = match Link::connect(variable) {
        Ok(link) => link,
        Err(error) => {
            eprintln!("The game cannot reach the editor ({EDITOR_CHANNEL}): {error}");
            std::process::exit(1);
        }
    };
    log::info!("Playing in the editor's Viewport");
    let key = link::split(variable).map_or("", |(_, key)| key.trim());
    run_with(app, link, Box::new(ChosenSender::new(key)));
}

/// Runs `app` over `link`, with frames of `sender`, until the channel closes or a system of
/// the game asks to end (REQ-CORE-024). The game then ends, and the editor leaves Play, as
/// it does when a game in a window of its own ends.
pub(super) fn run_with(
    mut app: App,
    mut link: Link<ToEditor, ToGame>,
    sender: Box<dyn FrameSender>,
) {
    app.insert_resource(PlayInEditor::new(sender));
    let mut player = Player::default();
    while player.step(&mut app, &mut link) {}
    if app.end_asked() {
        log::info!("The game asked to end");
    } else {
        log::info!("The editor closed the channel");
    }
}

/// What the loop keeps from one frame to the next.
#[derive(Default)]
pub(super) struct Player {
    /// Lets the input through as the window loop does, with the focus that the editor says.
    gate: InputGate,
    /// Whether the editor was told that the game holds the pointer.
    held: bool,
    /// Whether the last frame drew nothing.
    idle: bool,
    /// The edits of the scene that wait for the first frame, and the entities told missing.
    edits: Edits,
    /// The files of assets that are being read again.
    rereads: Rereads,
}

impl Player {
    /// Hands the frames that are in place to the editor, takes the messages that came, and
    /// runs a frame when the game may start one. Returns `false` once the channel is closed,
    /// or after the frame in which a system asked to end.
    ///
    /// The GPU reads a frame back while the game runs its next frame. While the game may not
    /// start a frame, the loop waits for the GPU and for the editor in turns.
    fn step(&mut self, app: &mut App, link: &mut Link<ToEditor, ToGame>) -> bool {
        let may_draw = play(app.world()).may_draw();
        let gpu_wait = if may_draw { Duration::ZERO } else { STEP };
        collect(app.world_mut(), gpu_wait);
        if !self.send_news(app.world_mut(), link) {
            return false;
        }
        let play_now = play(app.world());
        let wait = match (play_now.may_draw(), play_now.reading_back()) {
            (true, _) if self.idle => WAIT_AFTER_NOTHING,
            (true, _) => Duration::ZERO,
            // The GPU and the editor are waited for in turns, so that neither is missed.
            (false, true) => STEP,
            (false, false) => WAIT,
        };
        let mut received = link.receive(wait);
        loop {
            match received {
                Received::Message(message) => self.apply(app.world_mut(), message),
                Received::Nothing => break,
                Received::Closed => return false,
            }
            received = link.try_receive();
        }
        self.rereads.take(app.world_mut());
        if !play(app.world()).may_draw() {
            return true;
        }
        let started = play(app.world()).started;
        self.update(app);
        self.idle = play(app.world()).started == started;
        self.send_news(app.world_mut(), link) && !app.end_asked()
    }

    /// Runs a frame of the app. The first spawns the scene of Play, and then the edits that
    /// came before it are put on the world.
    pub(super) fn update(&mut self, app: &mut App) {
        app.update();
        self.edits.frame_ran(app.world_mut());
    }

    /// The files that the loop reads again, for the tests.
    #[cfg(test)]
    pub(super) fn rereads(&mut self) -> &mut Rereads {
        &mut self.rereads
    }

    /// The edits of the scene that the loop follows, for the tests.
    #[cfg(test)]
    pub(super) fn edits(&mut self) -> &mut Edits {
        &mut self.edits
    }

    /// Follows one message of the editor.
    pub(super) fn apply(&mut self, world: &mut World, message: ToGame) {
        match message {
            ToGame::Camera(request) => play_mut(world).camera = request,
            ToGame::Size {
                width,
                height,
                scale,
            } => {
                play_mut(world).resize(width, height, scale);
                self.gate
                    .admit(world, WindowReport::Resized { width, height });
            }
            ToGame::Input(report) => {
                self.gate.admit(world, report);
            }
            ToGame::Taken { set, slot } => play_mut(world).taken(set, slot),
            ToGame::Shown { set, slot } => play_mut(world).shown(set, slot),
            ToGame::Stores(kinds) => play_mut(world).offered(&kinds),
            ToGame::Refused { set } => play_mut(world).refused(set),
            ToGame::Edit(edit) => {
                self.edits.receive(world, edit);
            }
            ToGame::RenderChoices(choices) => {
                put_render_choices(world, &choices);
            }
            ToGame::Watch(ids) => play_mut(world).watch(ids),
            ToGame::AskPlaces => {
                let places = all_places(world);
                play_mut(world).outbox.push(ToEditor::Places(places));
            }
            ToGame::Restart(scene) => {
                self.edits.restart(world, *scene);
            }
            ToGame::AssetChanged { path } => self.rereads.start(world, &path),
            ToGame::IdentitiesChanged => self.rereads.start_identities(world),
        }
    }

    /// Sends what the frame has for the editor: new frames, and whether the game holds the
    /// pointer. Returns `false` when the channel is closed.
    fn send_news(&mut self, world: &mut World, link: &mut Link<ToEditor, ToGame>) -> bool {
        let mut news = std::mem::take(&mut play_mut(world).outbox);
        let held = world.resource::<CursorGrab>().is_grabbed();
        if held != self.held {
            self.held = held;
            news.push(ToEditor::Cursor { held });
        }
        news.iter().all(|message| link.send(message).is_ok())
    }
}

/// Puts the render settings of the project into the configuration that the game draws with,
/// from its next frame; settings that the renderer refuses are a warning, and the game
/// draws as before (REQ-CORE-023). Gives the warning.
pub(super) fn put_render_choices(world: &mut World, choices: &RenderChoices) -> Option<String> {
    if !world.contains_resource::<RenderConfigResource>() {
        world.insert_resource(RenderConfigResource::default());
    }
    let mut config = world.resource_mut::<RenderConfigResource>();
    let refused = config.apply_choices(choices).err()?;
    let line = format!("The render settings of the project are not used: {refused}");
    log::warn!("{line}");
    Some(line)
}

/// Hands the frames that are in place to the editor, waiting up to `wait` for the GPU.
pub(super) fn collect(world: &mut World, wait: Duration) {
    let collected = world.resource_scope(|world, mut play: vibe_core::ecs::Mut<PlayInEditor>| {
        let Some(state) = world.get_resource::<RenderState>() else {
            return Ok(());
        };
        play.collect(&state.context.device, wait)
    });
    if let Err(error) = collected {
        log::error!("A frame cannot be handed to the editor: {error}");
    }
}

fn play(world: &World) -> &PlayInEditor {
    world.resource::<PlayInEditor>()
}

fn play_mut(world: &mut World) -> vibe_core::ecs::Mut<'_, PlayInEditor> {
    world.resource_mut::<PlayInEditor>()
}
