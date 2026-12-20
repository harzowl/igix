//! Bevy resource and input adapter for the integrated gameplay session.

use bevy::input::ButtonInput;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::{KeyCode, Res, ResMut, Resource, Time};
use igix_gameplay::GameplaySession;
use igix_gameplay::flow::MissionFlowOutcome;
use igix_gameplay::player::{CollisionBox, PlayerInput};

use crate::runtime::ViewerState;

/// Bevy resource wrapping the Bevy-free integrated gameplay session.
#[derive(Resource, Debug)]
pub(crate) struct ViewerGameplay {
    /// Integrated gameplay session state.
    pub(crate) session: GameplaySession,

    /// Accumulated real time toward the next 30 Hz logic tick.
    accumulator: f64,

    /// Whether F2 free-fly mode pauses gameplay and restores free camera.
    pub(crate) free_fly: bool,

    /// Whether F3 debug details are appended to the HUD status.
    pub(crate) debug_overlay: bool,

    /// Last rendered gameplay HUD/status line.
    pub(crate) status: String,

    /// Stage collision boxes derived from the loaded world scene.
    pub(crate) boxes: Vec<CollisionBox>,
}

impl ViewerGameplay {
    /// Creates a gameplay resource starting in active first-person mode.
    pub(crate) fn new(session: GameplaySession, boxes: Vec<CollisionBox>) -> Self {
        let mut gameplay = Self {
            session,
            accumulator: 0.0,
            free_fly: false,
            debug_overlay: false,
            status: String::new(),
            boxes,
        };

        gameplay.refresh_status();

        gameplay
    }

    /// Refreshes HUD status text from current gameplay state.
    fn refresh_status(&mut self) {
        let hud = self.session.hud();

        self.status = format!(
            "Gameplay: health {:.2} stance {:?} | tick {} | outcome {:?} | AI {}",
            hud.health,
            hud.stance,
            self.session.tick(),
            self.session.outcome(),
            self.session.living_ai()
        );

        if self.debug_overlay {
            self.status.push_str(" | DEBUG F2 free-fly F3 debug");
        }
    }
}

/// Maps keyboard input, handles hotkeys and advances 30 Hz gameplay ticks.
pub(crate) fn update_gameplay(
    gameplay: Option<ResMut<ViewerGameplay>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    state: Res<ViewerState>,
    time: Res<Time>,
) {
    let Some(mut gameplay) = gameplay else {
        return;
    };

    handle_hotkeys(&mut gameplay, &keys);

    if gameplay.free_fly {
        gameplay.refresh_status();

        return;
    }

    if state.input.input_active() && state.input.captured() {
        let sensitivity = 0.12;

        gameplay.session.look(
            f64::from(motion.delta.x) * sensitivity,
            -f64::from(motion.delta.y) * sensitivity,
        );
    }

    gameplay.accumulator += time.delta_secs_f64().min(0.1);

    let input = sample_input(&keys);
    let boxes = gameplay.boxes.clone();
    let mut ticks = 0;

    while gameplay.accumulator >= 1.0 / 30.0 && ticks < 4 {
        gameplay.accumulator -= 1.0 / 30.0;

        let _ = gameplay.session.step(&input, &[], &boxes);
        ticks += 1;
    }

    gameplay.refresh_status();
}

/// Applies F2/F3/Enter hotkeys to one gameplay resource.
fn handle_hotkeys(gameplay: &mut ViewerGameplay, keys: &ButtonInput<KeyCode>) {
    if keys.just_pressed(KeyCode::F2) {
        let paused = !gameplay.free_fly;

        gameplay.free_fly = paused;
        gameplay.session.set_paused(paused);
    }

    if keys.just_pressed(KeyCode::F3) {
        gameplay.debug_overlay = !gameplay.debug_overlay;
    }

    if keys.just_pressed(KeyCode::Enter) {
        let outcome = gameplay.session.handle_enter();

        if matches!(outcome, MissionFlowOutcome::Running) {
            gameplay.free_fly = false;
            gameplay.session.set_paused(false);
        } else if let MissionFlowOutcome::Completed { next_mission_id } = outcome
            && next_mission_id >= 0
        {
            let _ = gameplay.session.advance_mission();
            gameplay.free_fly = false;
            gameplay.session.set_paused(false);
        }
    }
}

/// Samples keyboard keys into one deterministic player input snapshot.
fn sample_input(keys: &ButtonInput<KeyCode>) -> PlayerInput {
    PlayerInput {
        forward: keys.pressed(KeyCode::KeyW),
        backward: keys.pressed(KeyCode::KeyS),
        left: keys.pressed(KeyCode::KeyA),
        right: keys.pressed(KeyCode::KeyD),
        jump: keys.pressed(KeyCode::Space),
        crouch: keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::KeyC),
        interact: keys.pressed(KeyCode::KeyE),
    }
}
