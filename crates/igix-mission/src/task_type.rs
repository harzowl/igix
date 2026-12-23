//! Canonical mission task taxonomy, families and placement metadata.

use igix_mission_derive::TaskType;

/// Every recognized mission task type with its family and placement metadata.
///
/// Wire spellings appear once here or on the derived `FieldType` and task
/// record declarations. Unknown names stay explicit through [`Self::from_name`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, TaskType)]
pub enum TaskType {
    /// Level completion and failure flow task.
    #[task(family = MissionFlow)]
    LevelFlow,

    /// Mission timer task.
    #[task(family = MissionFlow)]
    LevelTimer,

    /// HUD status-message task.
    #[task(family = MissionFlow)]
    StatusMessage,

    /// Cutscene playback state task.
    #[task(family = MissionFlow)]
    CutScene,

    /// Conditional child-container task.
    #[task(family = MissionFlow)]
    ConditionalContainer,

    /// Computer objective definition task.
    #[task(family = MissionFlow)]
    DefineComputerObjective,

    /// Computer objective highlight task.
    #[task(family = MissionFlow)]
    ComputerHilight,

    /// Scripted variable edit task.
    #[task(family = MissionFlow)]
    EditVariable,

    /// Cutscene camera edit task.
    #[task(family = MissionFlow)]
    EditCamera,

    /// Area occupant trigger task.
    #[task(family = Trigger)]
    AreaActivate,

    /// Guard spawning generator task.
    #[task(family = Trigger)]
    GuardGenerator,

    /// Alarm control task placed as a static model.
    #[task(family = Trigger, placement = AlarmControl)]
    AlarmControl,

    /// Alarm switch trigger task.
    #[task(family = Trigger)]
    AlarmSwitch,

    /// Weapon pickup placement.
    #[task(family = Pickup, placement = GunPickup)]
    GunPickup,

    /// Ammunition pickup placement.
    #[task(family = Pickup, placement = AmmoPickup)]
    AmmoPickup,

    /// Generic pickup static placement.
    #[task(family = Pickup, placement = GenericPickup)]
    GenericPickup,

    /// Player ammunition reserve grant.
    #[task(family = Pickup)]
    AddAmmo,

    /// Smoke effect task.
    #[task(family = Effect)]
    Smoke,

    /// Rain particle effect task.
    #[task(family = Effect)]
    RainEffect,

    /// Proximity-triggered mine-field explosion task.
    #[task(family = Effect)]
    MineField,

    /// Fragment effect task.
    #[task(family = Effect)]
    Fragment,

    /// Fireball projectile effect task.
    #[task(family = Effect)]
    FireBall,

    /// Gunshot effect task.
    #[task(family = Effect)]
    GunShotEffect,

    /// Weapon muzzle flash effect.
    #[task(family = Effect)]
    GunFlame,

    /// Weapon clip effect.
    #[task(family = Effect)]
    GunClip,

    /// Weapon moving part effect.
    #[task(family = Effect)]
    GunMovingPart,

    /// Weapon casing effect.
    #[task(family = Effect)]
    GunCasing,

    /// Bullet impact decal task.
    #[task(family = Effect)]
    BulletHole,

    /// Explosion effect task.
    #[task(family = Effect)]
    Explosion,

    /// Explosion smoke effect task.
    #[task(family = Effect)]
    ExplosionSmoke,

    /// Glass shatter effect task.
    #[task(family = Effect)]
    GlassShatter,

    /// Flash effect task.
    #[task(family = Effect)]
    FlashTask,

    /// Glow effect task.
    #[task(family = Effect)]
    GlowTask,

    /// 3D sprite effect task.
    #[task(name = "Sprite3D", family = Effect)]
    Sprite3D,

    /// Human AI controller task.
    #[task(family = Ai)]
    HumanAI,

    /// Human soldier placement.
    #[task(family = Ai, placement = HumanSoldier)]
    HumanSoldier,

    /// Female human soldier placement.
    #[task(family = Ai, placement = HumanSoldierFemale)]
    HumanSoldierFemale,

    /// RPG human soldier placement.
    #[task(name = "HumanSoldierRPG", family = Ai, placement = HumanSoldierRpg)]
    HumanSoldierRpg,

    /// Pistol human soldier placement.
    #[task(family = Ai)]
    HumanSoldierPistol,

    /// Security camera placement.
    #[task(name = "SCamera", family = Ai, placement = SecurityCamera)]
    SecurityCamera,

    /// Security camera control task.
    #[task(name = "SCameraControl", family = Ai, placement = CameraControl)]
    SecurityCameraControl,

    /// AI navigation graph task.
    #[task(name = "AIGraph", family = Ai)]
    AiGraph,

    /// Player spawn task.
    #[task(family = Player)]
    HumanPlayer,

    /// Patrol path container task.
    #[task(family = Patrol)]
    PatrolPath,

    /// Patrol path command step.
    #[task(family = Patrol)]
    PatrolPathCommand,

    /// Car placement.
    #[task(family = Vehicle, placement = Car)]
    Car,

    /// Helicopter placement.
    #[task(family = Vehicle, placement = Heli)]
    Heli,

    /// Plane placement.
    #[task(family = Vehicle, placement = Plane)]
    Plane,

    /// Train placement.
    #[task(family = Vehicle, placement = Train)]
    Train,

    /// Generic vehicle task.
    #[task(family = Vehicle)]
    Vehicle,

    /// T80 vehicle task.
    #[task(name = "T80", family = Vehicle)]
    TankHeavy,

    /// APC vehicle task.
    #[task(name = "APC", family = Vehicle)]
    Apc,

    /// Rocket pod vehicle task.
    #[task(family = Vehicle)]
    RocketPod,

    /// Stationary gun placement.
    #[task(family = StationaryGun, placement = StationaryGun)]
    StationaryGun,

    /// AI stationary gun holder placement.
    #[task(name = "AIStationaryGunHolder", family = StationaryGun, placement = AiStationaryGunHolder)]
    AiStationaryGunHolder,

    /// Binocular overlay visibility holder task.
    #[task(family = Other)]
    BinocularOverlayHolder,

    /// Animation playback task.
    #[task(family = Animation)]
    AnimTask,

    /// Animation trigger task.
    #[task(family = Animation)]
    AnimTrigger,

    /// Pilot animation task.
    #[task(family = Animation)]
    PilotAnim,

    /// Sound definition task.
    #[task(family = Audio)]
    SoundDefSound,

    /// Sound graph definition task.
    #[task(family = Audio)]
    SoundDefGraph,

    /// One-shot sound definition task.
    #[task(family = Audio)]
    SoundDefTriggerOnce,

    /// Conditionally played sound task.
    #[task(family = Audio)]
    ConditionalSound,

    /// Ambient sound area task.
    #[task(family = Audio)]
    AmbientArea,

    /// Environment sound task.
    #[task(family = Audio)]
    EnvironmentSound,

    /// Building static placement.
    #[task(family = Object, placement = Building)]
    Building,

    /// Rigid prop placement.
    #[task(family = Object, placement = RigidObject)]
    EditRigidObj,

    /// Door placement.
    #[task(family = Object, placement = Door)]
    Door,

    /// Fence placement.
    #[task(family = Object, placement = Fence)]
    Fence,

    /// Wire placement.
    #[task(family = Object, placement = Wire)]
    Wire,

    /// Switch placement.
    #[task(family = Object, placement = Switch)]
    Switch,

    /// Terminal placement.
    #[task(family = Object, placement = Terminal)]
    Terminal,

    /// Explodable object placement.
    #[task(family = Object, placement = ExplodeObject)]
    ExplodeObject,

    /// Spline container task.
    #[task(family = Object)]
    SplineObj,

    /// Spline waypoint placement source.
    #[task(family = Object, placement = SplineSegment)]
    SplineObjWaypoint,

    /// Generator static placement.
    #[task(family = Object, placement = Generator)]
    Generator,

    /// Alarm light placement.
    #[task(family = Object, placement = AlarmLight)]
    AlarmLight,

    /// Cabinet placement.
    #[task(family = Object, placement = Cabinet)]
    Cabinet,

    /// Elevator placement.
    #[task(family = Object, placement = Elevator)]
    Elevator,

    /// Generic TBA placement.
    #[task(name = "GenericTBA", family = Object, placement = GenericTba)]
    GenericTba,

    /// Explosive TBA placement.
    #[task(name = "PlaceExplosiveTBA", family = Object, placement = PlaceExplosiveTba)]
    PlaceExplosiveTba,

    /// Radio placement.
    #[task(family = Object, placement = Radio)]
    Radio,

    /// Rotating object placement.
    #[task(family = Object, placement = RotatingObject)]
    RotatingObject,

    /// Siren placement.
    #[task(family = Object, placement = Siren)]
    Siren,

    /// Flat sky dome configuration.
    #[task(family = Environment)]
    FlatSky,

    /// Flat sky cloud layer.
    #[task(family = Environment)]
    FlatSkyLayer,

    /// Global lighting configuration.
    #[task(family = Environment)]
    GlobalLight,

    /// Directional light configuration.
    #[task(family = Environment)]
    Dirlight,

    /// Keyframe serialized for global lighting transitions.
    #[task(family = Environment)]
    GlobalLightKeyframe,

    /// Directional light keyframe.
    #[task(family = Environment)]
    DirlightKeyframe,

    /// Terrain material texture modifier.
    #[task(family = Terrain)]
    TextureModifier,

    /// Terrain height-map modifier.
    #[task(family = Terrain)]
    HeightMap,

    /// Underground-access terrain discard.
    #[task(family = Terrain)]
    DiscardTerrain,

    /// Terrain lightmap tile.
    #[task(family = Terrain)]
    TerrainLightMap,

    /// Lightmap generation metadata.
    #[task(family = Terrain)]
    LightmapInfo,

    /// Controls configuration menu task.
    #[task(family = Ui)]
    ControlsMenu,

    /// Text input dialog task.
    #[task(family = Ui)]
    InputBox,

    /// Selection list dialog task.
    #[task(family = Ui)]
    ListBox,

    /// Scrolling selection list task.
    #[task(family = Ui)]
    ScrollListBox,

    /// Menu screen task.
    #[task(family = Ui)]
    MenuScreen,

    /// Toggle option dialog task.
    #[task(family = Ui)]
    ToggleBox,

    /// AI configuration table task.
    #[task(family = Configuration)]
    HumanAIConfig,

    /// AI configuration profile task.
    #[task(family = Configuration)]
    HumanAIConfigItem,

    /// Weapon configuration parent task.
    #[task(family = Configuration)]
    WeaponConfig,

    /// Real-valued weapon configuration tag task.
    #[task(name = "TagItemReal32", family = Configuration)]
    TagItemRealSingle,

    /// Short-string weapon configuration tag task.
    #[task(name = "TagItemString16", family = Configuration)]
    TagItemStringShort,

    /// Long-string weapon configuration tag task.
    #[task(name = "TagItemString256", family = Configuration)]
    TagItemStringLong,

    /// Integer weapon configuration tag task.
    #[task(name = "TagItemInt32", family = Configuration)]
    TagItemIntWord,

    /// Weapon attachment child task.
    #[task(family = Other)]
    Gun,

    /// MP5SD weapon attachment child task.
    #[task(name = "GunMP5SD", family = Other)]
    GunMp5sd,

    /// Dragunov weapon attachment child task.
    #[task(name = "GunDRAGUNOV", family = Other)]
    GunDragunov,

    /// M16A2 weapon attachment child task.
    #[task(name = "GunM16A2", family = Other)]
    GunRifleCarbine,

    /// SPAS-12 weapon attachment child task.
    #[task(name = "GunSPAS12", family = Other)]
    GunCombatShotgun,

    /// Binocular equipment task.
    #[task(family = Other)]
    Binocular,

    /// Vehicle AI route task family.
    #[task(family = Vehicle)]
    CarAI,

    /// Mission object container task.
    #[task(family = Object)]
    Container,

    /// Terrain cube modifier task.
    #[task(family = Terrain)]
    CubeModifier,

    /// Dynamic object task.
    #[task(family = Object)]
    Dynamic,

    /// Recorded player input playback task.
    #[task(family = Player)]
    HumanPlayerInput,

    /// Model LOD settings task.
    #[task(name = "LODSettings", family = Environment)]
    LodSettings,

    /// Per-model explicit LOD distance settings task.
    #[task(name = "ModelLODSettings", family = Environment)]
    ModelLodSettings,

    /// Renderer mipmap control task.
    #[task(family = Environment)]
    MipMapControl,

    /// Static object task.
    #[task(family = Object)]
    Static,
}

/// Returns every recognized task type in declaration order.
#[must_use]
pub fn all_task_types() -> &'static [TaskType] {
    TaskType::ALL
}
