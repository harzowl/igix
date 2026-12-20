//! Bevy resource and input adapter for the integrated gameplay session.

use bevy::input::ButtonInput;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::{KeyCode, MouseButton, Res, ResMut, Resource, Time};
use igix_gameplay::GameplaySession;
use igix_gameplay::flow::MissionFlowOutcome;
use igix_gameplay::player::{CameraPose, CollisionWorld, PlayerInput};

use crate::pause::PauseMenuState;
use crate::runtime::ViewerState;

/// Bevy resource wrapping the Bevy-free integrated gameplay session.
#[derive(Resource, Debug)]
pub(crate) struct ViewerGameplay {
    /// Integrated gameplay session state.
    pub(crate) session: GameplaySession,

    /// Whether F2 free-fly mode pauses gameplay and restores free camera.
    pub(crate) free_fly: bool,

    /// Whether F3 debug details are appended to the HUD status.
    pub(crate) debug_overlay: bool,

    /// Retail in-mission pause menu state.
    pub(crate) pause: PauseMenuState,

    /// Last rendered gameplay HUD/status line.
    pub(crate) status: String,

    /// Stage collision geometry derived from loaded model meshes and terrain.
    pub(crate) collision: CollisionWorld,

    /// Mouse look sensitivity in degrees per relative pointer pixel.
    look_sensitivity_degrees: f64,
}

impl ViewerGameplay {
    /// Creates a gameplay resource starting in active first-person mode.
    pub(crate) fn new(
        session: GameplaySession,
        collision: CollisionWorld,
        look_sensitivity_degrees: f64,
    ) -> Self {
        let mut gameplay = Self {
            session,
            free_fly: false,
            debug_overlay: false,
            pause: PauseMenuState::new(),
            status: String::new(),
            collision,
            look_sensitivity_degrees,
        };

        gameplay.refresh_status();

        gameplay
    }

    /// Refreshes HUD status text from current gameplay state.
    pub(crate) fn refresh_status(&mut self) {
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

impl ViewerGameplay {
    /// Returns the current frame camera pose directly from player state.
    pub(crate) fn render_camera_pose(&self) -> CameraPose {
        self.session.camera_pose_with_world(&self.collision)
    }
}

/// Maps keyboard input, handles hotkeys and advances gameplay each frame.
pub(crate) fn update_gameplay(
    gameplay: Option<ResMut<ViewerGameplay>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    motion: Res<AccumulatedMouseMotion>,
    state: Res<ViewerState>,
    time: Res<Time>,
) {
    let Some(mut gameplay) = gameplay else {
        return;
    };

    if gameplay.pause.is_open() {
        gameplay.refresh_status();

        return;
    }

    handle_hotkeys(&mut gameplay, &keys);

    if gameplay.free_fly {
        gameplay.refresh_status();

        return;
    }

    if state.input.input_active() && state.input.captured() {
        let sensitivity = gameplay.look_sensitivity_degrees;

        gameplay.session.look(
            -f64::from(motion.delta.x) * sensitivity,
            -f64::from(motion.delta.y) * sensitivity,
        );
    }

    let captured = state.input.captured();
    let fire = captured
        && mouse
            .as_deref()
            .is_some_and(|buttons| buttons.pressed(MouseButton::Left));
    let input = sample_input(&keys, fire, captured);
    let gameplay = &mut *gameplay;

    tracing::trace_span!("gameplay_update").in_scope(|| {
        let _ = gameplay
            .session
            .advance(time.delta_secs_f64(), &input, &[], &gameplay.collision);
        gameplay.refresh_status();
    });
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

/// Samples keyboard and mouse input into one player input snapshot.
fn sample_input(keys: &ButtonInput<KeyCode>, fire: bool, captured: bool) -> PlayerInput {
    PlayerInput {
        forward: keys.pressed(KeyCode::KeyW),
        backward: keys.pressed(KeyCode::KeyS),
        left: keys.pressed(KeyCode::KeyA),
        right: keys.pressed(KeyCode::KeyD),
        jump: keys.just_pressed(KeyCode::Space),
        crouch: keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::KeyC),
        interact: keys.pressed(KeyCode::KeyE),
        fire,
        reload: captured && keys.just_pressed(KeyCode::KeyR),
        next_weapon: captured && keys.just_pressed(KeyCode::Tab),
        previous_weapon: captured && keys.just_pressed(KeyCode::KeyO),
        weapon_category: captured.then(|| category_slot(keys)).flatten(),
    }
}

/// Returns the just-pressed number-key weapon category slot from zero through eight.
fn category_slot(keys: &ButtonInput<KeyCode>) -> Option<u8> {
    const SLOTS: [KeyCode; 9] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];

    SLOTS
        .iter()
        .position(|slot| keys.just_pressed(*slot))
        .map(|index| index as u8)
}
