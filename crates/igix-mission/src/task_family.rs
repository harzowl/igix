//! Mission task gameplay families.

/// Gameplay family used to group and route mission task records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskFamily {
    /// Level flow, objectives, timers, messages and cutscene state.
    MissionFlow,

    /// Spatial and conditional triggers, generators and alarm controls.
    Trigger,

    /// Weapon, ammunition and generic pickups plus ammo grants.
    Pickup,

    /// Particle, weather, explosion, decal and weapon effect tasks.
    Effect,

    /// Soldier, AI control, camera and navigation tasks.
    Ai,

    /// Player spawn task.
    Player,

    /// Patrol path containers and command steps.
    Patrol,

    /// Static object, mechanism and container task families.
    Object,

    /// Cars, helicopters, planes, trains and vehicle mounts.
    Vehicle,

    /// Stationary guns and AI stationary-gun holders.
    StationaryGun,

    /// Animation task and trigger records.
    Animation,

    /// Sound definition, conditional sound and ambient audio tasks.
    Audio,

    /// Sky, cloud and global lighting configuration tasks.
    Environment,

    /// Terrain modifier, heightmap, discard and lightmap tasks.
    Terrain,

    /// Menu, dialog and input UI tasks.
    Ui,

    /// AI configuration table task records.
    Configuration,

    /// Known task without a more specific gameplay family.
    Other,

    /// Task type absent from the canonical taxonomy.
    Unknown,
}
