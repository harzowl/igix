//! Shared mission task placement metadata.

/// Placement category owned by the mission task taxonomy.
///
/// World assembly consumes this metadata instead of mapping raw task names or
/// repeating a parallel static-model task table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskPlacement {
    /// Building static placement.
    Building,

    /// Rigid prop placement.
    RigidObject,

    /// Door placement.
    Door,

    /// Fence placement.
    Fence,

    /// Wire placement.
    Wire,

    /// Switch placement.
    Switch,

    /// Terminal placement.
    Terminal,

    /// Explodable object placement.
    ExplodeObject,

    /// Security camera placement.
    SecurityCamera,

    /// Spline waypoint segment placement source.
    SplineSegment,

    /// Generator static placement.
    Generator,

    /// Alarm control static placement.
    AlarmControl,

    /// Alarm light static placement.
    AlarmLight,

    /// Cabinet static placement.
    Cabinet,

    /// Elevator static placement.
    Elevator,

    /// Generic pickup static placement.
    GenericPickup,

    /// Weapon pickup placement.
    GunPickup,

    /// Ammunition pickup placement.
    AmmoPickup,

    /// Generic TBA static placement.
    GenericTba,

    /// Explosive TBA static placement.
    PlaceExplosiveTba,

    /// Radio static placement.
    Radio,

    /// Rotating object placement.
    RotatingObject,

    /// Security camera control placement.
    CameraControl,

    /// Siren placement.
    Siren,

    /// Stationary gun placement.
    StationaryGun,

    /// AI stationary gun holder placement.
    AiStationaryGunHolder,

    /// Human soldier placement.
    HumanSoldier,

    /// Female human soldier placement.
    HumanSoldierFemale,

    /// RPG human soldier placement.
    HumanSoldierRpg,

    /// Car placement.
    Car,

    /// Helicopter placement.
    Heli,

    /// Plane placement.
    Plane,

    /// Train placement.
    Train,
}
