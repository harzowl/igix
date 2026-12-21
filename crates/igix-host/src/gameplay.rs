//! Bevy resource and input adapter for the integrated gameplay session.

use bevy::input::ButtonInput;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::math::{EulerRot, Quat, Vec3};
use bevy::prelude::{KeyCode, MouseButton, Res, ResMut, Resource, Time, Transform};
use igix_core::RenderPosition;
use igix_gameplay::GameplaySession;
use igix_gameplay::flow::{CutsceneCameraPose, MissionFlowOutcome};
use igix_gameplay::player::{CameraPose, CollisionWorld, PlayerInput, WorldVector};
use igix_render::{
    AnimTaskOverrideInput, CameraBasis, DynamicObjectOverrides, DynamicTaskOverrides,
    DynamicTaskPoses, ObjectPlacementOverride, RenderPositionExt,
};
use igix_world::{SceneDirection, SceneRotation};

use crate::pause::PauseMenuState;
use crate::runtime::ViewerState;

/// Resolved host camera transform and field-of-view multiplier for one frame.
pub(crate) struct RenderCamera {
    /// Bevy camera transform from the active gameplay or cutscene pose.
    pub(crate) transform: Transform,

    /// Camera yaw in radians for free-fly and debug state.
    pub(crate) yaw: f32,

    /// Camera pitch in radians for free-fly and debug state.
    pub(crate) pitch: f32,

    /// Field-of-view multiplier relative to the baseline projection.
    pub(crate) fov_scale: f32,

    /// Letterbox viewport height factor used to scale the projection vertically.
    pub(crate) viewport_scale: f32,

    /// Render-local camera position for runtime state synchronization.
    pub(crate) position: RenderPosition,
}

/// Raw-to-engine camera shake position scale for unit shake strength in metres.
const CUTSCENE_SHAKE_POSITION_SCALE: f64 = 1.0;

/// Camera shake angular scale in radians per unit shake strength.
const CUTSCENE_SHAKE_ANGLE_SCALE: f64 = 0.534_070_79;

/// Center offset subtracted from each uniform random shake sample.
const CUTSCENE_SHAKE_CENTER: f64 = 0.5;

/// First FNV seed word used for deterministic frame shake hashing.
const SHAKE_HASH_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV prime used for deterministic frame shake hashing.
const SHAKE_HASH_PRIME: u64 = 0x0000_0100_0000_01b3;

/// SplitMix64 increment used to decorrelate frame shake channels.
const SHAKE_CHANNEL_STEP: u64 = 0x9e37_79b9_7f4a_7c15;

/// Bevy resource wrapping the Bevy-free integrated gameplay session.
#[derive(Resource, Debug)]
pub(crate) struct ViewerGameplay {
    /// Integrated gameplay session state.
    pub(crate) session: GameplaySession,

    /// Whether F2 free-fly mode pauses gameplay and restores free camera.
    pub(crate) free_fly: bool,

    /// Last rendered gameplay HUD/status line.
    pub(crate) status: String,

    /// Mouse look sensitivity in degrees per relative pointer pixel.
    look_sensitivity_degrees: f64,

    /// Retail in-mission pause menu state.
    pub(crate) pause: PauseMenuState,

    /// Stage collision geometry derived from loaded model meshes and terrain.
    pub(crate) collision: CollisionWorld,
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
            status: String::new(),
            look_sensitivity_degrees,
            pause: PauseMenuState::new(),
            collision,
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
    }
}

impl ViewerGameplay {
    /// Returns the current frame camera pose directly from player state.
    pub(crate) fn render_camera_pose(&self) -> CameraPose {
        self.session.camera_pose_with_world(&self.collision)
    }

    /// Returns the current gameplay or active cutscene camera frame.
    pub(crate) fn render_camera(&self) -> RenderCamera {
        if let Some(pose) = self.session.cutscene_camera_pose() {
            let position = RenderPosition {
                x: pose.position.x as f32,
                y: pose.position.y as f32,
                z: pose.position.z as f32,
            };
            let forward = SceneDirection {
                x: pose.forward.x as f32,
                y: pose.forward.y as f32,
                z: pose.forward.z as f32,
            };
            let up = SceneDirection {
                x: pose.up.x as f32,
                y: pose.up.y as f32,
                z: pose.up.z as f32,
            };
            let yaw = forward.x.atan2(forward.z);
            let pitch = forward.y.clamp(-1.0, 1.0).asin();
            let mut transform = position.to_bevy_transform_with_basis(CameraBasis { forward, up });

            apply_cutscene_shake(&mut transform, &pose, self.session.tick());

            return RenderCamera {
                transform,
                yaw,
                pitch,
                fov_scale: pose.fov_scale.clamp(0.01, 10.0) as f32,
                viewport_scale: pose.viewport_height_factor.clamp(0.05, 1.0) as f32,
                position,
            };
        }

        let pose = self.render_camera_pose();
        let position = RenderPosition {
            x: pose.position.x as f32,
            y: pose.position.y as f32,
            z: pose.position.z as f32,
        };
        let yaw = (pose.direction.x as f32).atan2(pose.direction.z as f32);
        let pitch = (pose.direction.y as f32).clamp(-1.0, 1.0).asin();

        RenderCamera {
            transform: position.to_bevy_transform(yaw, pitch),
            yaw,
            pitch,
            fov_scale: 1.0,
            viewport_scale: 1.0,
            position,
        }
    }
}

/// Applies deterministic authored camera shake to one cutscene transform.
fn apply_cutscene_shake(transform: &mut Transform, pose: &CutsceneCameraPose, tick: u64) {
    let shake = pose.camera_shake;

    if shake <= 0.0 {
        return;
    }

    let dx = (shake_random(tick, 0) - CUTSCENE_SHAKE_CENTER) * shake;
    let dy = (shake_random(tick, 1) - CUTSCENE_SHAKE_CENTER) * shake;
    let dz = (shake_random(tick, 2) - CUTSCENE_SHAKE_CENTER) * shake;

    transform.translation += Vec3::new(
        (dx * CUTSCENE_SHAKE_POSITION_SCALE) as f32,
        (dy * CUTSCENE_SHAKE_POSITION_SCALE) as f32,
        (dz * CUTSCENE_SHAKE_POSITION_SCALE) as f32,
    );

    let ax = ((shake_random(tick, 3) - CUTSCENE_SHAKE_CENTER) * shake * CUTSCENE_SHAKE_ANGLE_SCALE)
        as f32;
    let ay = ((shake_random(tick, 4) - CUTSCENE_SHAKE_CENTER) * shake * CUTSCENE_SHAKE_ANGLE_SCALE)
        as f32;
    let az = ((shake_random(tick, 5) - CUTSCENE_SHAKE_CENTER) * shake * CUTSCENE_SHAKE_ANGLE_SCALE)
        as f32;

    transform.rotation *= Quat::from_euler(EulerRot::XYZ, ax, ay, az);
}

/// Returns one deterministic uniform pseudo-random sample in zero..one.
fn shake_random(tick: u64, channel: u64) -> f64 {
    let hash = SHAKE_HASH_OFFSET
        ^ tick.wrapping_mul(SHAKE_HASH_PRIME)
        ^ channel.wrapping_mul(SHAKE_CHANNEL_STEP);
    let mixed = crate::effect_hash::mix_word(hash);

    (mixed >> 11) as f64 / ((1_u64 << 53) as f64)
}

/// Maps keyboard input, handles hotkeys and advances gameplay each frame.
pub(crate) fn update_gameplay(
    gameplay: Option<ResMut<ViewerGameplay>>,
    dynamic_poses: Option<Res<DynamicTaskPoses>>,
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

    let cutscene_active = gameplay.session.cutscene_active();
    gameplay
        .session
        .set_break_cutscene_key(cutscene_active && keys.pressed(KeyCode::Escape));

    apply_gameplay_look(&mut gameplay, &state, &motion, cutscene_active);

    let captured = state.input.captured();
    let fire = captured
        && mouse
            .as_deref()
            .is_some_and(|buttons| buttons.pressed(MouseButton::Left));
    let input = sample_input(&keys, fire, captured);
    advance_gameplay_frame(
        &mut gameplay,
        dynamic_poses.as_deref(),
        &input,
        time.delta_secs_f64(),
    );
}

/// Applies captured mouse look relative to the active cutscene state.
fn apply_gameplay_look(
    gameplay: &mut ViewerGameplay,
    state: &ViewerState,
    motion: &AccumulatedMouseMotion,
    cutscene_active: bool,
) {
    if state.input.input_active() && state.input.captured() && !cutscene_active {
        let sensitivity = gameplay.look_sensitivity_degrees;

        gameplay.session.look(
            -f64::from(motion.delta.x) * sensitivity,
            -f64::from(motion.delta.y) * sensitivity,
        );
    }
}

/// Applies task poses and advances one gameplay frame with current input.
fn advance_gameplay_frame(
    gameplay: &mut ViewerGameplay,
    dynamic_poses: Option<&DynamicTaskPoses>,
    input: &PlayerInput,
    delta_seconds: f64,
) {
    apply_dynamic_task_poses(gameplay, dynamic_poses);

    tracing::trace_span!("gameplay_update").in_scope(|| {
        let _ = gameplay
            .session
            .advance(delta_seconds, input, &[], &gameplay.collision);
        gameplay.refresh_status();
    });
}

/// Publishes animated task parameter streams to the renderer each frame.
pub(crate) fn sync_anim_task_overrides(
    gameplay: Option<Res<ViewerGameplay>>,
    mut overrides: ResMut<DynamicTaskOverrides>,
) {
    let Some(gameplay) = gameplay else {
        overrides.replace(Vec::new());

        return;
    };

    let inputs = gameplay
        .session
        .anim_task_drives()
        .into_iter()
        .filter_map(|drive| {
            let raw_task_index = drive.target_raw_task_index?;

            Some(AnimTaskOverrideInput {
                raw_task_index,
                running: drive.running,
                parameters: drive.parameters,
            })
        })
        .collect();

    overrides.replace(inputs);
}

/// Publishes scripted door, elevator and visibility overrides to the renderer.
pub(crate) fn sync_object_overrides(
    gameplay: Option<Res<ViewerGameplay>>,
    mut overrides: ResMut<DynamicObjectOverrides>,
) {
    let Some(gameplay) = gameplay else {
        overrides.replace(Vec::new(), Vec::new());

        return;
    };

    let poses = gameplay
        .session
        .scripted_object_poses()
        .into_iter()
        .map(|pose| ObjectPlacementOverride {
            raw_task_index: pose.raw_task_index,
            position: RenderPosition {
                x: pose.position.x as f32,
                y: pose.position.y as f32,
                z: pose.position.z as f32,
            },
            rotation: SceneRotation::from_raw_euler_degrees(
                pose.orientation.first.to_degrees(),
                pose.orientation.second.to_degrees(),
                pose.orientation.third.to_degrees(),
            ),
        })
        .collect();
    let hidden = gameplay.session.hidden_raw_tasks();

    overrides.replace(poses, hidden);
}

/// Copies renderer-published dynamic task positions into the gameplay flow runtime.
fn apply_dynamic_task_poses(gameplay: &mut ViewerGameplay, poses: Option<&DynamicTaskPoses>) {
    let Some(poses) = poses else {
        return;
    };

    for pose in poses.poses() {
        gameplay.session.set_task_position_by_raw_index(
            pose.raw_task_index,
            WorldVector::new(
                f64::from(pose.position.x),
                f64::from(pose.position.y),
                f64::from(pose.position.z),
            ),
        );
    }
}

/// Applies F2/Enter hotkeys to one gameplay resource.
fn handle_hotkeys(gameplay: &mut ViewerGameplay, keys: &ButtonInput<KeyCode>) {
    if keys.just_pressed(KeyCode::F2) {
        let paused = !gameplay.free_fly;

        gameplay.free_fly = paused;
        gameplay.session.set_paused(paused);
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
