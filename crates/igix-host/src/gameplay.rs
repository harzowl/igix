//! Bevy resource and input adapter for the integrated gameplay session.

use bevy::input::ButtonInput;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollPixelsPerLine};
use bevy::math::{EulerRot, Quat, Vec3};
use bevy::prelude::{KeyCode, MouseButton, Res, ResMut, Resource, Time, Transform};
use igix_core::RenderPosition;
use igix_gameplay::GameplaySession;
use igix_gameplay::flow::{CutsceneCameraPose, MissionFlowOutcome, TaskRotation};
use igix_gameplay::player::{CameraPose, CollisionWorld, PlayerInput, WorldVector};
use igix_render::{
    CameraBasis, DynamicObjectOverrides, DynamicTaskOverrides, DynamicTaskPoses,
    ObjectPlacementOverride, RenderPositionExt,
};
use igix_world::{SceneDirection, SceneRotation, VehicleControlInput, VehicleRuntime};

use crate::input_map::MouseWheelInput;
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

/// One-shot action input latch held until the next fixed combat tick.
#[derive(Debug, Clone, Copy, Default)]
struct ActionPressLatch {
    /// Whether the action was down on the previous host frame.
    was_down: bool,

    /// Whether a press pulse is waiting for the next fixed combat tick.
    pending: bool,
}

impl ActionPressLatch {
    /// Samples one action value, latching presses and pulses until combat runs.
    fn apply(&mut self, value: &mut bool, pulse: bool) {
        let down = *value;

        if down && (!self.was_down || pulse) {
            self.pending = true;
        }

        self.was_down = down;
        *value |= self.pending;
    }

    /// Clears a consumed latch once a fixed combat tick has run.
    fn finish_advance(&mut self, combat_ticks: u32) {
        self.pending &= combat_ticks == 0;
    }
}

/// Category-selection press latch held until the next fixed combat tick.
#[derive(Debug, Clone, Copy, Default)]
struct CategoryPressLatch {
    /// Category slot waiting for the next fixed combat tick.
    pending: Option<u8>,
}

impl CategoryPressLatch {
    /// Samples one selected category, holding it until combat runs.
    fn apply(&mut self, value: &mut Option<u8>) {
        if let Some(slot) = *value {
            self.pending = Some(slot);
        }

        *value = self.pending;
    }

    /// Clears a consumed latch once a fixed combat tick has run.
    fn finish_advance(&mut self, combat_ticks: u32) {
        if combat_ticks > 0 {
            self.pending = None;
        }
    }
}

/// Per-action latches for one-shot host controls.
#[derive(Debug, Clone, Copy, Default)]
struct ViewerInputLatches {
    /// Primary-fire press edge.
    fire: ActionPressLatch,

    /// Alternate-fire press edge.
    alternate_fire: ActionPressLatch,

    /// Zoom-in wheel notch or key press.
    zoom_in: ActionPressLatch,

    /// Zoom-out wheel notch or key press.
    zoom_out: ActionPressLatch,

    /// Jump press edge.
    jump: ActionPressLatch,

    /// Reload press edge.
    reload: ActionPressLatch,

    /// Binocular toggle press edge.
    binoculars: ActionPressLatch,

    /// Next-weapon press edge.
    next_weapon: ActionPressLatch,

    /// Previous-weapon press edge.
    previous_weapon: ActionPressLatch,

    /// Weapon-category selection edge.
    weapon_category: CategoryPressLatch,
}

impl ViewerInputLatches {
    /// Applies latched one-shot values onto a sampled player input.
    fn apply(&mut self, input: &mut PlayerInput, wheel: MouseWheelInput) {
        self.fire.apply(&mut input.fire, false);
        self.alternate_fire
            .apply(&mut input.weapon.alternate_fire, false);
        self.zoom_in.apply(&mut input.weapon.zoom_in, wheel.up);
        self.zoom_out.apply(&mut input.weapon.zoom_out, wheel.down);
        self.jump.apply(&mut input.jump, false);
        self.reload.apply(&mut input.reload, false);
        self.binoculars.apply(&mut input.weapon.binoculars, false);
        self.next_weapon.apply(&mut input.weapon.next_weapon, false);
        self.previous_weapon
            .apply(&mut input.weapon.previous_weapon, false);
        self.weapon_category
            .apply(&mut input.weapon.weapon_category);
    }

    /// Clears consumed latches once a fixed combat tick has run.
    fn finish_advance(&mut self, combat_ticks: u32) {
        self.fire.finish_advance(combat_ticks);
        self.alternate_fire.finish_advance(combat_ticks);
        self.zoom_in.finish_advance(combat_ticks);
        self.zoom_out.finish_advance(combat_ticks);
        self.jump.finish_advance(combat_ticks);
        self.reload.finish_advance(combat_ticks);
        self.binoculars.finish_advance(combat_ticks);
        self.next_weapon.finish_advance(combat_ticks);
        self.previous_weapon.finish_advance(combat_ticks);
        self.weapon_category.finish_advance(combat_ticks);
    }
}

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

    /// Whether vertical mouse look is inverted.
    mouse_invert: bool,

    /// Retail in-mission pause menu state.
    pub(crate) pause: PauseMenuState,

    /// Latched one-shot gameplay controls.
    input_latches: ViewerInputLatches,

    /// Stage collision geometry derived from loaded model meshes and terrain.
    pub(crate) collision: CollisionWorld,

    /// Data-driven fixed 30 Hz vehicle and train simulation.
    pub(crate) vehicles: VehicleRuntime,
}

impl ViewerGameplay {
    /// Creates a gameplay resource starting in active first-person mode.
    pub(crate) fn new(
        session: GameplaySession,
        collision: CollisionWorld,
        vehicles: VehicleRuntime,
        look_sensitivity_degrees: f64,
        mouse_invert: bool,
    ) -> Self {
        let mut gameplay = Self {
            session,
            free_fly: false,
            status: String::new(),
            look_sensitivity_degrees,
            mouse_invert,
            pause: PauseMenuState::new(),
            input_latches: ViewerInputLatches::default(),
            collision,
            vehicles,
        };

        gameplay.refresh_status();

        gameplay
    }

    /// Refreshes HUD status text from current gameplay state.
    pub(crate) fn refresh_status(&mut self) {
        let hud = self.session.hud();

        self.status = format!(
            "Gameplay: profile {} | health {:.2} stance {:?} | tick {} | outcome {:?} | AI {}",
            self.session.profile_name(),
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
            fov_scale: pose.fov_scale.clamp(0.01, 10.0) as f32,
            position,
        }
    }
}

/// Applies deterministic authored camera shake to one cutscene transform.
fn apply_cutscene_shake(transform: &mut Transform, pose: &CutsceneCameraPose, tick: u64) {
    let shake = pose.effects.camera_shake;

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
    scroll: Res<AccumulatedMouseScroll>,
    scroll_ratio: Res<MouseScrollPixelsPerLine>,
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

    advance_gameplay_input(
        &mut gameplay,
        dynamic_poses.as_deref(),
        &keys,
        mouse.as_deref(),
        &motion,
        &scroll,
        &scroll_ratio,
        &state,
        time.delta_secs_f64(),
    );
}

/// Samples gameplay input and advances one live gameplay frame.
fn advance_gameplay_input(
    gameplay: &mut ViewerGameplay,
    dynamic_poses: Option<&DynamicTaskPoses>,
    keys: &ButtonInput<KeyCode>,
    mouse: Option<&ButtonInput<MouseButton>>,
    motion: &AccumulatedMouseMotion,
    scroll: &AccumulatedMouseScroll,
    scroll_ratio: &MouseScrollPixelsPerLine,
    state: &ViewerState,
    delta_seconds: f64,
) {
    let cutscene_active = update_cutscene_break_key(gameplay, keys);

    apply_gameplay_look(gameplay, state, motion, cutscene_active);

    let input = sample_gameplay_input(gameplay, state, keys, mouse, scroll, scroll_ratio);
    let combat_ticks = advance_gameplay_frame(gameplay, dynamic_poses, &input, delta_seconds);

    gameplay.input_latches.finish_advance(combat_ticks);
}

/// Updates the cutscene-break key and returns whether a cutscene is active.
fn update_cutscene_break_key(gameplay: &mut ViewerGameplay, keys: &ButtonInput<KeyCode>) -> bool {
    let cutscene_active = gameplay.session.cutscene_active();

    gameplay
        .session
        .set_break_cutscene_key(cutscene_active && keys.pressed(KeyCode::Escape));

    cutscene_active
}

/// Samples configured gameplay input and latches one-off alternate fire.
fn sample_gameplay_input(
    gameplay: &mut ViewerGameplay,
    state: &ViewerState,
    keys: &ButtonInput<KeyCode>,
    mouse: Option<&ButtonInput<MouseButton>>,
    scroll: &AccumulatedMouseScroll,
    scroll_ratio: &MouseScrollPixelsPerLine,
) -> PlayerInput {
    let captured = state.input.captured();
    let wheel = MouseWheelInput::from_notches(scroll.to_lines(scroll_ratio).delta.y);
    let mut input = state
        .input_bindings
        .player_input(keys, mouse, wheel, captured);
    gameplay.input_latches.apply(&mut input, wheel);

    input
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
        let vertical_sign = if gameplay.mouse_invert { 1.0 } else { -1.0 };

        gameplay.session.look(
            -f64::from(motion.delta.x) * sensitivity,
            vertical_sign * f64::from(motion.delta.y) * sensitivity,
        );
    }
}

/// Applies task poses and advances one gameplay frame with current input.
fn advance_gameplay_frame(
    gameplay: &mut ViewerGameplay,
    dynamic_poses: Option<&DynamicTaskPoses>,
    input: &PlayerInput,
    delta_seconds: f64,
) -> u32 {
    apply_dynamic_task_poses(gameplay, dynamic_poses);

    tracing::trace_span!("gameplay_update").in_scope(|| {
        let combat_ticks = gameplay
            .session
            .advance(delta_seconds, input, &[], &gameplay.collision)
            .map_or(0, |frame| frame.combat_ticks);
        let disabled_tags = gameplay.session.broken_world_object_tags();

        gameplay.collision.set_disabled_tags(disabled_tags);
        sync_world_explosions(&mut gameplay.session, &mut gameplay.vehicles);
        sync_rocket_targets(&mut gameplay.session, &mut gameplay.vehicles);

        let controls = vehicle_controls(&gameplay.session);
        gameplay.vehicles.sync_car_ai_gates(&gameplay.session);
        gameplay
            .vehicles
            .sync_vehicle_sound_gates(&gameplay.session);
        gameplay
            .vehicles
            .sync_vehicle_option_gates(&gameplay.session);
        gameplay.vehicles.sync_train_sound_gates(&gameplay.session);

        let viewer = gameplay.render_camera().position;

        gameplay.vehicles.set_viewer_position(viewer);
        gameplay
            .vehicles
            .step(delta_seconds, &controls, &gameplay.collision);
        sync_vehicle_task_poses(&mut gameplay.session, &gameplay.vehicles);
        gameplay.refresh_status();

        combat_ticks
    })
}

/// Publishes live player/AI target positions to loaded rocket pods.
fn sync_rocket_targets(session: &GameplaySession, vehicles: &mut VehicleRuntime) {
    let targets: Vec<RenderPosition> = session
        .rocket_pod_targets()
        .into_iter()
        .map(|position| RenderPosition {
            x: position.x as f32,
            y: position.y as f32,
            z: position.z as f32,
        })
        .collect();

    vehicles.set_rocket_targets(&targets);
}

/// Applies gameplay explosion events to world magic objects and emits destruction effects.
pub(crate) fn sync_world_explosions(session: &mut GameplaySession, vehicles: &mut VehicleRuntime) {
    let events = session.drain_explosion_events();

    for event in events {
        let center = RenderPosition {
            x: event.position.x as f32,
            y: event.position.y as f32,
            z: event.position.z as f32,
        };
        let destroyed = vehicles.apply_explosion(
            center,
            event.radius as f32,
            event.falloff as f32,
            event.damage,
        );

        for state in destroyed {
            let position = crate::session::world_vector(state.position);

            session.apply_magic_object_destruction(
                &state.sound_name,
                position,
                state.effect.horizontal_scale,
                state.effect.vertical_scale,
                state.effect.fragment_count,
                state.effect.fireball_count,
            );
        }
    }
}

/// Publishes same-frame vehicle root task poses into mission flow and cutscene links.
pub(crate) fn sync_vehicle_task_poses(session: &mut GameplaySession, vehicles: &VehicleRuntime) {
    let alpha = vehicles.interpolation_alpha();

    for pose in vehicles.sampled_task_poses(alpha) {
        let translation = pose.transform.translation;
        let rotation = pose.transform.rotation;

        session.set_task_pose_by_raw_index(
            pose.raw_task_index,
            WorldVector::new(
                f64::from(translation.x),
                f64::from(translation.y),
                f64::from(translation.z),
            ),
            TaskRotation::from_components(rotation.x, rotation.y, rotation.z, rotation.w),
        );
    }

    session.refresh_cutscene_camera();
}

/// Builds runtime control snapshots from linked AnimTask drives.
fn vehicle_controls(session: &GameplaySession) -> Vec<VehicleControlInput> {
    session
        .anim_task_drives()
        .iter()
        .filter_map(VehicleControlInput::from_anim_task_drive)
        .collect()
}

/// Publishes runtime-sampled vehicle and train poses to the renderer each frame.
pub(crate) fn sync_vehicle_overrides(
    gameplay: Option<Res<ViewerGameplay>>,
    mut overrides: ResMut<DynamicTaskOverrides>,
) {
    let Some(gameplay) = gameplay else {
        overrides.replace(Vec::new());

        return;
    };

    let alpha = gameplay.vehicles.interpolation_alpha();

    overrides.replace(gameplay.vehicles.sample_updates_interpolated(alpha));
}

/// Publishes scripted door, elevator and visibility overrides to the renderer.
pub(crate) fn sync_object_overrides(
    gameplay: Option<Res<ViewerGameplay>>,
    mut overrides: ResMut<DynamicObjectOverrides>,
) {
    let Some(gameplay) = gameplay else {
        overrides.replace(Vec::new(), Vec::new());
        overrides.replace_rotating_times(std::collections::HashMap::new());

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
    let rotating_times = gameplay
        .session
        .rotating_object_clocks()
        .into_iter()
        .map(|clock| (clock.raw_task_index, clock.active_seconds))
        .collect();

    overrides.replace(poses, hidden);
    overrides.replace_rotating_times(rotating_times);
}

/// Copies renderer-published dynamic task positions into the gameplay flow runtime.
fn apply_dynamic_task_poses(gameplay: &mut ViewerGameplay, poses: Option<&DynamicTaskPoses>) {
    let Some(poses) = poses else {
        return;
    };

    for pose in poses.poses() {
        gameplay.session.set_task_pose_by_raw_index(
            pose.raw_task_index,
            WorldVector::new(
                f64::from(pose.position.x),
                f64::from(pose.position.y),
                f64::from(pose.position.z),
            ),
            igix_gameplay::flow::TaskRotation::from_components(
                pose.rotation.x,
                pose.rotation.y,
                pose.rotation.z,
                pose.rotation.w,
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
        let retrying = matches!(gameplay.session.outcome(), MissionFlowOutcome::Failed);
        let outcome = gameplay.session.handle_enter();

        if retrying {
            gameplay.vehicles.restart();
        }

        if matches!(outcome, MissionFlowOutcome::Running) {
            gameplay.free_fly = false;
            gameplay.session.set_paused(false);
        } else if let MissionFlowOutcome::Completed { next_mission_id } = outcome
            && next_mission_id >= 0
        {
            let _ = gameplay.session.advance_mission();
            gameplay.vehicles.restart();
            gameplay.free_fly = false;
            gameplay.session.set_paused(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds one empty gameplay input snapshot for latch tests.
    fn empty_input() -> PlayerInput {
        PlayerInput::default()
    }

    #[test]
    fn category_and_cycle_presses_latch_until_combat_tick() {
        let mut latches = ViewerInputLatches::default();
        let mut input = empty_input();

        input.weapon.weapon_category = Some(2);
        input.weapon.next_weapon = true;
        latches.apply(&mut input, MouseWheelInput::default());

        assert_eq!(input.weapon.weapon_category, Some(2));
        assert!(input.weapon.next_weapon);

        let mut released = empty_input();
        latches.apply(&mut released, MouseWheelInput::default());

        assert_eq!(released.weapon.weapon_category, Some(2));
        assert!(released.weapon.next_weapon);

        latches.finish_advance(0);

        let mut still_pending = empty_input();
        latches.apply(&mut still_pending, MouseWheelInput::default());

        assert_eq!(still_pending.weapon.weapon_category, Some(2));
        assert!(still_pending.weapon.next_weapon);

        latches.finish_advance(1);

        let mut consumed = empty_input();
        latches.apply(&mut consumed, MouseWheelInput::default());

        assert_eq!(consumed.weapon.weapon_category, None);
        assert!(!consumed.weapon.next_weapon);
    }

    #[test]
    fn quick_fire_click_latches_until_combat_tick() {
        let mut latches = ViewerInputLatches::default();
        let mut pressed = empty_input();

        pressed.fire = true;
        latches.apply(&mut pressed, MouseWheelInput::default());

        assert!(pressed.fire);

        let mut released = empty_input();
        latches.apply(&mut released, MouseWheelInput::default());

        assert!(released.fire);

        latches.finish_advance(1);

        let mut consumed = empty_input();
        latches.apply(&mut consumed, MouseWheelInput::default());

        assert!(!consumed.fire);
    }
}
