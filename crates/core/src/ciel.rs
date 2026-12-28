//! The Ciel scenes (CielScenes pages) the sidebar shows: which scenes
//! exist, the address each one loads at, which embedded file a request
//! names, and how a scene's `index.html` is adapted to the app's web view.
//!
//! The pages are written for CieLinux (Qt WebEngine): their CSP allows only
//! `qrc:` sources, and the mini variant's root is opaque black for a
//! luminance key. Served as they are, every script, style and font would be
//! blocked; [`rewrite_document`] maps `qrc:` to `'self'` and links the
//! host stylesheet ([`HOST_STYLE`]) that makes the mini root transparent,
//! which `style-src 'self'` already allows (no inline style, no hash).

use std::borrow::Cow;

/// A scene the sidebar can show ([`scene_for`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scene {
    /// The agent's turn runs (the model writes, or runs other tools), or
    /// subagents still work after it.
    Processing,
    /// The agent runs read-only tools or explores.
    Explorer,
    /// The agent waits, with no subagent running.
    Idle,
    /// The model reasons: a thinking block streams. Native only: it has no
    /// page, and the web view shows Processing's for it ([`Scene::page`]).
    Raphael,
}

impl Scene {
    /// The scenes with a page (CielScenes folder).
    pub const ALL: [Scene; 3] = [Scene::Processing, Scene::Explorer, Scene::Idle];

    /// The scene's name: its page's folder name, `raphael` for Raphael.
    pub fn name(self) -> &'static str {
        match self {
            Scene::Processing => "processing",
            Scene::Explorer => "explorer",
            Scene::Idle => "idle",
            Scene::Raphael => "raphael",
        }
    }

    /// The scene whose page the web view loads for this one: itself, or
    /// Processing for Raphael (no page).
    pub fn page(self) -> Scene {
        match self {
            Scene::Raphael => Scene::Processing,
            scene => scene,
        }
    }

    /// A scene with a page, by its folder name.
    pub fn from_name(name: &str) -> Option<Scene> {
        Scene::ALL.into_iter().find(|scene| scene.name() == name)
    }
}

/// Key of the app's `settings.json`: where the scene shows ([`Placement`]).
pub const SETTINGS_KEY: &str = "cielScene";

/// Where the scene block shows: nowhere (the default), at the foot of the
/// workspaces sidebar, at the very bottom of the right sidebar, or at the
/// bottom of the active agent's task panel (task list style Panel).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Placement {
    #[default]
    Off,
    Left,
    Right,
    Panel,
}

impl Placement {
    pub const ALL: [Placement; 4] = [
        Placement::Off,
        Placement::Left,
        Placement::Right,
        Placement::Panel,
    ];

    /// The saved value: `"off"`, `"left"`, `"right"` or `"panel"`.
    pub fn name(self) -> &'static str {
        match self {
            Placement::Off => "off",
            Placement::Left => "left",
            Placement::Right => "right",
            Placement::Panel => "panel",
        }
    }

    /// The saved choice. `true` is the switch this choice replaced, which
    /// showed the scene in the workspaces sidebar; anything unknown, or
    /// nothing, is off.
    pub fn from_json(value: Option<&serde_json::Value>) -> Self {
        match value {
            Some(serde_json::Value::Bool(true)) => Placement::Left,
            Some(serde_json::Value::String(name)) => Placement::ALL
                .into_iter()
                .find(|placement| placement.name() == name)
                .unwrap_or_default(),
            _ => Placement::Off,
        }
    }

    pub fn to_json(self) -> serde_json::Value {
        serde_json::Value::String(self.name().to_string())
    }
}

/// The switch that picks what the Companion block paints: `true`, the
/// native scenes (mini variant, [`crate::scenes`]) painted by the app,
/// wherever the block is placed, the one [`native_scene`] picks for the
/// agent's [`Scene`], with no web view, no still and no alert overlay;
/// `false`, the CielScenes pages ([`Scene`]) in a web view, as before. A
/// constant while the native scenes are tried out: the web scenes, their
/// assets and their code stay, unused while it is on.
pub const NATIVE_SCENES: bool = true;

/// A scene the app paints natively ([`NATIVE_SCENES`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NativeScene {
    /// [`crate::scenes::raphael`].
    Raphael,
    /// [`crate::scenes::idle`].
    Idle,
    /// [`crate::scenes::explorer`].
    Explorer,
    /// [`crate::scenes::processing`].
    Processing,
}

/// The native scene shown for an agent's [`Scene`] ([`scene_for`]): Idle
/// while it waits, Explorer while it only runs read-only tools, Raphael
/// while the model reasons, Processing for the rest of its turn.
pub fn native_scene(scene: Scene) -> NativeScene {
    match scene {
        Scene::Idle => NativeScene::Idle,
        Scene::Explorer => NativeScene::Explorer,
        Scene::Processing => NativeScene::Processing,
        Scene::Raphael => NativeScene::Raphael,
    }
}

/// The sidebar block's largest side (at 100 % interface size): the mini
/// scene is a circle as wide as the block's shorter side.
pub const BLOCK_MAX: f32 = 200.;
/// Its smallest side: below it the scene isn't worth the room.
pub const BLOCK_MIN: f32 = 96.;
/// The room the block takes below its side (its bottom padding).
pub const BLOCK_PAD: f32 = 8.;
/// The height of the companion's name caption, one line under the scene
/// and above the bottom padding.
pub const BLOCK_CAPTION: f32 = 18.;
/// The least the content above keeps (the workspace list, the right
/// sidebar's panel or the task panel's cards; about five rows): it has
/// priority, so the block yields first.
pub const LIST_MIN: f32 = 180.;

/// The side of the sidebar's scene block, at 100 % interface size, or
/// `None` when it doesn't fit. `width` is the room across, inside the
/// block's padding; `list_room` the height the content above (the
/// workspace list, or the right sidebar's panel) would have without the
/// block. Measured against the room without the block, the
/// answer doesn't flip once the block takes its share.
pub fn block_side(width: f32, list_room: f32) -> Option<f32> {
    let side = width.min(BLOCK_MAX);
    (side >= BLOCK_MIN && list_room - block_room(side) >= LIST_MIN).then_some(side)
}

/// The height a block of `side` takes from the content above it: the
/// scene, the name caption under it and the bottom padding.
pub fn block_room(side: f32) -> f32 {
    side + BLOCK_CAPTION + BLOCK_PAD
}

/// Key of the app's `settings.json`: the name the person gives the
/// companion (the scene). Missing or empty: the localized default.
pub const COMPANION_NAME_KEY: &str = "companionName";
/// The longest companion name kept, in characters.
pub const COMPANION_NAME_MAX: usize = 32;

/// `text` as a companion name: trimmed and cut to [`COMPANION_NAME_MAX`]
/// characters (trimmed again after the cut); `None` when nothing is left.
pub fn companion_name(text: &str) -> Option<String> {
    let cut: String = text.trim().chars().take(COMPANION_NAME_MAX).collect();
    let name = cut.trim_end();
    (!name.is_empty()).then(|| name.to_string())
}

/// The name saved under [`COMPANION_NAME_KEY`], kept as [`companion_name`]
/// keeps it; `None` for anything but a non-empty string.
pub fn saved_companion_name(value: Option<&serde_json::Value>) -> Option<String> {
    value
        .and_then(serde_json::Value::as_str)
        .and_then(companion_name)
}

/// The saved value of a companion name (`null` removes it).
pub fn companion_name_json(name: Option<&str>) -> serde_json::Value {
    name.map_or(serde_json::Value::Null, |name| {
        serde_json::Value::String(name.to_string())
    })
}

/// The name the caption shows: the saved one, or `default` (the
/// interface language's "Companion").
pub fn companion_caption<'a>(saved: Option<&'a str>, default: &'a str) -> &'a str {
    saved.unwrap_or(default)
}

/// What an agent tab is doing, as far as its scene cares: whether its turn
/// runs, how many of the tool calls still running only explore
/// ([`is_exploring_tool`]), whether the model is inside a reasoning
/// (thinking) block, and how many of its subagents run and how many of those
/// only explore ([`is_exploring_agent`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AgentActivity {
    pub turn_running: bool,
    pub running_tools: usize,
    pub exploring_tools: usize,
    pub reasoning: bool,
    pub running_subagents: usize,
    pub exploring_subagents: usize,
}

impl AgentActivity {
    /// The activity a conversation shows: its turn, the tool items still
    /// [`ToolStatus::Running`](crate::transcript::ToolStatus), and whether
    /// the message streaming now ends in a thinking block.
    ///
    /// Reasoning is known only from the provider's thinking events (Pi's
    /// `message_update` `thinking_start` / `thinking_delta`): a thinking
    /// block is the latest block of the message being streamed from its
    /// first event until the next block starts (text or a tool call) or the
    /// message ends. A provider or model that sends no thinking events never
    /// reasons here; one that streams reasoning back into an earlier block
    /// after text began (`openai-completions` may) reads as writing.
    ///
    /// A conversation doesn't say which subagents still run (one in the
    /// background outlives its call): [`Self::with_subagents`] adds them.
    pub fn of(transcript: &crate::transcript::Transcript) -> Self {
        use crate::transcript::{Block, Item, ToolStatus};
        let reasoning = transcript
            .streaming_item()
            .and_then(|at| transcript.items.get(at))
            .is_some_and(|item| {
                matches!(
                    item,
                    Item::Assistant {
                        blocks,
                        streaming: true,
                        ..
                    } if matches!(blocks.last(), Some(Block::Thinking(_)))
                )
            });
        let mut activity = AgentActivity {
            turn_running: transcript.running,
            reasoning,
            ..AgentActivity::default()
        };
        // Running calls are the latest ones: stop once all were seen.
        let mut left = transcript.running_tools();
        for item in transcript.items.iter().rev() {
            if left == 0 {
                break;
            }
            if let Item::Tool {
                name,
                args,
                status: ToolStatus::Running,
                ..
            } = item
            {
                left -= 1;
                activity.running_tools += 1;
                if is_exploring_tool(name, args) {
                    activity.exploring_tools += 1;
                }
            }
        }
        activity
    }

    /// This activity with the subagents that run now, by their agent's name.
    pub fn with_subagents<'a>(mut self, running: impl IntoIterator<Item = &'a str>) -> Self {
        for agent in running {
            self.running_subagents += 1;
            if is_exploring_agent(agent) {
                self.exploring_subagents += 1;
            }
        }
        self
    }
}

/// The scene an agent shows: [`Scene::Idle`] while it waits (neither a turn
/// nor a subagent runs, which includes a backend that is not running or
/// exited); with its turn over and subagents still running,
/// [`Scene::Explorer`] when they all only explore and [`Scene::Processing`]
/// otherwise;
/// [`Scene::Explorer`] while its turn runs only exploring tools (at least
/// one, every one [`is_exploring_tool`]); [`Scene::Processing`] while it
/// runs any other tool; with no tool running, [`Scene::Raphael`] while the
/// model reasons and [`Scene::Processing`] otherwise (it writes its reply
/// or a tool call). A running tool wins over a reasoning block.
pub fn scene_for(activity: &AgentActivity) -> Scene {
    if !activity.turn_running {
        if activity.running_subagents == 0 {
            Scene::Idle
        } else if activity.exploring_subagents == activity.running_subagents {
            Scene::Explorer
        } else {
            Scene::Processing
        }
    } else if activity.running_tools > 0 {
        if activity.exploring_tools == activity.running_tools {
            Scene::Explorer
        } else {
            Scene::Processing
        }
    } else if activity.reasoning {
        Scene::Raphael
    } else {
        Scene::Processing
    }
}

/// Whether a tool call only explores: the read-only `read`, `grep`, `find`
/// and `ls` (also namespaced, `server__read`), or a `subagent_run` whose
/// `agent` names an explorer (`explore`, `gentle-ai-explore`).
pub fn is_exploring_tool(name: &str, args: &serde_json::Value) -> bool {
    let name = name.rsplit("__").next().unwrap_or(name);
    match name {
        "read" | "grep" | "find" | "ls" => true,
        "subagent_run" => args["agent"].as_str().is_some_and(is_exploring_agent),
        _ => false,
    }
}

/// Whether a subagent's `agent` names an explorer (`explore`,
/// `gentle-ai-explore`).
fn is_exploring_agent(agent: &str) -> bool {
    agent.to_ascii_lowercase().contains("explore")
}

/// The folder every scene shares (alert overlay, fonts, host stylesheet).
pub const SHARED: &str = "shared";

/// Where the host stylesheet is served from.
pub const HOST_STYLE_PATH: &str = "shared/host.css";

/// The host stylesheet: the mini variant's root shows what is behind the
/// page instead of the luminance key's black.
pub const HOST_STYLE: &str = "html.scene-mini{background:transparent!important}\n";

/// The `<link>` [`rewrite_document`] adds to a scene's head (relative to
/// `<scene>/index.html`).
pub const HOST_STYLE_LINK: &str = r#"<link rel="stylesheet" href="../shared/host.css" />"#;

/// Where the host script is served from.
pub const HOST_SCRIPT_PATH: &str = "shared/host.js";

/// The host script: `cielSound(kind)` plays the alert's imported sound
/// once ([`sound_path`]), and a page that loads with `sound=<kind>` in its
/// fragment ([`scene_path_with_sound`]) plays it as it loads. A sound that
/// is missing or can't play stays silent.
pub const HOST_SCRIPT: &str = "(function(){window.cielSound=function(k){try{var a=new Audio(\"/sounds/\"+encodeURIComponent(k));var p=a.play();if(p&&p.catch)p.catch(function(){})}catch(e){}};var m=/[#&]sound=(failed|warning)(?:&|$)/.exec(location.hash);if(m)window.cielSound(m[1])})();\n";

/// The `<script>` [`rewrite_document`] adds to a scene's head (relative to
/// `<scene>/index.html`), after [`HOST_STYLE_LINK`].
pub const HOST_SCRIPT_TAG: &str = r#"<script src="../shared/host.js"></script>"#;

/// The path (relative to the scene origin) a scene loads at: its page's
/// ([`Scene::page`]) mini variant at 30 frames per second.
pub fn scene_path(scene: Scene) -> String {
    format!("{}/index.html?variant=mini&fps=30", scene.page().name())
}

/// An alert the scene draws over itself (CielScenes `alert-overlay.js`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alert {
    /// A tool call failed (a test, a command, a read).
    Failed,
    /// A decision waits for the user.
    Warning,
}

impl Alert {
    pub const ALL: [Alert; 2] = [Alert::Failed, Alert::Warning];

    /// Key of the app's `settings.json`: the name of the alert's imported
    /// sound in [`SOUNDS_DIR`] (absent: silent).
    pub fn sound_key(self) -> &'static str {
        match self {
            Alert::Failed => "cielFailedSound",
            Alert::Warning => "cielWarningSound",
        }
    }

    /// The overlay's name for it.
    pub fn name(self) -> &'static str {
        match self {
            Alert::Failed => "failed",
            Alert::Warning => "warning",
        }
    }

    /// The native overlay that shows it.
    pub fn overlay_kind(self) -> crate::scenes::alert::AlertKind {
        match self {
            Alert::Failed => crate::scenes::alert::AlertKind::Failed,
            Alert::Warning => crate::scenes::alert::AlertKind::Warning,
        }
    }
}

/// How long the page shows an alert, in milliseconds: a failure a few
/// seconds; a warning as long as the decision waits (an hour, taken down
/// as soon as it is answered).
pub fn alert_ms(alert: Alert) -> u64 {
    match alert {
        Alert::Failed => 5_000,
        Alert::Warning => 3_600_000,
    }
}

/// What the scene's agent shows an alert for: how many of its tool calls
/// failed so far ([`Transcript::tool_failures`](crate::transcript::Transcript::tool_failures))
/// and whether a decision waits for the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AlertSignals {
    pub failures: u64,
    pub waiting: bool,
}

/// A change to the alert on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertChange {
    Show(Alert),
    Hide,
}

/// What the alert does when the scene's agent goes from `before` to `now`
/// while `showing` is on the page. `before` is `None` when the scene just
/// started following this agent (another tab): failures it had before
/// show nothing, and the last agent's alert goes. A new failure shows
/// [`Alert::Failed`], which beats a warning; a decision that starts
/// waiting shows [`Alert::Warning`] until it is answered.
pub fn alert_change(
    before: Option<AlertSignals>,
    now: AlertSignals,
    showing: Option<Alert>,
) -> Option<AlertChange> {
    if before.is_some_and(|before| now.failures > before.failures) {
        return Some(AlertChange::Show(Alert::Failed));
    }
    let rose = now.waiting && before.is_none_or(|before| !before.waiting);
    match showing {
        Some(Alert::Failed) if before.is_some() => None,
        Some(Alert::Warning) if now.waiting && before.is_some() => None,
        _ if rose => Some(AlertChange::Show(Alert::Warning)),
        Some(_) if before.is_none() || !now.waiting => Some(AlertChange::Hide),
        _ => None,
    }
}

/// The alerts whose sound a pane's agent plays going from `before` to
/// `now`, failed first: a new tool failure, a decision that starts
/// waiting. Every pane plays its own, seen or not ([`Placement::Panel`]).
pub fn alert_sounds(before: AlertSignals, now: AlertSignals) -> Vec<Alert> {
    let failed = now.failures > before.failures;
    let waits = now.waiting && !before.waiting;
    [(failed, Alert::Failed), (waits, Alert::Warning)]
        .into_iter()
        .filter_map(|(sounds, alert)| sounds.then_some(alert))
        .collect()
}

/// The alert a pane's own scene shows now: its agent's current state. A
/// failure (`failed_ms_ago`: milliseconds since its last one) while its
/// alert lasts, else a decision that waits; a failure that already played
/// out shows nothing again.
pub fn pane_alert(failed_ms_ago: Option<u64>, waiting: bool) -> Option<Alert> {
    if failed_ms_ago.is_some_and(|ago| ago < alert_ms(Alert::Failed)) {
        Some(Alert::Failed)
    } else {
        waiting.then_some(Alert::Warning)
    }
}

/// The script that applies `change` to a loaded scene page (through the
/// overlay's `cielinuxAlertCommand`; nothing when the page has none).
pub fn alert_script(change: AlertChange) -> String {
    let command = match change {
        AlertChange::Show(alert) => format!(
            r#"{{"type":"show","kind":"{}","duration":{}}}"#,
            alert.name(),
            alert_ms(alert)
        ),
        AlertChange::Hide => r#"{"type":"hide"}"#.to_string(),
    };
    format!("window.cielinuxAlertCommand&&cielinuxAlertCommand('{command}')")
}

/// [`scene_path`], showing `alert` for its remaining milliseconds as the
/// page loads (the overlay's `#kind=…&duration=…`): a scene that changes
/// while an alert shows keeps it.
pub fn scene_path_with_alert(scene: Scene, alert: Option<(Alert, u64)>) -> String {
    let path = scene_path(scene);
    match alert {
        Some((alert, ms)) => format!("{path}#kind={}&duration={ms}", alert.name()),
        None => path,
    }
}

/// The folder, next to the app's `settings.json`, the imported alert
/// sounds are copied into. No sound ships with the app.
pub const SOUNDS_DIR: &str = "ciel-sounds";

/// The kinds of file an alert sound can be (lowercase extensions).
pub const SOUND_EXTENSIONS: [&str; 3] = ["wav", "mp3", "ogg"];

/// The largest sound file imported: the page reads it whole each time.
pub const SOUND_MAX_BYTES: u64 = 10 * 1024 * 1024;

/// The name a sound imported from `source` gets in [`SOUNDS_DIR`]: the
/// alert's name with the source's extension, lowercase
/// (`Boom.WAV` → `failed.wav`). `None` when it isn't a WAV, MP3 or OGG.
pub fn sound_file_name(alert: Alert, source: &std::path::Path) -> Option<String> {
    let extension = source.extension()?.to_str()?.to_ascii_lowercase();
    SOUND_EXTENSIONS
        .contains(&extension.as_str())
        .then(|| format!("{}.{extension}", alert.name()))
}

/// The sound saved for `alert` (its [`Alert::sound_key`] value): only one
/// of the names [`sound_file_name`] gives it, so the setting never names
/// another file. `None` (silent) for anything else, or nothing.
pub fn saved_sound(alert: Alert, value: Option<&serde_json::Value>) -> Option<String> {
    let name = value?.as_str()?;
    let extension = name.strip_prefix(alert.name())?.strip_prefix('.')?;
    SOUND_EXTENSIONS
        .contains(&extension)
        .then(|| name.to_string())
}

/// The Content-Type of an imported sound, by its extension.
pub fn sound_content_type(name: &str) -> Option<&'static str> {
    Some(match name.rsplit_once('.')?.1 {
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        _ => return None,
    })
}

/// Where the scene origin serves `alert`'s imported sound.
pub fn sound_path(alert: Alert) -> String {
    format!("sounds/{}", alert.name())
}

/// The alert whose sound `path` (a request's path, without its leading
/// `/`) asks for.
pub fn sound_request(path: &str) -> Option<Alert> {
    Alert::ALL
        .into_iter()
        .find(|alert| sound_path(*alert) == path)
}

/// The script that plays `alert`'s sound once on a loaded scene page
/// (through the host script's `cielSound`).
pub fn sound_script(alert: Alert) -> String {
    format!("window.cielSound&&cielSound('{}')", alert.name())
}

/// [`scene_path_with_alert`], also playing `sound` once as the page loads.
pub fn scene_path_with_sound(
    scene: Scene,
    alert: Option<(Alert, u64)>,
    sound: Option<Alert>,
) -> String {
    let path = scene_path_with_alert(scene, alert);
    match sound {
        Some(sound) if alert.is_some() => format!("{path}&sound={}", sound.name()),
        Some(sound) => format!("{path}#sound={}", sound.name()),
        None => path,
    }
}

/// How often the scene's still is taken again while it shows, at most.
pub const STILL_EVERY_MS: u64 = 2000;

/// How long a page that started loading gets to draw before its still is
/// taken.
pub const STILL_SETTLE_MS: u64 = 1000;

/// What decides whether the scene's still is taken now: the picture drawn
/// in its place while something covers its native view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StillClock {
    /// The page runs and shows, uncovered: only then is it on screen to
    /// take.
    pub visible: bool,
    /// The app's window is the active one.
    pub window_active: bool,
    /// A still was asked for and hasn't come back.
    pub taking: bool,
    /// Milliseconds since the page showing started loading.
    pub since_load_ms: u64,
    /// Milliseconds since this page's last still was asked for; `None`
    /// when it has none yet.
    pub since_still_ms: Option<u64>,
}

/// Take the scene's still now: once a visible page has had time to draw,
/// then again every [`STILL_EVERY_MS`] while the window is active. One at
/// a time, and none while the page is hidden, off or covered.
pub fn still_due(clock: StillClock) -> bool {
    if !clock.visible || clock.taking || clock.since_load_ms < STILL_SETTLE_MS {
        return false;
    }
    match clock.since_still_ms {
        None => true,
        Some(ms) => clock.window_active && ms >= STILL_EVERY_MS,
    }
}

/// How long a native Companion scene stays on screen at least, in
/// milliseconds, before another takes its place.
pub const SCENE_HOLD_MS: u64 = 1_000;

/// What a native scene view does about the scene its agent wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneSwitch {
    /// Keep the shown scene: it is the one wanted.
    Keep,
    /// Show the wanted scene now.
    Now,
    /// Keep the shown scene this many milliseconds more, then show the
    /// one wanted by then.
    Wait(u64),
}

/// Whether a native scene shown for `shown_ms` gives way now to the one
/// wanted (`differs`: it isn't the shown one): a scene stays at least
/// [`SCENE_HOLD_MS`]; a change asked for sooner waits out the rest.
pub fn scene_switch(shown_ms: u64, differs: bool) -> SceneSwitch {
    if !differs {
        SceneSwitch::Keep
    } else if shown_ms >= SCENE_HOLD_MS {
        SceneSwitch::Now
    } else {
        SceneSwitch::Wait(SCENE_HOLD_MS - shown_ms)
    }
}

/// Frames per second the native scenes paint at most by default
/// ([`CompanionFps::Sixty`]).
pub const RAPHAEL_FPS: f64 = 60.;

/// Key of the app's `settings.json`: the native scenes' frame rate
/// ([`CompanionFps`]).
pub const COMPANION_FPS_KEY: &str = "companionFps";

/// The most frames a second the native Companion scenes paint: 30 or 60
/// (the default, [`RAPHAEL_FPS`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CompanionFps {
    Thirty,
    #[default]
    Sixty,
}

impl CompanionFps {
    pub const ALL: [CompanionFps; 2] = [CompanionFps::Thirty, CompanionFps::Sixty];

    /// Frames per second.
    pub fn fps(self) -> f64 {
        match self {
            CompanionFps::Thirty => 30.,
            CompanionFps::Sixty => RAPHAEL_FPS,
        }
    }

    /// The saved choice: the number 30 or 60; anything else, or nothing,
    /// is 60.
    pub fn from_json(value: Option<&serde_json::Value>) -> Self {
        match value.and_then(serde_json::Value::as_u64) {
            Some(30) => CompanionFps::Thirty,
            _ => CompanionFps::Sixty,
        }
    }

    /// The saved value: the number 30 or 60.
    pub fn to_json(self) -> serde_json::Value {
        match self {
            CompanionFps::Thirty => serde_json::json!(30),
            CompanionFps::Sixty => serde_json::json!(60),
        }
    }
}

/// Paces a native scene on the display's refresh: every refresh asks
/// [`RaphaelPacer::paint_at`] whether it paints a new frame, so the scene
/// keeps to the chosen rate ([`CompanionFps`]) on a faster display and to
/// the display's own rate on a slower one. The scene's clock is not the
/// pacer's: frames show the scene at the time they paint, so it moves at
/// the same speed at any rate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RaphaelPacer {
    /// When the next frame is due, in milliseconds on the caller's clock.
    due_ms: Option<f64>,
}

impl RaphaelPacer {
    /// Whether the refresh at `now_ms` paints a new frame at `fps` frames
    /// a second at most. Frames fall due every 1/`fps` of a second; a
    /// refresh up to a quarter of that early paints the frame due (so a
    /// 60 Hz display's jitter skips none), and one later than a quarter
    /// starts the cadence over from itself instead of painting the missed
    /// frames. A new `fps` applies from the next frame due.
    pub fn paint_at(&mut self, now_ms: f64, fps: f64) -> bool {
        let interval = 1000. / fps;
        let slack = interval / 4.;
        self.due_ms = match self.due_ms {
            Some(due) if now_ms + slack < due => return false,
            Some(due) if now_ms - due <= slack => Some(due + interval),
            _ => Some(now_ms + interval),
        };
        true
    }
}

/// A native scene's clock that stands still while its window holds motion
/// (behind, without Animate in the background) and resumes from the same
/// frame when motion runs again: the scene time is the time given less
/// every stretch held. While held, any redraw shows the frame it held, so
/// a scene that asks for no frames doesn't creep forward on the window's
/// other redraws.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotionClock {
    /// Time held by the stretches before.
    held: f64,
    /// The time it holds at, while held.
    held_at: Option<f64>,
}

impl MotionClock {
    /// The scene time at `ms` (the caller's clock).
    pub fn ms(&self, ms: f64) -> f64 {
        self.held_at.unwrap_or(ms) - self.held
    }

    /// Whether it runs.
    pub fn running(&self) -> bool {
        self.held_at.is_none()
    }

    /// Hold at `ms` (the time of the frame to keep showing); already held,
    /// it keeps the frame it holds.
    pub fn hold(&mut self, ms: f64) {
        self.held_at.get_or_insert(ms);
    }

    /// Run again from `ms` on, from the frame it held; running, nothing
    /// changes.
    pub fn run(&mut self, ms: f64) {
        if let Some(at) = self.held_at.take() {
            self.held += (ms - at).max(0.);
        }
    }
}

/// A run of a native frame's ops painted as one piece, in order: shapes
/// (circles, polygons and lines) painted together, or one image stamp,
/// painted on its own so its alpha can apply to the whole image (GPUI
/// draws images at an element's opacity only).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaintRun {
    Shapes(std::ops::Range<usize>),
    Stamp(usize),
}

/// `ops` (of any native scene) split into [`PaintRun`]s, in paint order.
pub fn paint_runs<I>(ops: &[crate::scenes::kit::frame::Op<I>]) -> Vec<PaintRun> {
    let mut runs = Vec::new();
    let mut shapes: Option<usize> = None;
    for (at, op) in ops.iter().enumerate() {
        if matches!(op, crate::scenes::kit::frame::Op::Stamp { .. }) {
            if let Some(start) = shapes.take() {
                runs.push(PaintRun::Shapes(start..at));
            }
            runs.push(PaintRun::Stamp(at));
        } else {
            shapes.get_or_insert(at);
        }
    }
    if let Some(start) = shapes {
        runs.push(PaintRun::Shapes(start..ops.len()));
    }
    runs
}

/// The turn about `centre` that carries `reference` onto `now`, vertex for
/// vertex within `tolerance` pixels, as `(sin, cos)`; `None` when `now` is
/// anything else (another shape, size or centre). The glyph rings only
/// turn from frame to frame, so their fill is tessellated once and turned.
pub fn rigid_turn(
    reference: &[Vec<crate::scenes::raphael::frame::Point>],
    now: &[Vec<crate::scenes::raphael::frame::Point>],
    centre: crate::scenes::raphael::frame::Point,
    tolerance: f32,
) -> Option<(f32, f32)> {
    if reference.len() != now.len() || reference.iter().zip(now).any(|(a, b)| a.len() != b.len()) {
        return None;
    }
    let (cx, cy) = (f64::from(centre.x), f64::from(centre.y));
    let offset =
        |q: &crate::scenes::raphael::frame::Point| (f64::from(q.x) - cx, f64::from(q.y) - cy);
    // The turn is read off the first vertex away from the centre, then
    // every vertex must agree with it.
    let anchor = reference
        .iter()
        .flatten()
        .zip(now.iter().flatten())
        .find(|(a, _)| {
            let (x, y) = offset(a);
            x.hypot(y) > 1.
        });
    let (sin, cos) = match anchor {
        Some((a, b)) => {
            let ((ax, ay), (bx, by)) = (offset(a), offset(b));
            (by.atan2(bx) - ay.atan2(ax)).sin_cos()
        }
        None => (0., 1.),
    };
    let tolerance = f64::from(tolerance);
    let fits = reference
        .iter()
        .flatten()
        .zip(now.iter().flatten())
        .all(|(a, b)| {
            let ((ax, ay), (bx, by)) = (offset(a), offset(b));
            (ax * cos - ay * sin - bx).abs() <= tolerance
                && (ax * sin + ay * cos - by).abs() <= tolerance
        });
    fits.then_some((sin as f32, cos as f32))
}

/// A frame origin at `scale`, in device pixels, split for a
/// [`TurningMask`]: the whole device pixel at or before it, and the rest,
/// rounded to a quarter of a device pixel. A mask baked for one rest draws
/// wherever the frame moves by whole device pixels.
pub fn device_snap(origin: f32, scale: f32) -> (f32, f32) {
    let at = (origin * scale * 4.).round() / 4.;
    (at.floor(), at - at.floor())
}

/// A shape that only turns about a centre, baked once as an alpha mask
/// (GPUI rasterizes the SVG once into its atlas) and drawn turned, instead
/// of filling its triangles every frame.
#[derive(Clone, Debug, PartialEq)]
pub struct TurningMask {
    /// The square the mask covers, from the frame origin's whole device
    /// pixel ([`device_snap`]): its left and top edges and its side, in
    /// whole device pixels.
    pub left: f32,
    pub top: f32,
    pub side: f32,
    /// The shape, filled nonzero, `side / scale` logical pixels across.
    pub svg: String,
}

/// How a [`TurningMask`] inks its shape, as the painter would draw it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MaskInk {
    /// Polygons filled with the nonzero rule as one path.
    Fill,
    /// One polyline stroked `width` wide with mitered joins (miter limit
    /// 4, as GPUI's stroker), closed or with round caps.
    Stroke { width: f32, closed: bool },
}

/// `shapes` (frame pixels) inked by `ink` as a [`TurningMask`], for a
/// frame whose origin lies `rest` device pixels past a whole one at
/// `scale`: a square on whole device pixels round `centre` that holds the
/// shape at any turn. `None` when there is nothing to ink (no polygon of
/// three points, no line of two).
pub fn turning_mask(
    shapes: &[Vec<crate::scenes::raphael::frame::Point>],
    ink: MaskInk,
    centre: crate::scenes::raphael::frame::Point,
    rest: (f32, f32),
    scale: f32,
) -> Option<TurningMask> {
    use std::fmt::Write as _;
    let (least, margin, style) = match ink {
        MaskInk::Fill => (3, 0., r#"fill-rule="nonzero""#.to_string()),
        MaskInk::Stroke { width, closed } => (
            2,
            // A miter reaches at most its limit (4) times half the width.
            2. * width,
            format!(
                r##"fill="none" stroke="#000" stroke-width="{width}" stroke-linejoin="miter" stroke-miterlimit="4" stroke-linecap="{}""##,
                if closed { "butt" } else { "round" }
            ),
        ),
    };
    let close = !matches!(ink, MaskInk::Stroke { closed: false, .. });
    let inked = || shapes.iter().filter(move |shape| shape.len() >= least);
    let reach = inked()
        .flatten()
        .map(|q| (q.x - centre.x).hypot(q.y - centre.y))
        .reduce(f32::max)?;
    let (cx, cy) = (rest.0 + centre.x * scale, rest.1 + centre.y * scale);
    // One device pixel of room for the edges' anti-aliasing.
    let reach = (reach + margin) * scale + 1.;
    let (left, top) = ((cx - reach).floor(), (cy - reach).floor());
    let side = ((cx + reach).ceil() - left).max((cy + reach).ceil() - top);
    let mut path = String::new();
    for shape in inked() {
        for (i, q) in shape.iter().enumerate() {
            let x = (rest.0 + q.x * scale - left) / scale;
            let y = (rest.1 + q.y * scale - top) / scale;
            let _ = write!(path, "{}{x:.3} {y:.3}", if i == 0 { 'M' } else { 'L' });
        }
        if close {
            path.push('Z');
        }
    }
    let across = side / scale;
    Some(TurningMask {
        left,
        top,
        side,
        svg: format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{across}" height="{across}" viewBox="0 0 {across} {across}"><path {style} d="{path}"/></svg>"#
        ),
    })
}

/// The fewest slices a round cap is fanned in.
const CAP_MIN_SLICES: usize = 4;
/// The most slices a round cap is fanned in.
const CAP_MAX_SLICES: usize = 16;

/// The triangles of a round cap of `radius` at a line's `end`, bulging
/// along `outward` (away from the line, any length): a half disc fanned
/// from `end`, wholly beyond the line's butt end, so the two never
/// overlap. GPUI's stroker draws butt caps only. None for an `outward` of
/// no length or a `radius` that is not positive. The turns of the slices
/// come from a table ([`cap_turns`]), so a cap allocates nothing and
/// works out no sines.
pub fn round_cap(
    end: crate::scenes::raphael::frame::Point,
    outward: crate::scenes::raphael::frame::Point,
    radius: f32,
) -> impl ExactSizeIterator<Item = [crate::scenes::raphael::frame::Point; 3]> {
    use crate::scenes::raphael::frame::Point;
    let length = outward.x.hypot(outward.y);
    let turns: &[(f32, f32)] = if length > 0. && radius > 0. {
        cap_turns(((radius * 3.).ceil() as usize).clamp(CAP_MIN_SLICES, CAP_MAX_SLICES))
    } else {
        &[]
    };
    let (dx, dy) = (outward.x / length, outward.y / length);
    // Across the line: one side of the half disc to the other.
    let (nx, ny) = (-dy, dx);
    let at = move |i: usize| {
        let (s, c) = turns[i];
        Point {
            x: end.x + radius * (nx * c + dx * s),
            y: end.y + radius * (ny * c + dy * s),
        }
    };
    // A cap of `slices` slices has `slices + 1` turns.
    let slices = turns.len().saturating_sub(1);
    (0..slices).map(move |i| [end, at(i), at(i + 1)])
}

/// The `(sin, cos)` of `PI * i / slices` for `i` in `0..=slices`, for a
/// round cap of `slices` slices ([`CAP_MIN_SLICES`] to [`CAP_MAX_SLICES`]):
/// the very values `sin_cos` gives, worked out once for every cap.
fn cap_turns(slices: usize) -> &'static [(f32, f32)] {
    // One row per slice count, each with room for the most turns.
    const COUNTS: usize = CAP_MAX_SLICES - CAP_MIN_SLICES + 1;
    static TURNS: std::sync::LazyLock<[[(f32, f32); CAP_MAX_SLICES + 1]; COUNTS]> =
        std::sync::LazyLock::new(|| {
            std::array::from_fn(|k| {
                let slices = k + CAP_MIN_SLICES;
                std::array::from_fn(|i| {
                    let angle = std::f32::consts::PI * i as f32 / slices as f32;
                    angle.sin_cos()
                })
            })
        });
    &TURNS[slices - CAP_MIN_SLICES][..=slices]
}

/// The two triangles of a line from `from` to `to`, `width` wide with butt
/// ends: what GPUI's stroker makes of it, without building a path. `None`
/// for a line of no length or width.
pub fn segment_quad(
    from: crate::scenes::raphael::frame::Point,
    to: crate::scenes::raphael::frame::Point,
    width: f32,
) -> Option<[[crate::scenes::raphael::frame::Point; 3]; 2]> {
    use crate::scenes::raphael::frame::Point;
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx.hypot(dy);
    if !(length > 0. && width > 0.) {
        return None;
    }
    // Half the width across the line.
    let (nx, ny) = (-dy / length * width / 2., dx / length * width / 2.);
    let side = |q: Point, sign: f32| Point {
        x: q.x + sign * nx,
        y: q.y + sign * ny,
    };
    let (a, b) = (side(from, 1.), side(to, 1.));
    let (c, d) = (side(to, -1.), side(from, -1.));
    Some([[a, b, c], [a, c, d]])
}

/// A line's alpha as one of 256 steps (what an 8-bit target shows): lines
/// of a batch with the same step are stroked as one path.
pub fn alpha_step(alpha: f32) -> u8 {
    (alpha.clamp(0., 1.) * 255.).round() as u8
}

/// The lines of a batch grouped by [`alpha_step`], as the painter strokes
/// them (one path per step): the steps above 0 that have lines, ascending,
/// each with its lines' indices in batch order (a line of step 0 shows
/// nothing). One grouping is reused batch after batch, so grouping
/// allocates only while batches grow.
pub struct AlphaStepGroups {
    /// The lines' indices, by step and then in batch order.
    order: Vec<usize>,
    /// Where each step's lines start in `order`; `starts[256]` is the end.
    starts: [usize; 257],
}

impl Default for AlphaStepGroups {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            starts: [0; 257],
        }
    }
}

impl AlphaStepGroups {
    /// Group the lines of `alphas` (one alpha a line, in batch order),
    /// replacing the last grouping.
    pub fn group(&mut self, alphas: impl Iterator<Item = f32> + Clone) {
        let mut counts = [0usize; 256];
        for alpha in alphas.clone() {
            counts[usize::from(alpha_step(alpha))] += 1;
        }
        let mut start = 0;
        for (step, count) in counts.iter().enumerate() {
            self.starts[step] = start;
            start += count;
        }
        self.starts[256] = start;
        self.order.clear();
        self.order.resize(start, 0);
        let mut next = self.starts;
        for (line, alpha) in alphas.enumerate() {
            let step = usize::from(alpha_step(alpha));
            self.order[next[step]] = line;
            next[step] += 1;
        }
    }

    /// The steps above 0 that have lines, ascending, each with its lines'
    /// indices in batch order.
    pub fn steps(&self) -> impl Iterator<Item = (u8, &[usize])> {
        (1..=u8::MAX).filter_map(|step| {
            let step_at = usize::from(step);
            let lines = &self.order[self.starts[step_at]..self.starts[step_at + 1]];
            (!lines.is_empty()).then_some((step, lines))
        })
    }
}

/// The streamed image (one that changes as the scene runs, as Raphael's
/// nebula) to bake now, off the UI thread: the one the frame wants, unless
/// it is the one `ready` (drawn meanwhile, however old) or another bake of
/// that stream is on its way (one at a time; the next frame asks again).
pub fn stream_to_bake<I: Copy + PartialEq>(
    wanted: I,
    ready: Option<I>,
    baking: Option<I>,
) -> Option<I> {
    (ready != Some(wanted) && baking.is_none()).then_some(wanted)
}

/// The Content-Type of a servable file, by extension.
pub fn content_type(path: &str) -> Option<&'static str> {
    let extension = path.rsplit_once('.')?.1;
    Some(match extension {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "ttf" => "font/ttf",
        _ => return None,
    })
}

/// `path` (a request's path, without its leading `/`, query or fragment)
/// when it names a servable scene file: under a known scene's folder or
/// [`SHARED`], plain segments only (no empty, dot or dot-dot segments, no
/// backslashes, colons or escapes) and a known file type. `None` otherwise.
pub fn resolve(path: &str) -> Option<&str> {
    if path.is_empty() || path.starts_with('/') {
        return None;
    }
    let plain = |segment: &str| {
        !segment.is_empty()
            && !segment.starts_with('.')
            && !segment.contains(['\\', ':', '%', '?', '#'])
    };
    let mut segments = path.split('/');
    let root = segments.next()?;
    if root != SHARED && Scene::from_name(root).is_none() {
        return None;
    }
    let mut rest = 0;
    for segment in segments {
        if !plain(segment) {
            return None;
        }
        rest += 1;
    }
    (rest > 0 && content_type(path).is_some()).then_some(path)
}

/// `path` is a scene's page (`<scene>/index.html`), which is rewritten.
pub fn is_scene_document(path: &str) -> bool {
    path.strip_suffix("/index.html")
        .is_some_and(|scene| Scene::from_name(scene).is_some())
}

/// A scene page adapted to the app: the first CSP meta tag's `qrc:`
/// sources become `'self'` and, unless it names its own, `media-src
/// 'self'` is added for the alert sounds (every other directive
/// untouched); the head links [`HOST_STYLE_PATH`] and [`HOST_SCRIPT_PATH`]
/// once. Every other byte is kept.
pub fn rewrite_document(html: &str) -> String {
    let mut out = rewrite_csp(html);
    for tag in [HOST_STYLE_LINK, HOST_SCRIPT_TAG] {
        if !out.contains(tag) {
            let at = find_ignore_case(&out, "</head>").unwrap_or(0);
            out.insert_str(at, tag);
        }
    }
    out
}

/// `html` with the first CSP meta tag's `content` rewritten.
fn rewrite_csp(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut from = 0;
    while let Some(start) = lower[from..].find("<meta").map(|at| from + at) {
        let end = lower[start..]
            .find('>')
            .map_or(lower.len(), |at| start + at);
        let tag = &lower[start..end];
        if tag.contains("http-equiv=\"content-security-policy\"")
            && let Some(open) = tag.find("content=\"").map(|at| start + at + 9)
            && let Some(close) = lower[open..end].find('"').map(|at| open + at)
        {
            let policy = with_media(replace_qrc(&html[open..close]));
            return format!("{}{}{}", &html[..open], policy, &html[close..]);
        }
        from = end;
    }
    html.to_string()
}

/// `policy` with `media-src 'self'` at its end, unless it has a
/// `media-src` directive already.
fn with_media(policy: String) -> String {
    let named = policy.split(';').any(|directive| {
        directive
            .split_ascii_whitespace()
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case("media-src"))
    });
    if named {
        return policy;
    }
    let kept = policy.trim_end();
    let separator = if kept.is_empty() || kept.ends_with(';') {
        ""
    } else {
        ";"
    };
    let space = if kept.is_empty() { "" } else { " " };
    format!("{kept}{separator}{space}media-src 'self'")
}

/// Every `qrc:` source in `policy` (not part of a longer word) as `'self'`.
fn replace_qrc(policy: &str) -> String {
    let mut out = String::with_capacity(policy.len());
    let mut rest = policy;
    while let Some(at) = rest.find("qrc:") {
        let joined = rest[..at]
            .chars()
            .next_back()
            .or_else(|| out.chars().next_back())
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-');
        out.push_str(&rest[..at]);
        out.push_str(if joined { "qrc:" } else { "'self'" });
        rest = &rest[at + 4..];
    }
    out.push_str(rest);
    out
}

/// The byte offset of `needle` (ASCII) in `haystack`, ignoring ASCII case.
fn find_ignore_case(haystack: &str, needle: &str) -> Option<usize> {
    haystack.to_ascii_lowercase().find(needle)
}

/// One answer of the scene origin.
#[derive(Debug, PartialEq, Eq)]
pub struct Response<'a> {
    pub status: u16,
    pub content_type: Option<&'static str>,
    pub body: Cow<'a, [u8]>,
}

impl Response<'_> {
    /// The answer to anything that isn't there.
    pub fn not_found() -> Self {
        Response {
            status: 404,
            content_type: None,
            body: Cow::Borrowed(&[]),
        }
    }
}

/// The scene origin's answer to `path` (without its leading `/`), reading
/// embedded files through `file`: the host stylesheet, a rewritten scene
/// page, any other servable file as it is, or a 404.
pub fn respond<'a>(path: &str, file: impl Fn(&str) -> Option<&'a [u8]>) -> Response<'a> {
    let Some(path) = resolve(path) else {
        return Response::not_found();
    };
    let content_type = content_type(path);
    if path == HOST_STYLE_PATH {
        return Response {
            status: 200,
            content_type,
            body: Cow::Borrowed(HOST_STYLE.as_bytes()),
        };
    }
    if path == HOST_SCRIPT_PATH {
        return Response {
            status: 200,
            content_type,
            body: Cow::Borrowed(HOST_SCRIPT.as_bytes()),
        };
    }
    let Some(bytes) = file(path) else {
        return Response::not_found();
    };
    let body = if is_scene_document(path) {
        Cow::Owned(rewrite_document(&String::from_utf8_lossy(bytes)).into_bytes())
    } else {
        Cow::Borrowed(bytes)
    };
    Response {
        status: 200,
        content_type,
        body,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcript::Transcript;
    use serde_json::json;

    #[test]
    fn a_pane_sounds_each_new_failure_and_each_decision_that_starts_waiting() {
        assert_eq!(alert_sounds(signals(0, false), signals(0, false)), []);
        assert_eq!(
            alert_sounds(signals(2, false), signals(3, false)),
            [Alert::Failed]
        );
        assert_eq!(
            alert_sounds(signals(3, false), signals(3, true)),
            [Alert::Warning]
        );
        assert_eq!(
            alert_sounds(signals(3, false), signals(4, true)),
            [Alert::Failed, Alert::Warning],
            "both, failed first"
        );
        assert_eq!(
            alert_sounds(signals(3, true), signals(3, true)),
            [],
            "a decision still waiting sounds once"
        );
        assert_eq!(
            alert_sounds(signals(3, true), signals(3, false)),
            [],
            "answered"
        );
        assert_eq!(
            alert_sounds(signals(5, false), signals(0, false)),
            [],
            "a new conversation starts over"
        );
    }

    #[test]
    fn a_pane_shows_its_agents_current_state() {
        assert_eq!(pane_alert(None, false), None);
        assert_eq!(pane_alert(Some(0), false), Some(Alert::Failed));
        assert_eq!(pane_alert(Some(4_999), true), Some(Alert::Failed));
        assert_eq!(
            pane_alert(Some(5_000), false),
            None,
            "a failure that played out shows nothing again"
        );
        assert_eq!(pane_alert(Some(5_000), true), Some(Alert::Warning));
        assert_eq!(pane_alert(None, true), Some(Alert::Warning));
    }

    fn start(id: &str, tool: &str, args: serde_json::Value) -> serde_json::Value {
        json!({"type": "tool_execution_start", "toolCallId": id, "toolName": tool, "args": args})
    }

    fn end(id: &str) -> serde_json::Value {
        json!({"type": "tool_execution_end", "toolCallId": id, "result": {"content": []}})
    }

    fn scene_of(transcript: &Transcript) -> Scene {
        scene_for(&AgentActivity::of(transcript))
    }

    fn signals(failures: u64, waiting: bool) -> AlertSignals {
        AlertSignals { failures, waiting }
    }

    #[test]
    fn a_new_failure_shows_the_failed_alert() {
        let before = Some(signals(2, false));
        assert_eq!(
            alert_change(before, signals(3, false), None),
            Some(AlertChange::Show(Alert::Failed))
        );
        // Over a warning too: a failure beats it.
        assert_eq!(
            alert_change(
                Some(signals(0, true)),
                signals(1, true),
                Some(Alert::Warning)
            ),
            Some(AlertChange::Show(Alert::Failed))
        );
        assert_eq!(alert_change(before, signals(2, false), None), None);
    }

    #[test]
    fn failures_an_agent_had_before_it_was_watched_show_nothing() {
        assert_eq!(alert_change(None, signals(4, false), None), None);
        // A new conversation starts counting again: no alert.
        assert_eq!(
            alert_change(Some(signals(4, false)), signals(0, false), None),
            None
        );
    }

    #[test]
    fn a_decision_shows_the_warning_while_it_waits() {
        assert_eq!(
            alert_change(Some(signals(0, false)), signals(0, true), None),
            Some(AlertChange::Show(Alert::Warning))
        );
        // Watching an agent that already waits.
        assert_eq!(
            alert_change(None, signals(0, true), None),
            Some(AlertChange::Show(Alert::Warning))
        );
        // Still waiting: shown already.
        assert_eq!(
            alert_change(
                Some(signals(0, true)),
                signals(0, true),
                Some(Alert::Warning)
            ),
            None
        );
        // Answered: it goes.
        assert_eq!(
            alert_change(
                Some(signals(0, true)),
                signals(0, false),
                Some(Alert::Warning)
            ),
            Some(AlertChange::Hide)
        );
        // A failure on screen keeps its turn.
        assert_eq!(
            alert_change(
                Some(signals(1, false)),
                signals(1, true),
                Some(Alert::Failed)
            ),
            None
        );
        assert_eq!(
            alert_change(
                Some(signals(1, true)),
                signals(1, false),
                Some(Alert::Failed)
            ),
            None
        );
    }

    #[test]
    fn watching_another_agent_drops_the_last_ones_alert() {
        assert_eq!(
            alert_change(None, signals(0, false), Some(Alert::Failed)),
            Some(AlertChange::Hide)
        );
        assert_eq!(
            alert_change(None, signals(0, false), Some(Alert::Warning)),
            Some(AlertChange::Hide)
        );
    }

    #[test]
    fn alerts_reach_the_page_as_its_commands_and_address() {
        assert_eq!(
            alert_script(AlertChange::Show(Alert::Failed)),
            r#"window.cielinuxAlertCommand&&cielinuxAlertCommand('{"type":"show","kind":"failed","duration":5000}')"#
        );
        assert_eq!(
            alert_script(AlertChange::Show(Alert::Warning)),
            r#"window.cielinuxAlertCommand&&cielinuxAlertCommand('{"type":"show","kind":"warning","duration":3600000}')"#
        );
        assert_eq!(
            alert_script(AlertChange::Hide),
            r#"window.cielinuxAlertCommand&&cielinuxAlertCommand('{"type":"hide"}')"#
        );
        assert_eq!(
            scene_path_with_alert(Scene::Idle, Some((Alert::Failed, 1200))),
            "idle/index.html?variant=mini&fps=30#kind=failed&duration=1200"
        );
        assert_eq!(
            scene_path_with_alert(Scene::Processing, None),
            scene_path(Scene::Processing)
        );
        assert_eq!(alert_ms(Alert::Failed), 5000);
        assert_eq!(alert_ms(Alert::Warning), 3_600_000);
        use crate::scenes::alert::AlertKind;
        assert_eq!(Alert::Failed.overlay_kind(), AlertKind::Failed);
        assert_eq!(Alert::Warning.overlay_kind(), AlertKind::Warning);
    }

    #[test]
    fn each_alerts_sound_has_its_settings_key() {
        assert_eq!(Alert::Failed.sound_key(), "cielFailedSound");
        assert_eq!(Alert::Warning.sound_key(), "cielWarningSound");
        assert_eq!(Alert::ALL, [Alert::Failed, Alert::Warning]);
        assert_eq!(SOUNDS_DIR, "ciel-sounds");
        assert_eq!(SOUND_EXTENSIONS, ["wav", "mp3", "ogg"]);
        assert_eq!(SOUND_MAX_BYTES, 10 * 1024 * 1024);
    }

    #[test]
    fn an_imported_sound_is_named_after_its_alert_and_kind_of_file() {
        use std::path::Path;
        assert_eq!(
            sound_file_name(Alert::Failed, Path::new("/home/me/Boom.WAV")),
            Some("failed.wav".to_string())
        );
        assert_eq!(
            sound_file_name(Alert::Warning, Path::new("C:/Sounds/ding.mp3")),
            Some("warning.mp3".to_string())
        );
        assert_eq!(
            sound_file_name(Alert::Failed, Path::new("chime.Ogg")),
            Some("failed.ogg".to_string())
        );
        for source in ["song.flac", "noext", "a.wav.txt", "/x/.wav", "clip.mp4", ""] {
            assert_eq!(
                sound_file_name(Alert::Failed, Path::new(source)),
                None,
                "{source}"
            );
        }
    }

    #[test]
    fn a_saved_sound_is_only_its_alerts_own_file() {
        assert_eq!(
            saved_sound(Alert::Failed, Some(&json!("failed.wav"))),
            Some("failed.wav".to_string())
        );
        assert_eq!(
            saved_sound(Alert::Warning, Some(&json!("warning.ogg"))),
            Some("warning.ogg".to_string())
        );
        assert_eq!(saved_sound(Alert::Failed, None), None, "absent: silent");
        for value in [
            json!(null),
            json!(""),
            json!("warning.wav"),
            json!("failed.flac"),
            json!("failed.WAV"),
            json!("../failed.wav"),
            json!("x/failed.wav"),
            json!("failed.wav "),
            json!(1),
            json!({"name": "failed.wav"}),
        ] {
            assert_eq!(saved_sound(Alert::Failed, Some(&value)), None, "{value}");
        }
    }

    #[test]
    fn sounds_are_served_by_alert_with_their_audio_type() {
        assert_eq!(sound_path(Alert::Failed), "sounds/failed");
        assert_eq!(sound_path(Alert::Warning), "sounds/warning");
        assert_eq!(sound_request("sounds/failed"), Some(Alert::Failed));
        assert_eq!(sound_request("sounds/warning"), Some(Alert::Warning));
        for path in [
            "sounds/",
            "sounds",
            "sounds/failed.wav",
            "sounds/other",
            "/sounds/failed",
            "sounds/failed/x",
            "shared/sounds/failed",
        ] {
            assert_eq!(sound_request(path), None, "{path}");
            assert_eq!(resolve(path), None, "{path}");
        }
        assert_eq!(sound_content_type("failed.wav"), Some("audio/wav"));
        assert_eq!(sound_content_type("warning.mp3"), Some("audio/mpeg"));
        assert_eq!(sound_content_type("failed.ogg"), Some("audio/ogg"));
        assert_eq!(sound_content_type("failed.flac"), None);
        assert_eq!(sound_content_type("failed"), None);
    }

    #[test]
    fn a_sound_reaches_the_page_as_a_command_or_on_its_address() {
        assert_eq!(
            sound_script(Alert::Failed),
            "window.cielSound&&cielSound('failed')"
        );
        assert_eq!(
            sound_script(Alert::Warning),
            "window.cielSound&&cielSound('warning')"
        );
        assert_eq!(
            scene_path_with_sound(
                Scene::Idle,
                Some((Alert::Failed, 5000)),
                Some(Alert::Failed)
            ),
            "idle/index.html?variant=mini&fps=30#kind=failed&duration=5000&sound=failed"
        );
        assert_eq!(
            scene_path_with_sound(Scene::Explorer, None, Some(Alert::Warning)),
            "explorer/index.html?variant=mini&fps=30#sound=warning"
        );
        assert_eq!(
            scene_path_with_sound(Scene::Processing, Some((Alert::Warning, 10)), None),
            scene_path_with_alert(Scene::Processing, Some((Alert::Warning, 10)))
        );
    }

    #[test]
    fn the_host_script_plays_the_sounds() {
        assert_eq!(resolve(HOST_SCRIPT_PATH), Some(HOST_SCRIPT_PATH));
        let script = respond(HOST_SCRIPT_PATH, files);
        assert_eq!(script.status, 200);
        assert_eq!(script.content_type, Some("text/javascript; charset=utf-8"));
        assert_eq!(script.body.as_ref(), HOST_SCRIPT.as_bytes());
        assert!(HOST_SCRIPT.contains("window.cielSound="));
        assert!(HOST_SCRIPT.contains("new Audio(\"/sounds/\""));
        assert!(HOST_SCRIPT.contains("sound=(failed|warning)"));
        assert_eq!(
            HOST_SCRIPT_TAG,
            r#"<script src="../shared/host.js"></script>"#
        );
    }

    fn clock(since_load_ms: u64, since_still_ms: Option<u64>) -> StillClock {
        StillClock {
            visible: true,
            window_active: true,
            taking: false,
            since_load_ms,
            since_still_ms,
        }
    }

    #[test]
    fn a_shown_scene_takes_its_first_still_once_it_has_drawn() {
        assert!(!still_due(clock(0, None)), "just started loading");
        assert!(!still_due(clock(STILL_SETTLE_MS - 1, None)));
        assert!(still_due(clock(STILL_SETTLE_MS, None)));
        // The first one comes even with the window in the background.
        let background = StillClock {
            window_active: false,
            ..clock(STILL_SETTLE_MS, None)
        };
        assert!(still_due(background));
    }

    #[test]
    fn the_still_is_taken_again_at_most_every_two_seconds_while_active() {
        let at = |ms| clock(60_000, Some(ms));
        assert!(!still_due(at(0)));
        assert!(!still_due(at(STILL_EVERY_MS - 1)));
        assert!(still_due(at(STILL_EVERY_MS)));
        assert!(still_due(at(STILL_EVERY_MS * 10)));
        let background = StillClock {
            window_active: false,
            ..at(STILL_EVERY_MS * 10)
        };
        assert!(!still_due(background), "no refresh in the background");
    }

    #[test]
    fn a_scene_shows_at_least_a_second_before_another_takes_its_place() {
        assert_eq!(SCENE_HOLD_MS, 1_000);
        assert_eq!(scene_switch(0, true), SceneSwitch::Wait(1_000));
        assert_eq!(scene_switch(300, true), SceneSwitch::Wait(700));
        assert_eq!(scene_switch(999, true), SceneSwitch::Wait(1));
        assert_eq!(scene_switch(1_000, true), SceneSwitch::Now);
        assert_eq!(scene_switch(60_000, true), SceneSwitch::Now);
        // The wanted scene is the shown one: nothing changes, held or not.
        assert_eq!(scene_switch(0, false), SceneSwitch::Keep);
        assert_eq!(scene_switch(5_000, false), SceneSwitch::Keep);
    }

    #[test]
    fn no_still_is_taken_while_covered_hidden_or_already_taking() {
        let hidden = StillClock {
            visible: false,
            ..clock(60_000, None)
        };
        assert!(!still_due(hidden));
        let hidden_stale = StillClock {
            visible: false,
            ..clock(60_000, Some(60_000))
        };
        assert!(!still_due(hidden_stale));
        let taking = StillClock {
            taking: true,
            ..clock(60_000, None)
        };
        assert!(!still_due(taking));
    }

    #[test]
    fn exploring_tools_are_the_read_only_ones_and_explore_helpers() {
        for name in [
            "read",
            "grep",
            "find",
            "ls",
            "server__read",
            "mcp__fs__grep",
        ] {
            assert!(is_exploring_tool(name, &json!({})), "{name}");
        }
        for agent in ["explore", "gentle-ai-explore", "Explorer"] {
            assert!(
                is_exploring_tool("subagent_run", &json!({"agent": agent})),
                "{agent}"
            );
        }
        for (name, args) in [
            ("bash", json!({"command": "ls"})),
            ("edit", json!({})),
            ("write", json!({})),
            ("codegraph", json!({})),
            ("todo", json!({})),
            ("reader", json!({})),
            ("subagent_run", json!({"agent": "gentle-ai-worker"})),
            ("subagent_run", json!({})),
            ("subagent_status", json!({"agent": "explore"})),
            ("", json!({})),
        ] {
            assert!(!is_exploring_tool(name, &args), "{name} {args}");
        }
    }

    #[test]
    fn scene_follows_the_turn_and_its_running_tools() {
        let idle = AgentActivity::default();
        assert_eq!(scene_for(&idle), Scene::Idle);
        let writing = AgentActivity {
            turn_running: true,
            ..idle
        };
        assert_eq!(scene_for(&writing), Scene::Processing);
        let exploring = AgentActivity {
            turn_running: true,
            running_tools: 2,
            exploring_tools: 2,
            ..idle
        };
        assert_eq!(scene_for(&exploring), Scene::Explorer);
        let mixed = AgentActivity {
            exploring_tools: 1,
            ..exploring
        };
        assert_eq!(scene_for(&mixed), Scene::Processing);
        // Tools reported without a turn (a stale count) never animate.
        let stale = AgentActivity {
            turn_running: false,
            ..exploring
        };
        assert_eq!(scene_for(&stale), Scene::Idle);
    }

    #[test]
    fn subagents_that_outlive_the_turn_keep_the_scene_working() {
        let waiting = AgentActivity::default();
        let scene = |agents: &[&str]| scene_for(&waiting.with_subagents(agents.iter().copied()));
        assert_eq!(scene(&[]), Scene::Idle);
        assert_eq!(scene(&["gentle-ai-worker"]), Scene::Processing);
        assert_eq!(scene(&["gentle-ai-explore", "Explore"]), Scene::Explorer);
        assert_eq!(scene(&["explore", "worker"]), Scene::Processing);
        // The agent's own turn decides while it runs.
        let reasoning = AgentActivity {
            turn_running: true,
            reasoning: true,
            ..waiting
        };
        assert_eq!(
            scene_for(&reasoning.with_subagents(["worker"])),
            Scene::Raphael
        );
    }

    #[test]
    fn reasoning_shows_raphael_until_a_tool_runs() {
        let reasoning = AgentActivity {
            turn_running: true,
            reasoning: true,
            ..AgentActivity::default()
        };
        assert_eq!(scene_for(&reasoning), Scene::Raphael);
        // A tool that runs while a block is open wins.
        let reading = AgentActivity {
            running_tools: 1,
            exploring_tools: 1,
            ..reasoning
        };
        assert_eq!(scene_for(&reading), Scene::Explorer);
        let running = AgentActivity {
            running_tools: 1,
            ..reasoning
        };
        assert_eq!(scene_for(&running), Scene::Processing);
        // No turn, no scene but Idle.
        let stale = AgentActivity {
            turn_running: false,
            ..reasoning
        };
        assert_eq!(scene_for(&stale), Scene::Idle);
    }

    fn update(event: serde_json::Value) -> serde_json::Value {
        json!({"type": "message_update", "assistantMessageEvent": event})
    }

    fn assistant_start() -> serde_json::Value {
        json!({"type": "message_start", "message": {"role": "assistant", "content": []}})
    }

    #[test]
    fn reasoning_then_a_tool_then_reasoning_then_the_reply() {
        let mut t = Transcript::default();
        t.apply(&json!({"type": "agent_start"}));
        t.apply(&assistant_start());
        assert_eq!(scene_of(&t), Scene::Processing, "nothing streamed yet");

        // Reasoning, then a tool call: Raphael until the call starts.
        t.apply(&update(
            json!({"type": "thinking_start", "contentIndex": 0}),
        ));
        assert_eq!(scene_of(&t), Scene::Raphael);
        t.apply(&update(
            json!({"type": "thinking_delta", "contentIndex": 0, "delta": "Let me look."}),
        ));
        assert_eq!(scene_of(&t), Scene::Raphael);
        t.apply(&update(
            json!({"type": "thinking_end", "contentIndex": 0, "content": "Let me look."}),
        ));
        assert_eq!(scene_of(&t), Scene::Raphael, "until the next block");
        t.apply(&update(
            json!({"type": "toolcall_start", "contentIndex": 1}),
        ));
        assert_eq!(scene_of(&t), Scene::Processing, "it writes the call");
        t.apply(&json!({"type": "message_end", "message": {"role": "assistant", "stopReason": "toolUse", "content": [{"type": "thinking", "thinking": "Let me look."}, {"type": "toolCall"}]}}));
        assert_eq!(scene_of(&t), Scene::Processing);
        t.apply(&start("r1", "read", json!({"path": "a.rs"})));
        assert_eq!(scene_of(&t), Scene::Explorer);
        t.apply(&end("r1"));
        assert_eq!(scene_of(&t), Scene::Processing);

        // Reasoning again, then the reply.
        t.apply(&assistant_start());
        t.apply(&update(
            json!({"type": "thinking_start", "contentIndex": 0}),
        ));
        assert_eq!(scene_of(&t), Scene::Raphael);
        t.apply(&update(json!({"type": "text_start", "contentIndex": 1})));
        assert_eq!(scene_of(&t), Scene::Processing, "it writes the reply");
        t.apply(&update(
            json!({"type": "text_delta", "contentIndex": 1, "delta": "Done."}),
        ));
        assert_eq!(scene_of(&t), Scene::Processing);
        t.apply(&json!({"type": "message_end", "message": {"role": "assistant", "stopReason": "stop", "content": [{"type": "thinking", "thinking": "ok"}, {"type": "text", "text": "Done."}]}}));
        assert_eq!(scene_of(&t), Scene::Processing);
        t.apply(&json!({"type": "agent_end"}));
        t.apply(&json!({"type": "agent_settled", "aborted": false}));
        assert_eq!(scene_of(&t), Scene::Idle);
    }

    #[test]
    fn a_tool_that_runs_while_the_model_reasons_wins() {
        let mut t = Transcript::default();
        t.apply(&json!({"type": "agent_start"}));
        t.apply(&assistant_start());
        t.apply(&update(
            json!({"type": "thinking_start", "contentIndex": 0}),
        ));
        assert_eq!(scene_of(&t), Scene::Raphael);
        t.apply(&start("r1", "grep", json!({})));
        assert_eq!(scene_of(&t), Scene::Explorer);
        t.apply(&start("b1", "bash", json!({"command": "cargo test"})));
        assert_eq!(scene_of(&t), Scene::Processing);
        t.apply(&end("b1"));
        t.apply(&end("r1"));
        assert_eq!(scene_of(&t), Scene::Raphael, "the block is still open");
    }

    #[test]
    fn without_thinking_events_the_model_never_reasons() {
        // A provider that sends only text: Processing all along.
        let mut t = Transcript::default();
        t.apply(&json!({"type": "agent_start"}));
        t.apply(&assistant_start());
        t.apply(&update(
            json!({"type": "text_delta", "contentIndex": 0, "delta": "Hi"}),
        ));
        assert_eq!(scene_of(&t), Scene::Processing);
        // A message that only thought, once it ended, no longer reasons.
        t.apply(&assistant_start());
        t.apply(&update(
            json!({"type": "thinking_start", "contentIndex": 0}),
        ));
        assert_eq!(scene_of(&t), Scene::Raphael);
        t.apply(&json!({"type": "message_end", "message": {"role": "assistant", "stopReason": "stop", "content": [{"type": "thinking", "thinking": "x"}]}}));
        assert_eq!(scene_of(&t), Scene::Processing);
    }

    #[test]
    fn raphael_has_no_page_and_loads_processings() {
        assert_eq!(Scene::Raphael.page(), Scene::Processing);
        for scene in Scene::ALL {
            assert_eq!(scene.page(), scene);
        }
        assert!(!Scene::ALL.contains(&Scene::Raphael));
        assert_eq!(Scene::from_name("raphael"), None);
        assert_eq!(scene_path(Scene::Raphael), scene_path(Scene::Processing));
    }

    #[test]
    fn a_turn_moves_through_the_scenes() {
        let mut t = Transcript::default();
        assert_eq!(scene_of(&t), Scene::Idle);
        t.apply(&json!({"type": "agent_start"}));
        assert_eq!(scene_of(&t), Scene::Processing);
        t.apply(&start("r1", "read", json!({"path": "a.rs"})));
        assert_eq!(scene_of(&t), Scene::Explorer);
        t.apply(&start("g1", "grep", json!({"pattern": "x"})));
        assert_eq!(scene_of(&t), Scene::Explorer);
        // A read and a shell at once: the agent is at work, not exploring.
        t.apply(&start("b1", "bash", json!({"command": "cargo test"})));
        assert_eq!(scene_of(&t), Scene::Processing);
        t.apply(&end("b1"));
        assert_eq!(scene_of(&t), Scene::Explorer);
        t.apply(&end("r1"));
        t.apply(&end("g1"));
        // Back to the model, no thinking block streaming.
        assert_eq!(scene_of(&t), Scene::Processing);
        t.apply(&start("s1", "subagent_run", json!({"agent": "explore"})));
        assert_eq!(scene_of(&t), Scene::Explorer);
        t.apply(&end("s1"));
        t.apply(&start("u1", "some_unknown_tool", json!({})));
        assert_eq!(scene_of(&t), Scene::Processing);
        t.apply(&json!({"type": "agent_end"}));
        t.apply(&json!({"type": "agent_settled", "aborted": false}));
        assert_eq!(scene_of(&t), Scene::Idle);
    }

    #[test]
    fn a_backend_gone_mid_exploration_is_idle() {
        let mut t = Transcript::default();
        t.apply(&json!({"type": "agent_start"}));
        t.apply(&start("r1", "read", json!({})));
        assert_eq!(scene_of(&t), Scene::Explorer);
        t.interrupt();
        assert_eq!(scene_of(&t), Scene::Idle);
    }

    const PAGE: &str = "<!DOCTYPE html>\r\n<html lang=\"en\">\r\n<head>\r\n<meta charset=\"utf-8\" />\r\n<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src qrc:; style-src qrc:; font-src qrc:; connect-src 'none'; base-uri 'none'; form-action 'none'; frame-src 'none'\" />\r\n<title>CieLinux processing scene</title>\r\n<link rel=\"stylesheet\" href=\"styles.css\" />\r\n</head>\r\n<body>\r\n<script src=\"js/main.js\"></script>\r\n</body>\r\n</html>\r\n";

    #[test]
    fn rewrite_maps_every_qrc_source_to_self_and_keeps_the_rest() {
        let out = rewrite_document(PAGE);
        assert!(!out.contains("qrc:"));
        assert!(out.contains(
            "content=\"default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; connect-src 'none'; base-uri 'none'; form-action 'none'; frame-src 'none'; media-src 'self'\""
        ));
    }

    #[test]
    fn rewrite_lets_the_page_play_its_own_sounds_once() {
        let out = rewrite_document(PAGE);
        assert_eq!(out.matches("media-src").count(), 1);
        assert_eq!(rewrite_document(&out).matches("media-src").count(), 1);
        // A policy that names its media sources keeps them.
        let page = "<head><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; media-src 'none';\"></head>";
        assert!(
            rewrite_document(page).contains("content=\"default-src 'none'; media-src 'none';\"")
        );
        // A trailing separator isn't doubled.
        let page = "<head><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none';\"></head>";
        assert!(
            rewrite_document(page).contains("content=\"default-src 'none'; media-src 'self'\"")
        );
    }

    #[test]
    fn rewrite_links_the_host_stylesheet_once_in_the_head() {
        let out = rewrite_document(PAGE);
        assert_eq!(out.matches(HOST_STYLE_LINK).count(), 1);
        assert_eq!(out.matches(HOST_SCRIPT_TAG).count(), 1);
        assert!(out.contains(&format!("{HOST_STYLE_LINK}{HOST_SCRIPT_TAG}</head>")));
        let again = rewrite_document(&out);
        assert_eq!(again, out);
    }

    #[test]
    fn rewrite_keeps_every_other_byte() {
        let out = rewrite_document(PAGE);
        let expected = PAGE
            .replace("qrc:", "'self'")
            .replace("frame-src 'none'", "frame-src 'none'; media-src 'self'")
            .replace(
                "</head>",
                &format!("{HOST_STYLE_LINK}{HOST_SCRIPT_TAG}</head>"),
            );
        assert_eq!(out, expected);
    }

    #[test]
    fn rewrite_leaves_qrc_outside_the_policy_and_inside_words() {
        let page = "<head><meta http-equiv=\"content-security-policy\" content=\"script-src qrc: xqrc:\"><script>var a='qrc:';</script></head>";
        let out = rewrite_document(page);
        assert!(out.contains("content=\"script-src 'self' xqrc:; media-src 'self'\""));
        assert!(out.contains("var a='qrc:';"));
    }

    #[test]
    fn scene_paths_are_the_mini_variant_at_30_fps() {
        assert_eq!(
            scene_path(Scene::Processing),
            "processing/index.html?variant=mini&fps=30"
        );
        assert_eq!(
            scene_path(Scene::Explorer),
            "explorer/index.html?variant=mini&fps=30"
        );
        assert_eq!(
            scene_path(Scene::Idle),
            "idle/index.html?variant=mini&fps=30"
        );
        for scene in Scene::ALL {
            assert_eq!(Scene::from_name(scene.name()), Some(scene));
        }
        assert_eq!(Scene::from_name("raphael"), None);
    }

    #[test]
    fn resolve_accepts_scene_and_shared_files() {
        for path in [
            "processing/index.html",
            "explorer/js/main.js",
            "idle/styles.css",
            "shared/js/alert-overlay.js",
            "shared/fonts/ArchivoBlack-Regular.ttf",
            "shared/host.css",
        ] {
            assert_eq!(resolve(path), Some(path), "{path}");
        }
    }

    #[test]
    fn resolve_rejects_traversal_unknown_scenes_and_absolute_paths() {
        for path in [
            "",
            "/processing/index.html",
            "processing/../shared/js/alert-overlay.js",
            "../processing/index.html",
            "processing/./index.html",
            "processing//index.html",
            "processing/.git",
            "processing\\index.html",
            "processing/%2e%2e/x.js",
            "C:/processing/index.html",
            "processing/c:x.js",
            "raphael/index.html",
            "README.md",
            "processing",
            "processing/",
            "shared/fonts/OFL.txt",
            "processing/index.htm",
        ] {
            assert_eq!(resolve(path), None, "{path}");
        }
    }

    #[test]
    fn content_types_by_extension() {
        assert_eq!(
            content_type("a/index.html"),
            Some("text/html; charset=utf-8")
        );
        assert_eq!(
            content_type("a/b.js"),
            Some("text/javascript; charset=utf-8")
        );
        assert_eq!(content_type("a/b.css"), Some("text/css; charset=utf-8"));
        assert_eq!(content_type("a/b.ttf"), Some("font/ttf"));
        assert_eq!(content_type("a/b.txt"), None);
        assert_eq!(content_type("noext"), None);
    }

    fn files(path: &str) -> Option<&'static [u8]> {
        match path {
            "processing/index.html" => Some(PAGE.as_bytes()),
            "processing/js/main.js" => Some(b"main();"),
            "explorer/index.htmlx" => Some(b"x"),
            _ => None,
        }
    }

    #[test]
    fn respond_rewrites_only_scene_documents() {
        let page = respond("processing/index.html", files);
        assert_eq!(page.status, 200);
        assert_eq!(page.content_type, Some("text/html; charset=utf-8"));
        assert_eq!(page.body.as_ref(), rewrite_document(PAGE).as_bytes());

        let script = respond("processing/js/main.js", files);
        assert_eq!(script.status, 200);
        assert_eq!(script.content_type, Some("text/javascript; charset=utf-8"));
        assert_eq!(script.body.as_ref(), b"main();");
        assert!(!is_scene_document("processing/js/index.html"));
        assert!(!is_scene_document("shared/index.html"));
    }

    #[test]
    fn respond_serves_the_host_stylesheet() {
        let style = respond(HOST_STYLE_PATH, files);
        assert_eq!(style.status, 200);
        assert_eq!(style.content_type, Some("text/css; charset=utf-8"));
        assert_eq!(
            style.body.as_ref(),
            b"html.scene-mini{background:transparent!important}\n"
        );
    }

    #[test]
    fn respond_is_404_for_anything_else() {
        for path in [
            "processing/missing.js",
            "../processing/index.html",
            "raphael/index.html",
            "explorer/index.htmlx",
            "",
        ] {
            let response = respond(path, files);
            assert_eq!(response.status, 404, "{path}");
            assert!(response.body.is_empty());
            assert_eq!(response.content_type, None);
        }
    }

    #[test]
    fn the_placement_is_saved_by_name_and_read_back() {
        for placement in Placement::ALL {
            assert_eq!(Placement::from_json(Some(&placement.to_json())), placement);
        }
        assert_eq!(Placement::Off.to_json(), json!("off"));
        assert_eq!(Placement::Left.to_json(), json!("left"));
        assert_eq!(Placement::Right.to_json(), json!("right"));
        assert_eq!(Placement::Panel.to_json(), json!("panel"));
        assert_eq!(
            Placement::from_json(Some(&json!("right"))),
            Placement::Right
        );
        assert_eq!(
            Placement::from_json(Some(&json!("panel"))),
            Placement::Panel
        );
        assert_eq!(Placement::ALL.len(), 4);
        assert_eq!(SETTINGS_KEY, "cielScene");
    }

    /// The switch this choice replaced saved `true` for the workspaces
    /// sidebar and `false` for off.
    #[test]
    fn the_old_switch_reads_as_the_workspaces_sidebar_or_off() {
        assert_eq!(Placement::from_json(Some(&json!(true))), Placement::Left);
        assert_eq!(Placement::from_json(Some(&json!(false))), Placement::Off);
    }

    #[test]
    fn the_placement_is_off_when_missing_or_unknown() {
        assert_eq!(Placement::default(), Placement::Off);
        assert_eq!(Placement::from_json(None), Placement::Off);
        for value in [
            json!("yes"),
            json!("Left"),
            json!("Panel"),
            json!("task-panel"),
            json!(""),
            json!(1),
            json!(null),
            json!({"placement": "left"}),
        ] {
            assert_eq!(
                Placement::from_json(Some(&value)),
                Placement::Off,
                "{value}"
            );
        }
    }

    #[test]
    fn the_block_is_as_wide_as_the_sidebar_up_to_its_largest() {
        let room = 1000.;
        assert_eq!(block_side(150., room), Some(150.));
        assert_eq!(block_side(BLOCK_MAX, room), Some(BLOCK_MAX));
        assert_eq!(block_side(420., room), Some(BLOCK_MAX));
    }

    #[test]
    fn a_sidebar_too_narrow_shows_no_block() {
        assert_eq!(block_side(BLOCK_MIN, 1000.), Some(BLOCK_MIN));
        assert_eq!(block_side(BLOCK_MIN - 1., 1000.), None);
    }

    /// The workspace list keeps at least [`LIST_MIN`] under the block, its
    /// companion's name caption counted; the block yields first.
    #[test]
    fn the_list_keeps_its_room_before_the_block_shows() {
        let side = 180.;
        let exact = LIST_MIN + side + BLOCK_CAPTION + BLOCK_PAD;
        assert_eq!(block_side(side, exact), Some(side));
        assert_eq!(block_side(side, exact - 1.), None);
        assert_eq!(block_side(side, 0.), None);
    }

    /// The block's room: the scene's square, the name caption under it and
    /// the bottom padding.
    #[test]
    fn the_blocks_room_counts_the_name_caption() {
        const { assert!(BLOCK_CAPTION > 0.) };
        assert_eq!(block_room(120.), 120. + BLOCK_CAPTION + BLOCK_PAD);
        let side = 150.;
        assert_eq!(block_side(side, LIST_MIN + block_room(side)), Some(side));
        assert_eq!(
            block_side(side, LIST_MIN + side + BLOCK_PAD),
            None,
            "without room for the caption, no block"
        );
    }

    #[test]
    fn the_companion_name_is_trimmed_and_kept_to_32_characters() {
        assert_eq!(COMPANION_NAME_KEY, "companionName");
        assert_eq!(COMPANION_NAME_MAX, 32);
        assert_eq!(companion_name("  Ciel  "), Some("Ciel".to_string()));
        assert_eq!(companion_name(""), None);
        assert_eq!(companion_name("   \t "), None, "only spaces is empty");
        let exact = "a".repeat(32);
        assert_eq!(companion_name(&exact), Some(exact.clone()));
        assert_eq!(companion_name(&"b".repeat(40)), Some("b".repeat(32)));
        // Characters, not bytes: a name in any script keeps 32 of them.
        let wide = "ñ".repeat(33);
        assert_eq!(companion_name(&wide), Some("ñ".repeat(32)));
        // Cut at 32, then trimmed again: no trailing space.
        let spaced = format!("{} x", "c".repeat(31));
        assert_eq!(companion_name(&spaced), Some("c".repeat(31)));
    }

    #[test]
    fn a_saved_companion_name_is_a_non_empty_string() {
        assert_eq!(saved_companion_name(None), None);
        assert_eq!(saved_companion_name(Some(&json!(null))), None);
        assert_eq!(saved_companion_name(Some(&json!(7))), None);
        assert_eq!(saved_companion_name(Some(&json!("  "))), None);
        assert_eq!(
            saved_companion_name(Some(&json!(" Aria "))),
            Some("Aria".to_string())
        );
        assert_eq!(
            saved_companion_name(Some(&json!("d".repeat(50)))),
            Some("d".repeat(32)),
            "a hand-edited long name is cut"
        );
        assert_eq!(companion_name_json(Some("Aria")), json!("Aria"));
        assert_eq!(companion_name_json(None), json!(null));
    }

    #[test]
    fn the_caption_shows_the_saved_name_or_the_default() {
        assert_eq!(companion_caption(Some("Aria"), "Companion"), "Aria");
        assert_eq!(companion_caption(None, "Companion"), "Companion");
        assert_eq!(companion_caption(None, "Compañero"), "Compañero");
    }

    #[test]
    fn the_companion_ships_with_the_native_scenes() {
        const { assert!(NATIVE_SCENES) };
    }

    #[test]
    fn the_native_scene_follows_what_the_agent_does() {
        assert_eq!(native_scene(Scene::Idle), NativeScene::Idle);
        assert_eq!(native_scene(Scene::Processing), NativeScene::Processing);
        assert_eq!(native_scene(Scene::Explorer), NativeScene::Explorer);
        assert_eq!(native_scene(Scene::Raphael), NativeScene::Raphael);
        let waiting = AgentActivity::default();
        assert_eq!(native_scene(scene_for(&waiting)), NativeScene::Idle);
        let working = AgentActivity {
            turn_running: true,
            running_tools: 1,
            exploring_tools: 0,
            ..waiting
        };
        assert_eq!(native_scene(scene_for(&working)), NativeScene::Processing);
        let reasoning = AgentActivity {
            turn_running: true,
            reasoning: true,
            ..AgentActivity::default()
        };
        assert_eq!(native_scene(scene_for(&reasoning)), NativeScene::Raphael);
        let exploring = AgentActivity {
            turn_running: true,
            running_tools: 1,
            exploring_tools: 1,
            ..reasoning
        };
        assert_eq!(native_scene(scene_for(&exploring)), NativeScene::Explorer);
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    /// Frames `pacer` paints over `seconds` of a display refreshing at
    /// `hz`, each refresh `jitter(i)` milliseconds off its slot.
    fn paints(hz: f64, seconds: f64, jitter: impl Fn(usize) -> f64) -> Vec<f64> {
        paints_at(RAPHAEL_FPS, hz, seconds, jitter)
    }

    /// [`paints`] at `fps` frames a second at most.
    fn paints_at(fps: f64, hz: f64, seconds: f64, jitter: impl Fn(usize) -> f64) -> Vec<f64> {
        let mut pacer = RaphaelPacer::default();
        let refreshes = (hz * seconds) as usize;
        (0..refreshes)
            .map(|i| i as f64 * 1000. / hz + jitter(i))
            .filter(|&now| pacer.paint_at(now, fps))
            .collect()
    }

    #[test]
    fn a_held_scene_clock_stands_still_and_resumes_from_the_same_frame() {
        let mut clock = MotionClock::default();
        assert!(clock.running());
        assert_eq!(clock.ms(1000.), 1000., "running: the time given");
        // Held at the last frame drawn (1000): any later redraw shows it.
        clock.hold(1000.);
        assert!(!clock.running());
        assert_eq!(clock.ms(1500.), 1000.);
        assert_eq!(clock.ms(4000.), 1000.);
        // Held again: it keeps the frame it holds.
        clock.hold(3000.);
        assert_eq!(clock.ms(5000.), 1000.);
        // Running again at 5000: on from 1000, no jump.
        clock.run(5000.);
        assert!(clock.running());
        assert_eq!(clock.ms(5000.), 1000.);
        assert_eq!(clock.ms(5016.), 1016.);
        // Running already: nothing changes.
        clock.run(6000.);
        assert_eq!(clock.ms(6000.), 2000.);
        // A second stretch adds to the first.
        clock.hold(6000.);
        assert_eq!(clock.ms(9000.), 2000.);
        clock.run(9000.);
        assert_eq!(clock.ms(9100.), 2100.);
    }

    #[test]
    fn the_companion_frame_rate_is_30_or_60_and_60_by_default() {
        assert_eq!(COMPANION_FPS_KEY, "companionFps");
        assert_eq!(CompanionFps::default(), CompanionFps::Sixty);
        assert_eq!(CompanionFps::Sixty.fps(), RAPHAEL_FPS);
        assert_eq!(CompanionFps::Sixty.fps(), 60.);
        assert_eq!(CompanionFps::Thirty.fps(), 30.);
        assert_eq!(
            CompanionFps::ALL,
            [CompanionFps::Thirty, CompanionFps::Sixty]
        );
        assert_eq!(
            CompanionFps::from_json(Some(&json!(30))),
            CompanionFps::Thirty
        );
        assert_eq!(
            CompanionFps::from_json(Some(&json!(60))),
            CompanionFps::Sixty
        );
        for other in [
            json!(null),
            json!(0),
            json!(45),
            json!(120),
            json!(30.5),
            json!("30"),
            json!(true),
        ] {
            assert_eq!(
                CompanionFps::from_json(Some(&other)),
                CompanionFps::Sixty,
                "{other}"
            );
        }
        assert_eq!(CompanionFps::from_json(None), CompanionFps::Sixty);
        assert_eq!(CompanionFps::Thirty.to_json(), json!(30));
        assert_eq!(CompanionFps::Sixty.to_json(), json!(60));
        for choice in CompanionFps::ALL {
            assert_eq!(CompanionFps::from_json(Some(&choice.to_json())), choice);
        }
    }

    #[test]
    fn at_30_fps_any_display_paints_at_most_thirty_frames_a_second() {
        for hz in [60., 120., 144., 165., 240.] {
            let painted = paints_at(30., hz, 10., |_| 0.);
            assert!(
                (290..=301).contains(&painted.len()),
                "{hz} Hz: {} frames",
                painted.len()
            );
            let shortest = painted
                .windows(2)
                .map(|pair| pair[1] - pair[0])
                .fold(f64::INFINITY, f64::min);
            assert!(shortest >= 0.75 * 1000. / 30., "{hz} Hz: {shortest} ms");
        }
        // A 60 Hz display's jitter skips none of its every other refresh.
        let jitter = |i: usize| [0., 3., -3., 1.5, -2., 2.5][i % 6];
        assert_eq!(paints_at(30., 60., 10., jitter).len(), 300);
        // A slower display still paints every refresh.
        assert_eq!(paints_at(30., 24., 10., |_| 0.).len(), 240);
    }

    #[test]
    fn a_new_frame_rate_applies_from_the_next_frame() {
        let mut pacer = RaphaelPacer::default();
        assert!(pacer.paint_at(0., 60.));
        assert!(pacer.paint_at(1000. / 60., 30.));
        // Now 30: the frame after is due a 30th of a second later.
        assert!(!pacer.paint_at(2000. / 60., 30.));
        assert!(pacer.paint_at(1000. / 60. + 1000. / 30., 30.));
    }

    #[test]
    fn a_fast_display_paints_about_sixty_frames_a_second() {
        for hz in [120., 144., 165., 240., 360.] {
            let painted = paints(hz, 10., |_| 0.).len();
            assert!((590..=601).contains(&painted), "{hz} Hz: {painted} frames");
        }
    }

    #[test]
    fn frames_on_a_fast_display_are_never_closer_than_three_quarters_of_a_tick() {
        let painted = paints(144., 10., |_| 0.);
        let shortest = painted
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .fold(f64::INFINITY, f64::min);
        assert!(shortest >= 0.75 * 1000. / RAPHAEL_FPS, "{shortest} ms");
    }

    #[test]
    fn a_sixty_hz_display_paints_every_refresh_despite_jitter() {
        // Up to 3 ms early or late, in a fixed pattern.
        let jitter = |i: usize| [0., 3., -3., 1.5, -2., 2.5][i % 6];
        assert_eq!(paints(60., 10., jitter).len(), 600);
        assert_eq!(paints(59.94, 10., |_| 0.).len(), 599);
    }

    #[test]
    fn a_slow_display_paints_every_refresh() {
        assert_eq!(paints(50., 10., |_| 0.).len(), 500);
        assert_eq!(paints(30., 10., |_| 0.).len(), 300);
        // 75 Hz: some refreshes are skipped, never more than 60 a second.
        let painted = paints(75., 10., |_| 0.).len();
        assert!((450..=600).contains(&painted), "{painted}");
    }

    #[test]
    fn a_late_refresh_restarts_the_cadence_without_catching_up() {
        let mut pacer = RaphaelPacer::default();
        assert!(pacer.paint_at(0., RAPHAEL_FPS));
        // The UI thread stalls for 200 ms: one frame, then the cadence
        // starts over from it instead of painting the missed ones.
        assert!(pacer.paint_at(200., RAPHAEL_FPS));
        assert!(!pacer.paint_at(205., RAPHAEL_FPS));
        assert!(!pacer.paint_at(210., RAPHAEL_FPS));
        assert!(pacer.paint_at(200. + 1000. / RAPHAEL_FPS, RAPHAEL_FPS));
    }

    #[test]
    fn a_frame_origin_snaps_to_whole_device_pixels_and_quarters() {
        assert_eq!(device_snap(10.3, 1.), (10., 0.25));
        assert_eq!(device_snap(10.9, 1.), (11., 0.));
        assert_eq!(device_snap(7., 1.5), (10., 0.5));
        assert_eq!(device_snap(4., 1.25), (5., 0.));
    }

    #[test]
    fn a_turning_mask_covers_the_shape_at_any_turn_on_whole_device_pixels() {
        let centre = p(50., 50.);
        let triangle = vec![p(60., 50.), p(50., 70.), p(40., 50.)];
        let mask =
            turning_mask(&[triangle], MaskInk::Fill, centre, (0.25, 0.5), 1.5).expect("a mask");
        // The centre lies at (75.25, 75.5) device pixels and the shape
        // reaches 20 px (30 device pixels) from it, plus one for the edges.
        assert_eq!((mask.left, mask.top, mask.side), (44., 44., 63.));
        assert!(
            mask.svg.starts_with(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="42" height="42" viewBox="0 0 42 42">"#
            ),
            "{}",
            mask.svg
        );
        // Each vertex in the square's logical pixels: (0.25 + 60 * 1.5 -
        // 44) / 1.5 across, (0.5 + 50 * 1.5 - 44) / 1.5 down.
        assert!(
            mask.svg.contains(
                r#"<path fill-rule="nonzero" d="M30.833 21.000L20.833 41.000L10.833 21.000Z"/>"#
            ),
            "{}",
            mask.svg
        );
    }

    #[test]
    fn no_polygon_makes_no_turning_mask() {
        let centre = p(50., 50.);
        assert_eq!(turning_mask(&[], MaskInk::Fill, centre, (0., 0.), 1.), None);
        let line = vec![p(60., 50.), p(70., 50.)];
        assert_eq!(
            turning_mask(&[line], MaskInk::Fill, centre, (0., 0.), 1.),
            None
        );
        let dot = vec![p(60., 50.)];
        let open = MaskInk::Stroke {
            width: 2.,
            closed: false,
        };
        assert_eq!(turning_mask(&[dot], open, centre, (0., 0.), 1.), None);
    }

    #[test]
    fn a_stroked_turning_mask_holds_the_line_and_its_miters() {
        let centre = p(50., 50.);
        let diamond = vec![p(60., 50.), p(50., 60.), p(40., 50.), p(50., 40.)];
        let closed = MaskInk::Stroke {
            width: 2.,
            closed: true,
        };
        let mask = turning_mask(std::slice::from_ref(&diamond), closed, centre, (0., 0.), 1.)
            .expect("a mask");
        // 10 px out, plus a miter's reach (twice the width), plus one.
        assert_eq!((mask.left, mask.top, mask.side), (35., 35., 30.));
        assert!(
            mask.svg.contains(
                r##"<path fill="none" stroke="#000" stroke-width="2" stroke-linejoin="miter" stroke-miterlimit="4" stroke-linecap="butt" d="M25.000 15.000L15.000 25.000L5.000 15.000L15.000 5.000Z"/>"##
            ),
            "{}",
            mask.svg
        );
        let open = MaskInk::Stroke {
            width: 2.,
            closed: false,
        };
        let mask = turning_mask(&[diamond], open, centre, (0., 0.), 1.).expect("a mask");
        assert!(
            mask.svg.contains(
                r#"stroke-linecap="round" d="M25.000 15.000L15.000 25.000L5.000 15.000L15.000 5.000"/>"#
            ),
            "{}",
            mask.svg
        );
    }

    #[test]
    fn a_segment_is_the_two_triangles_of_its_band() {
        let [first, second] = segment_quad(p(0., 0.), p(10., 0.), 2.).expect("a band");
        assert_eq!(first, [p(0., 1.), p(10., 1.), p(10., -1.)]);
        assert_eq!(second, [p(0., 1.), p(10., -1.), p(0., -1.)]);
        assert_eq!(segment_quad(p(3., 4.), p(3., 4.), 2.), None, "no length");
        assert_eq!(segment_quad(p(0., 0.), p(10., 0.), 0.), None, "no width");
    }

    use crate::scenes::raphael::frame::{Circle, ImageId, Op, Point, Rgb};

    fn p(x: f32, y: f32) -> Point {
        Point { x, y }
    }

    #[test]
    fn stamps_paint_on_their_own_between_runs_of_shapes() {
        let shapes = |n| Op::Circles {
            color: Rgb::new(n, n, n),
            circles: vec![Circle {
                centre: p(1., 1.),
                radius: 1.,
                alpha: 1.,
            }],
        };
        let stamp = Op::Stamp {
            image: ImageId::MiniSceneBase,
            centre: p(0., 0.),
            half_size: 1.,
            alpha: 0.5,
        };
        let ops = [
            stamp.clone(),
            stamp.clone(),
            shapes(1),
            shapes(2),
            stamp.clone(),
            shapes(3),
        ];
        assert_eq!(
            paint_runs(&ops),
            [
                PaintRun::Stamp(0),
                PaintRun::Stamp(1),
                PaintRun::Shapes(2..4),
                PaintRun::Stamp(4),
                PaintRun::Shapes(5..6),
            ]
        );
        assert!(paint_runs::<ImageId>(&[]).is_empty());
    }

    #[test]
    fn a_turned_ring_is_recognised_and_anything_else_is_not() {
        let centre = p(100., 100.);
        let reference = vec![
            vec![p(100., 100.), p(150., 100.), p(150., 120.)],
            vec![p(60., 100.), p(70., 90.), p(80., 100.)],
        ];
        let turn = |points: &[Vec<Point>], angle: f32| -> Vec<Vec<Point>> {
            let (s, c) = angle.sin_cos();
            points
                .iter()
                .map(|polygon| {
                    polygon
                        .iter()
                        .map(|q| {
                            let (dx, dy) = (q.x - centre.x, q.y - centre.y);
                            p(centre.x + dx * c - dy * s, centre.y + dx * s + dy * c)
                        })
                        .collect()
                })
                .collect()
        };
        let (s, c) = rigid_turn(&reference, &turn(&reference, 0.3), centre, 0.01).unwrap();
        assert!((s - 0.3f32.sin()).abs() < 1e-5 && (c - 0.3f32.cos()).abs() < 1e-5);
        assert_eq!(
            rigid_turn(&reference, &reference, centre, 0.01),
            Some((0., 1.))
        );
        // Moved, reshaped, or other polygons: no turn.
        let mut nudged = turn(&reference, 0.3);
        nudged[1][2].x += 0.5;
        assert_eq!(rigid_turn(&reference, &nudged, centre, 0.01), None);
        assert_eq!(rigid_turn(&reference, &reference[..1], centre, 0.01), None);
        let mut fewer = reference.clone();
        fewer[1].pop();
        assert_eq!(rigid_turn(&reference, &fewer, centre, 0.01), None);
        // Turned about another centre.
        let turned = turn(&reference, 0.3);
        assert_eq!(rigid_turn(&reference, &turned, p(90., 100.), 0.01), None);
        let scaled: Vec<Vec<Point>> = reference
            .iter()
            .map(|polygon| {
                polygon
                    .iter()
                    .map(|q| p(100. + (q.x - 100.) * 1.1, 100. + (q.y - 100.) * 1.1))
                    .collect()
            })
            .collect();
        assert_eq!(rigid_turn(&reference, &scaled, centre, 0.01), None);
        assert_eq!(rigid_turn(&[], &[], centre, 0.01), Some((0., 1.)));
    }

    #[test]
    fn a_round_cap_is_a_half_disc_beyond_the_end() {
        let end = p(10., 10.);
        let cap: Vec<_> = round_cap(end, p(3., 0.), 2.).collect();
        assert!(cap.len() >= 4, "{}", cap.len());
        let mut area = 0.;
        for [a, b, c] in &cap {
            assert_eq!(*a, end, "fanned from the end");
            for q in [b, c] {
                let r = f64::from(q.x - end.x).hypot(f64::from(q.y - end.y));
                close(r.round(), 2.);
                assert!(q.x >= end.x - 1e-5, "beyond the butt end: {q:?}");
            }
            area += 0.5 * f64::from((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs();
        }
        let half_disc = std::f64::consts::PI * 2.;
        assert!(
            area > 0.9 * half_disc && area <= half_disc,
            "{area} of {half_disc}"
        );
        // Both sides of the end are reached.
        let ys: Vec<f32> = cap.iter().flat_map(|t| [t[1].y, t[2].y]).collect();
        assert!(ys.iter().any(|y| (y - 12.).abs() < 1e-4));
        assert!(ys.iter().any(|y| (y - 8.).abs() < 1e-4));
        assert!(
            round_cap(end, p(0., 0.), 2.).next().is_none(),
            "no direction"
        );
        assert!(round_cap(end, p(1., 0.), 0.).next().is_none(), "no width");
    }

    #[test]
    fn a_round_cap_has_exactly_the_triangles_of_its_turns_worked_out_each_time() {
        // The cap as the sines and cosines of every slice give it.
        let direct = |end: Point, outward: Point, radius: f32| -> Vec<[Point; 3]> {
            let length = outward.x.hypot(outward.y);
            if !(length > 0. && radius > 0.) {
                return Vec::new();
            }
            let (dx, dy) = (outward.x / length, outward.y / length);
            let (nx, ny) = (-dy, dx);
            let slices = ((radius * 3.).ceil() as usize).clamp(CAP_MIN_SLICES, CAP_MAX_SLICES);
            let at = |i: usize| {
                let angle = std::f32::consts::PI * i as f32 / slices as f32;
                let (s, c) = angle.sin_cos();
                p(
                    end.x + radius * (nx * c + dx * s),
                    end.y + radius * (ny * c + dy * s),
                )
            };
            (0..slices).map(|i| [end, at(i), at(i + 1)]).collect()
        };
        let bits = |triangles: &[[Point; 3]]| -> Vec<u32> {
            triangles
                .iter()
                .flatten()
                .flat_map(|q| [q.x.to_bits(), q.y.to_bits()])
                .collect()
        };
        let ends = [p(10., 10.), p(-3.25, 140.7), p(0.1, -0.3)];
        let outwards = [
            p(3., 0.),
            p(0., -2.),
            p(-1.5, 2.5),
            p(1e-3, 7.),
            p(-4., -4.),
        ];
        // Every slice count, and radii below and past them.
        let mut radii: Vec<(f32, Option<usize>)> = (CAP_MIN_SLICES..=CAP_MAX_SLICES)
            .map(|slices| ((slices as f32 - 0.5) / 3., Some(slices)))
            .collect();
        radii.extend([
            (0.2, Some(CAP_MIN_SLICES)),
            (1., Some(CAP_MIN_SLICES)),
            (9., Some(CAP_MAX_SLICES)),
            (1e6, Some(CAP_MAX_SLICES)),
        ]);
        for end in ends {
            for outward in outwards {
                for (radius, slices) in &radii {
                    let cap: Vec<_> = round_cap(end, outward, *radius).collect();
                    assert_eq!(Some(cap.len()), *slices, "radius {radius}");
                    assert_eq!(
                        bits(&cap),
                        bits(&direct(end, outward, *radius)),
                        "{end:?} {outward:?} {radius}"
                    );
                }
                for radius in [0., -2., f32::NAN] {
                    assert_eq!(round_cap(end, outward, radius).len(), 0, "radius {radius}");
                }
            }
            for outward in [p(0., 0.), p(f32::NAN, 1.)] {
                assert_eq!(round_cap(end, outward, 2.).len(), 0, "{outward:?}");
            }
        }
    }

    #[test]
    fn lines_group_by_alpha_step_ascending_and_in_batch_order() {
        let mut groups = AlphaStepGroups::default();
        let grouped = |groups: &AlphaStepGroups| -> Vec<(u8, Vec<usize>)> {
            groups
                .steps()
                .map(|(step, lines)| (step, lines.to_vec()))
                .collect()
        };
        groups.group([0.5, 1., 0., 0.5, 0.2, 1., 0.501, -1.].into_iter());
        assert_eq!(
            grouped(&groups),
            [(51, vec![4]), (128, vec![0, 3, 6]), (255, vec![1, 5])],
            "step 0 (lines 2 and 7) paints nothing"
        );
        // Grouped again: nothing of the last batch stays.
        groups.group([0.2, 0.2].into_iter());
        assert_eq!(grouped(&groups), [(51, vec![0, 1])]);
        groups.group([0., 0.].into_iter());
        assert!(grouped(&groups).is_empty());
        groups.group(std::iter::empty());
        assert!(grouped(&groups).is_empty());
    }

    #[test]
    fn line_alphas_group_by_eight_bit_step() {
        assert_eq!(alpha_step(0.), 0);
        assert_eq!(alpha_step(1.), 255);
        assert_eq!(alpha_step(0.5), 128);
        assert_eq!(alpha_step(0.501), alpha_step(0.5));
        assert_eq!(alpha_step(-1.), 0);
        assert_eq!(alpha_step(2.), 255);
    }

    #[test]
    fn the_nebula_bakes_one_at_a_time_and_never_again_once_ready() {
        let step = |step| ImageId::MiniNebula { step, side_px: 108 };
        assert_eq!(stream_to_bake(step(1), None, None), Some(step(1)));
        assert_eq!(stream_to_bake(step(1), Some(step(1)), None), None);
        assert_eq!(stream_to_bake(step(2), Some(step(1)), None), Some(step(2)));
        assert_eq!(
            stream_to_bake(step(3), Some(step(1)), Some(step(2))),
            None,
            "one on its way"
        );
        let wider = ImageId::MiniNebula {
            step: 2,
            side_px: 140,
        };
        assert_eq!(stream_to_bake(wider, Some(step(2)), None), Some(wider));
    }
}
