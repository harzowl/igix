//! Mission gun and ammo pickup state, range checks and collection.

use crate::coords::{MissionOriginExt, ObjectPositionExt};
use crate::definitions::GameplayDefinitions;
use crate::error::{GameplayError, GameplayErrorKind};
use crate::player::WorldVector;

use super::GameplaySession;

/// Recovered minimum pickup radius in raw engine units.
const PICKUP_MIN_RADIUS_RAW: f64 = 2867.2;

/// Raw engine units per metre.
const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Vertical pickup collection delta limit in metres.
const PICKUP_VERTICAL_LIMIT_METRES: f64 = 1.0;

/// Kind and payload of one world pickup task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PickupKind {
    /// Weapon pickup granting one owned weapon runtime.
    Weapon {
        /// Resolved numeric weapon id.
        weapon_id: i32,
    },

    /// Ammo pickup adding a signed reserve amount to one ammo id.
    Ammo {
        /// Resolved numeric ammo id.
        ammo_id: i32,

        /// Authored reserve amount added to inventory.
        amount: i32,
    },
}

/// One resolved world pickup task in render-local gameplay coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PickupState {
    /// Raw mission task index owning this pickup.
    raw_task_index: usize,

    /// Whether the player has already collected this pickup.
    pub(super) collected: bool,

    /// Render-local pickup position.
    position: WorldVector,

    /// Resolved pickup payload.
    kind: PickupKind,
}

/// One resolved pickup record before render-local projection.
struct ResolvedPickup {
    /// Raw mission task index owning this pickup.
    raw_task_index: usize,

    /// Raw authored pickup position in mission coordinates.
    position: igix_mission::ObjectPosition,

    /// Resolved pickup payload.
    kind: PickupKind,
}

impl PickupState {
    /// Resolves mission pickups against loaded weapon and ammo definitions.
    pub(super) fn build_all(
        mission: &igix_mission::MissionData,
        definitions: &GameplayDefinitions,
    ) -> Result<Vec<Self>, GameplayError> {
        let origin = mission.mission_origin_engine();
        let mut pickups = project_pickups(&mission.summary_state.gun_pickups, origin, |record| {
            let constant = record.weapon_id.trim();

            if constant.is_empty() {
                return Ok(None);
            }

            let Some(weapon) = definitions.weapon_by_script_constant(constant) else {
                return Err(unknown_pickup_definition("GunPickup", constant));
            };

            Ok(Some(ResolvedPickup {
                raw_task_index: record.header.raw_task_index,
                position: record.position,
                kind: PickupKind::Weapon {
                    weapon_id: weapon.identity.weapon_id,
                },
            }))
        })?;

        pickups.extend(project_pickups(
            &mission.summary_state.ammo_pickups,
            origin,
            |record| {
                let constant = record.ammo_id.trim();

                if constant.is_empty() {
                    return Ok(None);
                }

                let Some(ammo) = definitions.ammo_by_script_constant(constant) else {
                    return Err(unknown_pickup_definition("AmmoPickup", constant));
                };

                Ok(Some(ResolvedPickup {
                    raw_task_index: record.header.raw_task_index,
                    position: record.position,
                    kind: PickupKind::Ammo {
                        ammo_id: ammo.ammo_id,
                        amount: record.amount,
                    },
                }))
            },
        )?);

        Ok(pickups)
    }
}

/// Projects one pickup record list with a resolver closure.
fn project_pickups<'a, T: 'a>(
    records: impl IntoIterator<Item = &'a T>,
    origin: igix_core::EnginePosition,
    mut resolve: impl FnMut(&'a T) -> Result<Option<ResolvedPickup>, GameplayError>,
) -> Result<Vec<PickupState>, GameplayError> {
    let mut pickups = Vec::new();

    for record in records {
        let Some(resolved) = resolve(record)? else {
            continue;
        };

        pickups.push(PickupState {
            raw_task_index: resolved.raw_task_index,
            collected: false,
            position: resolved.position.object_to_local(origin),
            kind: resolved.kind,
        });
    }

    Ok(pickups)
}

/// Builds an unknown pickup binding error.
fn unknown_pickup_definition(type_name: &str, constant: &str) -> GameplayError {
    GameplayError::without_offset(
        GameplayErrorKind::UnknownDefinition,
        "missions/pickups",
        format!("{type_name} task references unknown script constant '{constant}'"),
    )
}

/// Reports whether one player position is within collection range of a pickup.
fn pickup_in_range(player: WorldVector, pickup: WorldVector) -> bool {
    let radius = PICKUP_MIN_RADIUS_RAW / RAW_UNITS_PER_METRE;
    let delta = player.minus(pickup);

    delta.horizontal_length() <= radius && delta.y.abs() <= PICKUP_VERTICAL_LIMIT_METRES
}

impl GameplaySession {
    /// Collects every uncollected pickup in range of the current player position.
    pub(super) fn collect_pickups(&mut self) -> Result<(), GameplayError> {
        let player_position = self.session_player.player.position();

        for index in 0..self.state.dynamic_state.pickups.len() {
            let pickup = self.state.dynamic_state.pickups[index];

            if pickup.collected || !pickup_in_range(player_position, pickup.position) {
                continue;
            }

            match pickup.kind {
                PickupKind::Weapon { weapon_id } => {
                    let Some(weapon) = self
                        .session_definitions
                        .definitions
                        .weapons
                        .iter()
                        .find(|weapon| weapon.identity.weapon_id == weapon_id)
                        .cloned()
                    else {
                        continue;
                    };

                    self.session_runtime
                        .player_combat
                        .collect_weapon(&self.session_definitions.definitions, &weapon);
                }
                PickupKind::Ammo { ammo_id, amount } => {
                    self.session_runtime.player_combat.add_ammo(ammo_id, amount);
                }
            }

            self.state.dynamic_state.pickups[index].collected = true;
            self.session_flow.flow.set_task_flag_by_raw_index(
                pickup.raw_task_index,
                "isPickedUp",
                true,
            )?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use igix_assets::DataRoot;
    use igix_core::MissionPath;
    use igix_test_support::corpus_root;

    use crate::GameplaySession;
    use crate::player::{PlayerController, WorldVector};

    use super::{PickupKind, PickupState};

    /// Loads one corpus session plus its resolved pickup list.
    fn corpus_session(level: &str) -> GameplaySession {
        let mission_path = MissionPath::parse(level).expect("mission path");
        let root = DataRoot::open(corpus_root()).expect("open corpus root");
        let spawn = WorldVector::ZERO;

        GameplaySession::builder()
            .root(&root)
            .mission_path(&mission_path)
            .spawn_position(spawn)
            .spawn_yaw(0.0)
            .build()
            .expect("level session")
    }

    /// Finds one pickup matching a kind predicate.
    fn find_pickup(
        session: &GameplaySession,
        predicate: impl Fn(&PickupState) -> bool,
    ) -> PickupState {
        session
            .state
            .dynamic_state
            .pickups
            .iter()
            .copied()
            .find(predicate)
            .expect("resolved pickup")
    }

    /// Counts resolved world pickups that grant one weapon id.
    fn weapon_pickup_count(session: &GameplaySession, weapon_id: i32) -> usize {
        session
            .state
            .dynamic_state
            .pickups
            .iter()
            .filter(|pickup| {
                matches!(
                    pickup.kind,
                    PickupKind::Weapon { weapon_id: current } if current == weapon_id
                )
            })
            .count()
    }

    /// Resolves one loaded weapon id by authored script constant.
    fn weapon_id(session: &GameplaySession, constant: &str) -> i32 {
        session
            .definitions()
            .weapon_by_script_constant(constant)
            .expect("weapon definition")
            .identity
            .weapon_id
    }

    /// Reads one reserve ammunition count from the player inventory.
    fn reserve(session: &GameplaySession, ammo_id: i32) -> i32 {
        session
            .player_inventory()
            .ammo
            .get(&ammo_id)
            .copied()
            .unwrap_or(0)
    }

    /// Moves the session player onto a render-local position.
    fn move_player(session: &mut GameplaySession, position: WorldVector) {
        session.session_player.player = PlayerController::builder()
            .position(position)
            .motion_state(
                crate::player::controller::PlayerControllerMotionState::builder()
                    .yaw_degrees(0.0)
                    .build(),
            )
            .build();
    }

    /// Returns whether the task pickup flag is set for one raw task index.
    fn picked_flag(session: &GameplaySession, raw_task_index: usize) -> Option<bool> {
        session
            .session_flow
            .flow
            .task_flag_by_raw_index(raw_task_index, "isPickedUp")
    }

    /// Returns whether the session player currently owns one weapon id.
    fn owns_weapon(session: &GameplaySession, weapon_id: i32) -> bool {
        session.session_runtime.player_combat.owns_weapon(weapon_id)
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_pickup_tasks_project_seven_gun_and_five_ammo_records() {
        let session = corpus_session("location0/level1");
        let mission = session.mission();

        assert_eq!(mission.summary_state.gun_pickups.len(), 7);
        assert_eq!(mission.summary_state.ammo_pickups.len(), 5);
        assert!(
            mission
                .summary_state
                .gun_pickups
                .iter()
                .any(|pickup| pickup.weapon_id.trim().is_empty())
        );
        assert_eq!(session.state.dynamic_state.pickups.len(), 11);
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_gun_pickup_enforces_range_updates_state_and_resets_on_retry() {
        let mut session = corpus_session("location0/level1");
        let uzi_id = weapon_id(&session, "WEAPON_ID_UZI");
        let pickup = find_pickup(&session, |pickup| {
            pickup.kind == PickupKind::Weapon { weapon_id: uzi_id }
        });

        move_player(
            &mut session,
            pickup.position.offset_by(WorldVector::vertical(2.0)),
        );
        session.collect_pickups().expect("out-of-range pickup");
        assert!(!owns_weapon(&session, uzi_id));
        assert_eq!(picked_flag(&session, pickup.raw_task_index), Some(false));

        move_player(&mut session, pickup.position);
        session.collect_pickups().expect("collect weapon");
        assert!(owns_weapon(&session, uzi_id));
        assert_eq!(picked_flag(&session, pickup.raw_task_index), Some(true));

        session.retry();
        assert!(!owns_weapon(&session, uzi_id));
        assert!(
            session
                .state
                .dynamic_state
                .pickups
                .iter()
                .all(|pickup| !pickup.collected)
        );
        assert_eq!(picked_flag(&session, pickup.raw_task_index), Some(false));
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_ammo_pickup_adds_authored_reserve_and_marks_task() {
        let mut session = corpus_session("location0/level9");
        let pickup = find_pickup(
            &session,
            |pickup| matches!(pickup.kind, PickupKind::Ammo { amount, .. } if amount > 0),
        );
        let PickupKind::Ammo { ammo_id, amount } = pickup.kind else {
            unreachable!("filtered ammo pickup");
        };
        let before = reserve(&session, ammo_id);

        move_player(&mut session, pickup.position);
        session.collect_pickups().expect("collect ammo");
        assert_eq!(reserve(&session, ammo_id), before + amount);
        assert_eq!(picked_flag(&session, pickup.raw_task_index), Some(true));
    }

    #[test]
    #[ignore = "requires IGIX_CORPUS_DIR"]
    fn retail_duplicate_gun_pickups_add_authored_magazine_reserve() {
        let mut session = corpus_session("location0/level1");
        let grenade_id = weapon_id(&session, "WEAPON_ID_GRENADE");
        let weapon = session
            .definitions()
            .weapon_by_script_constant("WEAPON_ID_GRENADE")
            .cloned()
            .expect("grenade definition");
        let matching = find_pickup(&session, |pickup| {
            matches!(
                pickup.kind,
                PickupKind::Weapon { weapon_id } if weapon_id == grenade_id
            )
        });
        let stacked = weapon_pickup_count(&session, grenade_id);
        let ammo_id = session
            .definitions()
            .ammo
            .iter()
            .find(|ammo| ammo.calibre_id == weapon.identity.calibre_id)
            .expect("grenade ammo")
            .ammo_id;
        let before = reserve(&session, ammo_id);

        move_player(&mut session, matching.position);
        session.collect_pickups().expect("collect grenade pickups");

        let added = weapon.ballistics.rounds_per_clip.max(0) * (stacked as i32 - 1);
        let limit = session
            .player_inventory()
            .limits
            .get(&ammo_id)
            .copied()
            .unwrap_or(-1);
        let expected = if limit < 0 {
            before + added
        } else {
            (before + added).min(limit)
        };

        assert!(owns_weapon(&session, grenade_id));
        assert_eq!(reserve(&session, ammo_id), expected);
    }
}
