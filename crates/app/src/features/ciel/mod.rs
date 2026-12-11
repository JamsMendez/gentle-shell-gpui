//! Ciel scenes: the CielScenes pages (`assets/ciel`, from CielWin's
//! `Wallpaper/Web`) embedded in the executable and served from memory on an
//! origin of their own (see `browser::Isolation::Ciel`), so they need no
//! network and no CielWin. Which file a request names, the page rewrite and
//! the scene addresses live in [`gentle_core::ciel`]. Where the active
//! agent's scene shows (nowhere, the workspaces sidebar, the right sidebar
//! or the task panel) is a setting (`cielScene`, off by default) kept here;
//! the block itself is the workspace's (`workspace::sidebars::ciel`), which
//! lends a task panel a [`PanelSlot`] to draw it in.
//!
//! The person reads it as their Companion: a name they choose in
//! Configuration (`companionName`; empty: the language's "Companion") shows
//! in a one-line caption under the scene ([`name_caption`]).
//!
//! The native scenes paint at most 30 or 60 frames a second, a setting
//! (`companionFps`, 60 by default: [`ciel::CompanionFps`]) kept here and
//! read by the [`painter`] on every refresh, so a change applies at once.
//!
//! The alert sounds are the person's own (none ships with the app): a file
//! picked in Configuration is copied into `ciel-sounds/` next to the app's
//! `settings.json` (`failed.<ext>`, `warning.<ext>`), its name saved there
//! (`cielFailedSound`, `cielWarningSound`), and served on the scene origin
//! (`sounds/<kind>`), where the page plays it; with the native scenes the
//! app plays the file itself ([`play_sound`], through the alert player of
//! `features::alerts`, which on Windows plays WAV only).
//!
//! The page's native view draws above GPUI, so it steps aside while
//! something covers it; in its place the block draws the scene's still
//! ([`still_layer`]), a picture of the page taken while it showed
//! ([`decode_still`]), so a dialog, a menu or a tooltip draws over the
//! scene instead of over an empty block.
//!
//! While [`ciel::NATIVE_SCENES`] is on (as it ships now), the block
//! paints a native scene instead ([`NativeView`], drawn by [`painter`]):
//! Idle ([`idle`]) while the agent waits, Explorer ([`explorer`]) while it
//! only runs read-only tools, Raphael ([`raphael`]) while the model
//! reasons (a thinking block streams), Processing ([`processing`]) for the
//! rest of its turn ([`ciel::native_scene`]); no page and no still. The
//! alert overlay draws natively over whichever scene shows
//! ([`NativeView::set_alert`]) and its imported sound plays natively
//! ([`play_sound`]). The pages above stay, unused, for when it is off.

pub mod explorer;
pub mod idle;
pub mod painter;
pub mod processing;
pub mod raphael;

use std::borrow::Cow;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gentle_core::ciel::{self, Placement, Response, Scene};
use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Bounds, Context, Entity, EntityId, Global,
    ImageSource, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render,
    RenderImage, StyleRefinement, Styled as _, Window, WindowId, canvas, div, img, rems,
};

use crate::features::browser::WebSurface;
use crate::shared::{language, themes, ui};

/// Bounds measured during a frame's prepaint, read when it paints or when
/// the next frame is laid out.
pub type Measured = Rc<Cell<Option<Bounds<Pixels>>>>;

/// A native scene's view ([`ciel::NATIVE_SCENES`]).
#[derive(Clone)]
pub enum NativeView {
    Raphael(Entity<raphael::RaphaelView>),
    Idle(Entity<idle::IdleView>),
    Explorer(Entity<explorer::ExplorerView>),
    Processing(Entity<processing::ProcessingView>),
}

impl NativeView {
    /// A new view of `scene`, its clock starting now.
    pub fn new(scene: ciel::NativeScene, cx: &mut App) -> Self {
        match scene {
            ciel::NativeScene::Raphael => {
                NativeView::Raphael(cx.new(|_| raphael::RaphaelView::new()))
            }
            ciel::NativeScene::Idle => NativeView::Idle(cx.new(|_| idle::IdleView::new())),
            ciel::NativeScene::Explorer => {
                NativeView::Explorer(cx.new(|_| explorer::ExplorerView::new()))
            }
            ciel::NativeScene::Processing => {
                NativeView::Processing(cx.new(|_| processing::ProcessingView::new()))
            }
        }
    }

    /// The scene it paints.
    pub fn scene(&self) -> ciel::NativeScene {
        match self {
            NativeView::Raphael(_) => ciel::NativeScene::Raphael,
            NativeView::Idle(_) => ciel::NativeScene::Idle,
            NativeView::Explorer(_) => ciel::NativeScene::Explorer,
            NativeView::Processing(_) => ciel::NativeScene::Processing,
        }
    }

    pub fn entity_id(&self) -> EntityId {
        match self {
            NativeView::Raphael(view) => view.entity_id(),
            NativeView::Idle(view) => view.entity_id(),
            NativeView::Explorer(view) => view.entity_id(),
            NativeView::Processing(view) => view.entity_id(),
        }
    }

    /// Drop its images from GPUI's atlas: it goes (hidden, or another
    /// scene shows).
    pub fn release(&self, window: &mut Window, cx: &mut App) {
        match self {
            NativeView::Raphael(view) => view.update(cx, |view, _| view.release(window)),
            NativeView::Idle(view) => view.update(cx, |view, _| view.release(window)),
            NativeView::Explorer(view) => view.update(cx, |view, _| view.release(window)),
            NativeView::Processing(view) => view.update(cx, |view, _| view.release(window)),
        }
    }

    /// Draw `alert` (started at its instant) over the scene from `now` on;
    /// `None`: no alert. The same alert again changes nothing.
    pub fn set_alert(&self, alert: Option<(ciel::Alert, Instant)>, now: Instant, cx: &mut App) {
        let alert = alert.map(|(alert, started)| painter::SceneAlert {
            kind: alert.overlay_kind(),
            started,
            duration: Duration::from_millis(ciel::alert_ms(alert)),
        });
        match self {
            NativeView::Raphael(view) => view.update(cx, |view, cx| view.set_alert(alert, now, cx)),
            NativeView::Idle(view) => view.update(cx, |view, cx| view.set_alert(alert, now, cx)),
            NativeView::Explorer(view) => {
                view.update(cx, |view, cx| view.set_alert(alert, now, cx))
            }
            NativeView::Processing(view) => {
                view.update(cx, |view, cx| view.set_alert(alert, now, cx))
            }
        }
    }

    /// The alert it draws, for a test.
    #[cfg(test)]
    pub fn alert(&self, cx: &App) -> Option<painter::SceneAlert> {
        match self {
            NativeView::Raphael(view) => view.read(cx).alert(),
            NativeView::Idle(view) => view.read(cx).alert(),
            NativeView::Explorer(view) => view.read(cx).alert(),
            NativeView::Processing(view) => view.read(cx).alert(),
        }
    }

    /// The images it holds in GPUI's atlas.
    #[cfg(test)]
    pub fn images_held(&self, cx: &App) -> usize {
        match self {
            NativeView::Raphael(view) => view.read(cx).images_held(),
            NativeView::Idle(view) => view.read(cx).images_held(),
            NativeView::Explorer(view) => view.read(cx).images_held(),
            NativeView::Processing(view) => view.read(cx).images_held(),
        }
    }

    fn view(self) -> AnyView {
        match self {
            NativeView::Raphael(view) => view.into(),
            NativeView::Idle(view) => view.into(),
            NativeView::Explorer(view) => view.into(),
            NativeView::Processing(view) => view.into(),
        }
    }
}

impl IntoElement for NativeView {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        match self {
            NativeView::Raphael(view) => view.into_any_element(),
            NativeView::Idle(view) => view.into_any_element(),
            NativeView::Explorer(view) => view.into_any_element(),
            NativeView::Processing(view) => view.into_any_element(),
        }
    }
}

/// What the block shows: the scene's page in a web view, or a native
/// scene ([`ciel::NATIVE_SCENES`]).
#[derive(Clone)]
pub enum ScenePage {
    Web(Entity<WebSurface>),
    Native(NativeView),
}

impl ScenePage {
    pub fn entity_id(&self) -> EntityId {
        match self {
            ScenePage::Web(page) => page.entity_id(),
            ScenePage::Native(scene) => scene.entity_id(),
        }
    }
}

impl IntoElement for ScenePage {
    type Element = AnyElement;

    fn into_element(self) -> AnyElement {
        match self {
            ScenePage::Web(page) => page.into_any_element(),
            // Cached: the window's other redraws reuse its last frame, so
            // it only draws anew when it asks to (or the window refreshes).
            ScenePage::Native(scene) => scene
                .view()
                .cached(StyleRefinement::default().size_full())
                .into_any_element(),
        }
    }
}

/// The block paints the native scenes: [`ciel::NATIVE_SCENES`] (a test
/// may choose either, [`set_native_scenes_for_test`]).
pub fn native_scenes(cx: &App) -> bool {
    #[cfg(test)]
    if let Some(choice) = cx.try_global::<NativeScenesForTest>() {
        return choice.0;
    }
    let _ = cx;
    ciel::NATIVE_SCENES
}

#[cfg(test)]
struct NativeScenesForTest(bool);

#[cfg(test)]
impl Global for NativeScenesForTest {}

/// The scenes a test runs with: the native scenes or the web pages.
#[cfg(test)]
pub fn set_native_scenes_for_test(native: bool, cx: &mut App) {
    cx.set_global(NativeScenesForTest(native));
}

/// The scene's place at the bottom of a task panel
/// ([`Placement::Panel`]): what the workspace, which owns the scene's page,
/// lends the session view of the active tab's focused agent pane. The
/// session measures the room and the block where they draw; the workspace
/// decides the block's side and what covers it.
#[derive(Clone)]
pub struct PanelSlot {
    /// The panel's cards area as laid out: the room above the block.
    pub room: Measured,
    /// The block as laid out.
    pub block: Measured,
    /// The composer's column as laid out, its menus and prompts included:
    /// the block steps aside where they reach it.
    pub composer: Measured,
    /// The block's side this frame (at 100 %) and what it shows; `None`
    /// while the room is still measured or too small.
    pub shown: Option<(f32, ScenePage)>,
    /// The scene's still, drawn in the page's place while it is covered.
    pub still: Option<Arc<RenderImage>>,
    /// Something covers the window this frame (the page steps aside).
    pub concealed: bool,
}

impl PartialEq for PanelSlot {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.room, &other.room)
            && Rc::ptr_eq(&self.block, &other.block)
            && Rc::ptr_eq(&self.composer, &other.composer)
            && match (&self.shown, &other.shown) {
                (None, None) => true,
                (Some((a, page)), Some((b, other))) => {
                    a == b && page.entity_id() == other.entity_id()
                }
                _ => false,
            }
            && match (&self.still, &other.still) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                _ => false,
            }
            && self.concealed == other.concealed
    }
}

/// The debug selector of the scene's still, where it draws.
pub const STILL_SELECTOR: &str = "ciel-scene-still";

/// A PNG of the scene's page as a picture GPUI draws: straight alpha kept
/// (the scene's background is transparent), in GPUI's BGRA order. `None`
/// for bytes that aren't a PNG.
pub fn decode_still(png: &[u8]) -> Option<RenderImage> {
    let mut pixels = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(RenderImage::new(vec![image::Frame::new(pixels)]))
}

/// The scene's `still`, filling the block, while `page` is covered (by
/// what covers the window, `concealed`, or as last painted): drawn in the
/// GPUI tree, so what covers the block draws over it. Nothing while the
/// page shows, with no still of this scene yet, or for the native scene
/// (GPUI content, which needs none).
pub fn still_layer(
    page: &ScenePage,
    still: Option<&Arc<RenderImage>>,
    concealed: bool,
    cx: &App,
) -> Option<AnyElement> {
    let ScenePage::Web(page) = page else {
        return None;
    };
    let still = still?.clone();
    (concealed || page.read(cx).is_covered()).then(|| {
        div()
            .debug_selector(|| STILL_SELECTOR.into())
            .absolute()
            .inset_0()
            .child(img(ImageSource::Render(still)).size_full())
            .into_any_element()
    })
}

/// The debug selector of the companion's name caption under the scene.
pub const CAPTION_SELECTOR: &str = "ciel-companion-name";

/// The companion's name, one small muted line centered under the scene,
/// cut with an ellipsis when it doesn't fit; [`ciel::BLOCK_CAPTION`] tall,
/// as the block's room counts it. Drawn in the GPUI tree, outside the
/// page's bounds, so it shows whether the page or its still draws.
pub fn name_caption(cx: &App) -> AnyElement {
    let name = companion_label(cx);
    let selector = format!("{CAPTION_SELECTOR}-{name}");
    div()
        .debug_selector(|| CAPTION_SELECTOR.into())
        .flex_none()
        .w_full()
        .min_w_0()
        .h(rems(ciel::BLOCK_CAPTION / 16.))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .child(
            div()
                .debug_selector(move || selector)
                .min_w_0()
                .max_w_full()
                .truncate()
                .text_xs()
                .line_height(rems(ciel::BLOCK_CAPTION / 16.))
                .text_color(ui::muted())
                .child(name),
        )
        .into_any_element()
}

struct CielSceneChoice(Placement);

impl Global for CielSceneChoice {}

/// The native scenes' chosen frame rate.
struct CompanionFpsChoice(ciel::CompanionFps);

impl Global for CompanionFpsChoice {}

/// The companion's saved name (`None`: the default).
#[derive(Clone, Default)]
struct CompanionName(Option<String>);

impl Global for CompanionName {}

/// The imported alert sounds' names, as saved.
#[derive(Clone, Default)]
struct CielSounds {
    failed: Option<String>,
    warning: Option<String>,
}

impl Global for CielSounds {}

impl CielSounds {
    fn read(settings: &Path) -> Self {
        Self {
            failed: read_sound(settings, ciel::Alert::Failed),
            warning: read_sound(settings, ciel::Alert::Warning),
        }
    }

    fn of(&mut self, alert: ciel::Alert) -> &mut Option<String> {
        match alert {
            ciel::Alert::Failed => &mut self.failed,
            ciel::Alert::Warning => &mut self.warning,
        }
    }
}

/// Read the saved choice and sounds.
pub fn init(cx: &mut App) {
    let path = themes::store_path();
    let placement = path.as_deref().map_or(Placement::Off, read);
    cx.set_global(CielSceneChoice(placement));
    cx.set_global(CompanionName(path.as_deref().and_then(read_name)));
    cx.set_global(CompanionFpsChoice(
        path.as_deref()
            .map_or_else(ciel::CompanionFps::default, read_fps),
    ));
    cx.set_global(
        path.as_deref()
            .map_or_else(CielSounds::default, CielSounds::read),
    );
}

/// Where the scene shows (Configuration › Appearance › Workspace).
pub fn placement(cx: &App) -> Placement {
    cx.try_global::<CielSceneChoice>()
        .map_or(Placement::Off, |choice| choice.0)
}

/// Move or hide the scene and save the choice; every window redraws.
pub fn set_placement(placement: Placement, cx: &mut App) {
    cx.set_global(CielSceneChoice(placement));
    cx.refresh_windows();
    if let Some(path) = themes::store_path()
        && let Err(err) = write(&path, placement)
    {
        eprintln!("gentle-shell-gpui: could not save the Ciel scene setting: {err}");
    }
}

/// The choice a test runs with, without writing the user's settings.
#[cfg(test)]
pub fn set_for_test(placement: Placement, cx: &mut App) {
    cx.set_global(CielSceneChoice(placement));
}

/// The most frames a second the native scenes paint (Configuration ›
/// Appearance › Workspace; 60 until one is chosen).
pub fn companion_fps(cx: &App) -> ciel::CompanionFps {
    cx.try_global::<CompanionFpsChoice>()
        .map_or_else(ciel::CompanionFps::default, |choice| choice.0)
}

/// Choose the native scenes' frame rate and save it; the scenes take it
/// from their next frame.
pub fn set_companion_fps(fps: ciel::CompanionFps, cx: &mut App) {
    if companion_fps(cx) == fps {
        return;
    }
    cx.set_global(CompanionFpsChoice(fps));
    cx.refresh_windows();
    if let Some(path) = themes::store_path()
        && let Err(err) = write_fps(&path, fps)
    {
        eprintln!("gentle-shell-gpui: could not save the Companion frame rate: {err}");
    }
}

/// A frame rate a test runs with, without writing the user's settings.
#[cfg(test)]
pub fn set_companion_fps_for_test(fps: ciel::CompanionFps, cx: &mut App) {
    cx.set_global(CompanionFpsChoice(fps));
}

/// The companion's saved name (`None`: none given, the default shows).
pub fn companion_name(cx: &App) -> Option<String> {
    cx.try_global::<CompanionName>()
        .and_then(|name| name.0.clone())
}

/// The name the caption shows: the saved one or the interface language's
/// default ("Companion").
pub fn companion_label(cx: &App) -> String {
    let default = language::text(cx, "workspace.companion.default_name");
    ciel::companion_caption(companion_name(cx).as_deref(), &default).to_string()
}

/// Name the companion as typed (trimmed, cut to its longest; empty: the
/// default) and save it; every window redraws.
pub fn set_companion_name(text: &str, cx: &mut App) {
    let name = ciel::companion_name(text);
    // Unchanged (the same name typed again, spaces around it): no write.
    if companion_name(cx) == name {
        return;
    }
    cx.set_global(CompanionName(name.clone()));
    cx.refresh_windows();
    if let Some(path) = themes::store_path()
        && let Err(err) = write_name(&path, name.as_deref())
    {
        eprintln!("gentle-shell-gpui: could not save the companion's name: {err}");
    }
}

/// A name a test runs with, without writing the user's settings.
#[cfg(test)]
pub fn set_companion_name_for_test(text: &str, cx: &mut App) {
    cx.set_global(CompanionName(ciel::companion_name(text)));
}

/// The name of `alert`'s imported sound (`None`: silent).
pub fn sound(alert: ciel::Alert, cx: &App) -> Option<String> {
    cx.try_global::<CielSounds>()
        .and_then(|sounds| sounds.clone().of(alert).clone())
}

/// A sound a test runs with, without writing the user's settings.
#[cfg(test)]
pub fn set_sound_for_test(alert: ciel::Alert, name: Option<&str>, cx: &mut App) {
    let mut sounds = cx.try_global::<CielSounds>().cloned().unwrap_or_default();
    *sounds.of(alert) = name.map(str::to_string);
    cx.set_global(sounds);
}

/// Play `alert`'s imported sound once (nothing when none is imported),
/// natively: the native scenes have no page to play it. One sound plays
/// at a time (one already playing: skipped). A test records the file
/// asked for instead ([`take_sounds_played_for_test`]).
pub fn play_sound(alert: ciel::Alert, cx: &mut App) {
    let Some(name) = sound(alert, cx) else {
        return;
    };
    #[cfg(test)]
    {
        cx.default_global::<SoundsPlayedForTest>().0.push(name);
    }
    #[cfg(not(test))]
    {
        let _ = cx;
        if let Some(settings) = themes::store_path() {
            crate::features::alerts::play_file(&sounds_dir(&settings).join(name));
        }
    }
}

/// Queue `alert`'s imported sound (nothing when none is imported): it
/// plays after the sounds queued or playing before it, never skipped while
/// the player is busy. Each agent tab's alerts sound this way in the task
/// panel placement, seen or not. A test records the file asked for
/// instead ([`take_sounds_queued_for_test`]).
pub fn queue_sound(alert: ciel::Alert, cx: &App) {
    let Some(name) = sound(alert, cx) else {
        return;
    };
    #[cfg(test)]
    SOUNDS_QUEUED_FOR_TEST.with(|queued| queued.borrow_mut().push(name));
    #[cfg(not(test))]
    if let Some(settings) = themes::store_path() {
        crate::features::alerts::queue_file(&sounds_dir(&settings).join(name));
    }
}

#[cfg(test)]
thread_local! {
    static SOUNDS_QUEUED_FOR_TEST: std::cell::RefCell<Vec<String>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The sound files [`queue_sound`] was asked for on this thread since the
/// last call.
#[cfg(test)]
pub fn take_sounds_queued_for_test() -> Vec<String> {
    SOUNDS_QUEUED_FOR_TEST.with(|queued| std::mem::take(&mut *queued.borrow_mut()))
}

/// The sounds a test asked [`play_sound`] for.
#[cfg(test)]
#[derive(Default)]
struct SoundsPlayedForTest(Vec<String>);

#[cfg(test)]
impl Global for SoundsPlayedForTest {}

/// The sound files [`play_sound`] was asked for since the last call.
#[cfg(test)]
pub fn take_sounds_played_for_test(cx: &mut App) -> Vec<String> {
    std::mem::take(&mut cx.default_global::<SoundsPlayedForTest>().0)
}

/// Why a sound wasn't imported.
#[derive(Debug)]
pub enum SoundError {
    /// Not a WAV, MP3 or OGG file.
    Unsupported,
    /// Over [`ciel::SOUND_MAX_BYTES`].
    TooLarge,
    /// Reading, copying or saving failed.
    Io(std::io::Error),
}

impl From<std::io::Error> for SoundError {
    fn from(err: std::io::Error) -> Self {
        SoundError::Io(err)
    }
}

/// Copy `source` in as `alert`'s sound and save its name; it plays from
/// the next alert on.
pub fn import_sound(alert: ciel::Alert, source: &Path, cx: &mut App) -> Result<String, SoundError> {
    let settings = themes::store_path()
        .ok_or_else(|| SoundError::Io(std::io::Error::other("no app data folder")))?;
    let name = import_into(&settings, alert, source)?;
    set_sound(alert, Some(name.clone()), cx);
    Ok(name)
}

/// Forget `alert`'s sound (it goes silent) and remove its copy.
pub fn clear_sound(alert: ciel::Alert, cx: &mut App) {
    set_sound(alert, None, cx);
    if let Some(settings) = themes::store_path()
        && let Err(err) = clear_in(&settings, alert)
    {
        eprintln!(
            "gentle-shell-gpui: could not clear the Ciel {} sound: {err}",
            alert.name()
        );
    }
}

fn set_sound(alert: ciel::Alert, name: Option<String>, cx: &mut App) {
    let mut sounds = cx.try_global::<CielSounds>().cloned().unwrap_or_default();
    *sounds.of(alert) = name;
    cx.set_global(sounds);
    cx.refresh_windows();
}

/// The folder the sounds are copied into, next to the settings file at
/// `settings`.
fn sounds_dir(settings: &Path) -> PathBuf {
    settings
        .parent()
        .unwrap_or(Path::new("."))
        .join(ciel::SOUNDS_DIR)
}

/// The sound saved for `alert` in the settings file at `settings`.
fn read_sound(settings: &Path, alert: ciel::Alert) -> Option<String> {
    ciel::saved_sound(
        alert,
        themes::read_key(settings, alert.sound_key()).as_ref(),
    )
}

/// Copy `source` into the sounds folder as `alert`'s file, drop its copy
/// of another kind, and save its name in the settings file at `settings`.
fn import_into(settings: &Path, alert: ciel::Alert, source: &Path) -> Result<String, SoundError> {
    let name = ciel::sound_file_name(alert, source).ok_or(SoundError::Unsupported)?;
    if std::fs::metadata(source)?.len() > ciel::SOUND_MAX_BYTES {
        return Err(SoundError::TooLarge);
    }
    let dir = sounds_dir(settings);
    std::fs::create_dir_all(&dir)?;
    let target = dir.join(&name);
    // Picking the copy itself again: it is there already.
    let same = std::fs::canonicalize(source).ok() == std::fs::canonicalize(&target).ok()
        && target.exists();
    if !same {
        std::fs::copy(source, &target)?;
    }
    remove_copies(&dir, alert, Some(&name));
    themes::write_key(
        settings,
        alert.sound_key(),
        serde_json::Value::String(name.clone()),
    )?;
    Ok(name)
}

/// Forget `alert`'s sound in the settings file at `settings` and remove
/// its copies.
fn clear_in(settings: &Path, alert: ciel::Alert) -> std::io::Result<()> {
    themes::write_key(settings, alert.sound_key(), serde_json::Value::Null)?;
    remove_copies(&sounds_dir(settings), alert, None);
    Ok(())
}

/// Remove `alert`'s copies in `dir` but `keep`.
fn remove_copies(dir: &Path, alert: ciel::Alert, keep: Option<&str>) {
    for extension in ciel::SOUND_EXTENSIONS {
        let name = format!("{}.{extension}", alert.name());
        if Some(name.as_str()) != keep {
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
}

/// `alert`'s sound as the settings file at `settings` names it: its bytes
/// and type, or a 404 (none chosen, missing, too large).
fn sound_response(settings: &Path, alert: ciel::Alert) -> Response<'static> {
    let Some(name) = read_sound(settings, alert) else {
        return Response::not_found();
    };
    let path = sounds_dir(settings).join(&name);
    let fits = std::fs::metadata(&path).is_ok_and(|meta| meta.len() <= ciel::SOUND_MAX_BYTES);
    match (fits, ciel::sound_content_type(&name)) {
        (true, Some(content_type)) => match std::fs::read(&path) {
            Ok(bytes) => Response {
                status: 200,
                content_type: Some(content_type),
                body: Cow::Owned(bytes),
            },
            Err(_) => Response::not_found(),
        },
        _ => Response::not_found(),
    }
}

/// The choice saved in the settings file at `path` (off when missing).
fn read(path: &Path) -> Placement {
    Placement::from_json(themes::read_key(path, ciel::SETTINGS_KEY).as_ref())
}

/// Save the choice in the settings file at `path`, keeping its other keys.
fn write(path: &Path, placement: Placement) -> std::io::Result<()> {
    themes::write_key(path, ciel::SETTINGS_KEY, placement.to_json())
}

/// The frame rate saved in the settings file at `path` (60 when missing).
fn read_fps(path: &Path) -> ciel::CompanionFps {
    ciel::CompanionFps::from_json(themes::read_key(path, ciel::COMPANION_FPS_KEY).as_ref())
}

/// Save the frame rate in the settings file at `path`, keeping its other
/// keys.
fn write_fps(path: &Path, fps: ciel::CompanionFps) -> std::io::Result<()> {
    themes::write_key(path, ciel::COMPANION_FPS_KEY, fps.to_json())
}

/// The companion's name saved in the settings file at `path`.
fn read_name(path: &Path) -> Option<String> {
    ciel::saved_companion_name(themes::read_key(path, ciel::COMPANION_NAME_KEY).as_ref())
}

/// Save the companion's name (`None`: the default) in the settings file at
/// `path`, keeping its other keys.
fn write_name(path: &Path, name: Option<&str>) -> std::io::Result<()> {
    themes::write_key(
        path,
        ciel::COMPANION_NAME_KEY,
        ciel::companion_name_json(name),
    )
}

/// Where the tooltips drawn this frame are, per window: a tooltip that may
/// reach a Ciel block (the sidebar's tiles, the right sidebar's footer)
/// reports itself here, and the block steps aside from it.
#[derive(Default)]
struct Tooltips(HashMap<WindowId, Bounds<Pixels>>);

impl Global for Tooltips {}

/// Wrap a tooltip so a Ciel block learns where it draws.
pub fn measured_tooltip(tip: AnyView, cx: &mut App) -> AnyView {
    cx.new(|_| MeasuredTooltip { tip }).into()
}

/// [`measured_tooltip`] while the scene goes to `at`; the tooltip as it is
/// otherwise.
pub fn measured_tooltip_at(at: Placement, tip: AnyView, cx: &mut App) -> AnyView {
    if placement(cx) == at {
        measured_tooltip(tip, cx)
    } else {
        tip
    }
}

/// The measured tooltip of `window` this frame, if one draws.
pub fn tooltip_bounds(window: &Window, cx: &App) -> Option<Bounds<Pixels>> {
    cx.try_global::<Tooltips>()
        .and_then(|tips| tips.0.get(&window.window_handle().window_id()))
        .copied()
}

/// Forget `window`'s tooltip before this frame's are laid out (they are
/// laid out after the window's root).
pub fn clear_tooltip(window: &Window, cx: &mut App) {
    if let Some(tips) = cx.try_global::<Tooltips>()
        && tips.0.contains_key(&window.window_handle().window_id())
    {
        cx.global_mut::<Tooltips>()
            .0
            .remove(&window.window_handle().window_id());
    }
}

/// GPUI's tooltip, as placed, measured where it draws.
struct MeasuredTooltip {
    tip: AnyView,
}

impl Render for MeasuredTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().relative().child(self.tip.clone()).child(
            canvas(
                |bounds, window, cx| {
                    cx.default_global::<Tooltips>()
                        .0
                        .insert(window.window_handle().window_id(), bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
    }
}

/// The scheme the scenes are served on, apart from the generative UI
/// sandbox's (`gentleui`).
pub const SCHEME: &str = "ciel";

/// Every embedded scene file, by its path under `assets/ciel`. The shared
/// font's licence (`shared/fonts/OFL.txt`) and `LICENSE` stay in the repo
/// only: nothing the pages load.
const FILES: &[(&str, &[u8])] = {
    macro_rules! files {
        ($($path:literal),* $(,)?) => {
            &[$(($path, include_bytes!(concat!("../../../assets/ciel/", $path)))),*]
        };
    }
    files![
        "processing/index.html",
        "processing/styles.css",
        "processing/js/config.js",
        "processing/js/layers.js",
        "processing/js/main.js",
        "processing/js/math.js",
        "processing/js/nebula.js",
        "processing/js/render-loop.js",
        "processing/js/scene-data.js",
        "processing/js/see-through-hook.js",
        "processing/js/sphere.js",
        "processing/js/sprites.js",
        "explorer/index.html",
        "explorer/styles.css",
        "explorer/js/animate.js",
        "explorer/js/config.js",
        "explorer/js/earth.js",
        "explorer/js/glyphs.js",
        "explorer/js/main.js",
        "explorer/js/math.js",
        "explorer/js/render-loop.js",
        "explorer/js/rings.js",
        "explorer/js/rising-sparks.js",
        "explorer/js/see-through-hook.js",
        "idle/index.html",
        "idle/styles.css",
        "idle/js/animate.js",
        "idle/js/config.js",
        "idle/js/earth.js",
        "idle/js/glyphs.js",
        "idle/js/main.js",
        "idle/js/math.js",
        "idle/js/render-loop.js",
        "idle/js/rings.js",
        "idle/js/see-through-hook.js",
        "shared/fonts/ArchivoBlack-Regular.ttf",
        "shared/js/alert-overlay.js",
    ]
};

fn file(path: &str) -> Option<&'static [u8]> {
    FILES
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, bytes)| *bytes)
}

/// The scene origin's answer to a request for `path` (its URL path without
/// the leading `/`): an imported alert sound, read as it is asked for, or
/// a scene file; a 404 for anything else.
pub fn serve(path: &str) -> Response<'static> {
    if let Some(alert) = ciel::sound_request(path) {
        return themes::store_path().map_or_else(Response::not_found, |settings| {
            sound_response(&settings, alert)
        });
    }
    ciel::respond(path, file)
}

/// `path` on the scene origin. WebView2 maps custom schemes to
/// `http://<scheme>.localhost`.
pub fn origin_url(path: &str) -> String {
    if cfg!(windows) {
        format!("http://{SCHEME}.localhost/{path}")
    } else {
        format!("{SCHEME}://localhost/{path}")
    }
}

/// The address a `WebSurface::ciel` loads to show `scene` (its mini
/// variant at 30 fps), with `alert` on for its remaining milliseconds and
/// `sound`'s imported file played once as it loads.
pub fn scene_url(
    scene: Scene,
    alert: Option<(ciel::Alert, u64)>,
    sound: Option<ciel::Alert>,
) -> String {
    origin_url(&ciel::scene_path_with_sound(scene, alert, sound))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_page_is_served_rewritten() {
        let page = serve("processing/index.html");
        assert_eq!(page.status, 200);
        assert_eq!(page.content_type, Some("text/html; charset=utf-8"));
        let html = std::str::from_utf8(&page.body).unwrap();
        assert!(!html.contains("qrc:"));
        assert!(html.contains("script-src 'self'; style-src 'self'; font-src 'self'"));
        assert_eq!(html.matches(ciel::HOST_STYLE_LINK).count(), 1);
    }

    #[test]
    fn every_scene_and_its_files_are_served() {
        for scene in Scene::ALL {
            let page = serve(&format!("{}/index.html", scene.name()));
            assert_eq!(page.status, 200, "{scene:?}");
            let html = String::from_utf8(page.body.into_owned()).unwrap();
            for src in html
                .split("src=\"")
                .skip(1)
                .chain(html.split("href=\"").skip(1))
                .filter_map(|rest| rest.split('"').next())
            {
                let path = match src.strip_prefix("../") {
                    Some(shared) => shared.to_string(),
                    None => format!("{}/{src}", scene.name()),
                };
                assert_eq!(serve(&path).status, 200, "{scene:?} loads {path}");
            }
        }
        let font = serve("shared/fonts/ArchivoBlack-Regular.ttf");
        assert_eq!(font.content_type, Some("font/ttf"));
        assert_eq!(serve(ciel::HOST_STYLE_PATH).status, 200);
    }

    #[test]
    fn anything_else_is_404() {
        for path in [
            "bogus.html",
            "processing/bogus.js",
            "../Cargo.toml",
            "processing/../../Cargo.toml",
            "raphael/index.html",
            "shared/fonts/OFL.txt",
        ] {
            let response = serve(path);
            assert_eq!(response.status, 404, "{path}");
            assert!(response.body.is_empty());
        }
    }

    /// The table names every servable file in `assets/ciel`, and only those.
    #[test]
    fn the_table_matches_the_assets_folder() {
        fn walk(dir: &std::path::Path, root: &std::path::Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, root, out);
                } else {
                    let relative = path.strip_prefix(root).unwrap();
                    let name = relative
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join("/");
                    if ciel::resolve(&name).is_some() {
                        out.push(name);
                    }
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ciel");
        let mut on_disk = Vec::new();
        walk(&root, &root, &mut on_disk);
        on_disk.sort();
        let mut table: Vec<String> = FILES.iter().map(|(name, _)| name.to_string()).collect();
        table.sort();
        assert_eq!(table, on_disk);
    }

    /// A fresh folder under the system temp dir, removed by the test.
    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gentle-ciel-{tag}-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_scene_setting_is_saved_and_read_back() {
        let dir = scratch("setting");
        let path = dir.join("settings.json");
        assert_eq!(read(&path), Placement::Off, "off without a settings file");
        std::fs::write(&path, r#"{"theme":"Nord"}"#).unwrap();
        assert_eq!(read(&path), Placement::Off, "off without the key");

        write(&path, Placement::Right).unwrap();
        assert_eq!(read(&path), Placement::Right);
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["cielScene"], serde_json::json!("right"));
        assert_eq!(saved["theme"], serde_json::json!("Nord"), "other keys stay");

        write(&path, Placement::Panel).unwrap();
        assert_eq!(read(&path), Placement::Panel);
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["cielScene"], serde_json::json!("panel"));

        write(&path, Placement::Left).unwrap();
        assert_eq!(read(&path), Placement::Left);
        write(&path, Placement::Off).unwrap();
        assert_eq!(read(&path), Placement::Off);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_companions_name_is_saved_and_read_back() {
        let dir = scratch("name");
        let path = dir.join("settings.json");
        assert_eq!(read_name(&path), None, "the default without a file");
        std::fs::write(&path, r#"{"theme":"Nord"}"#).unwrap();
        assert_eq!(read_name(&path), None, "the default without the key");

        write_name(&path, Some("Aria")).unwrap();
        assert_eq!(read_name(&path), Some("Aria".to_string()));
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["companionName"], serde_json::json!("Aria"));
        assert_eq!(saved["theme"], serde_json::json!("Nord"), "other keys stay");

        write_name(&path, None).unwrap();
        assert_eq!(read_name(&path), None, "cleared: the default again");
        std::fs::write(&path, r#"{"companionName":"   "}"#).unwrap();
        assert_eq!(read_name(&path), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_companion_frame_rate_is_saved_and_read_back() {
        use ciel::CompanionFps;
        let dir = scratch("fps");
        let path = dir.join("settings.json");
        assert_eq!(read_fps(&path), CompanionFps::Sixty, "60 without a file");
        std::fs::write(&path, r#"{"theme":"Nord"}"#).unwrap();
        assert_eq!(read_fps(&path), CompanionFps::Sixty, "60 without the key");

        write_fps(&path, CompanionFps::Thirty).unwrap();
        assert_eq!(read_fps(&path), CompanionFps::Thirty);
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["companionFps"], serde_json::json!(30));
        assert_eq!(saved["theme"], serde_json::json!("Nord"), "other keys stay");

        write_fps(&path, CompanionFps::Sixty).unwrap();
        assert_eq!(read_fps(&path), CompanionFps::Sixty);
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["companionFps"], serde_json::json!(60));

        std::fs::write(&path, r#"{"companionFps":45}"#).unwrap();
        assert_eq!(read_fps(&path), CompanionFps::Sixty, "anything else: 60");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[gpui::test]
    fn the_companion_frame_rate_is_60_until_one_is_chosen(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            assert_eq!(companion_fps(cx), ciel::CompanionFps::Sixty);
            set_companion_fps_for_test(ciel::CompanionFps::Thirty, cx);
            assert_eq!(companion_fps(cx).fps(), 30.);
        });
    }

    #[gpui::test]
    fn the_caption_names_the_companion_or_says_companion(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            assert_eq!(companion_label(cx), "Companion", "the default");
            set_companion_name_for_test("  Aria  ", cx);
            assert_eq!(companion_name(cx), Some("Aria".to_string()));
            assert_eq!(companion_label(cx), "Aria");
            set_companion_name_for_test(" ", cx);
            assert_eq!(companion_label(cx), "Companion", "empty: the default");
        });
    }

    /// A file saved by the switch this choice replaced keeps its meaning.
    #[test]
    fn the_old_switch_reads_as_the_workspaces_sidebar() {
        let dir = scratch("old-switch");
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{"cielScene":true}"#).unwrap();
        assert_eq!(read(&path), Placement::Left);
        std::fs::write(&path, r#"{"cielScene":false}"#).unwrap();
        assert_eq!(read(&path), Placement::Off);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_imported_sound_is_copied_saved_served_and_cleared() {
        use ciel::Alert;
        let dir = scratch("sound");
        let settings = dir.join("data").join("settings.json");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, r#"{"theme":"Nord"}"#).unwrap();
        let source = dir.join("Boom.WAV");
        std::fs::write(&source, b"RIFF-wav").unwrap();
        assert_eq!(
            read_sound(&settings, Alert::Failed),
            None,
            "silent at first"
        );
        assert_eq!(sound_response(&settings, Alert::Failed).status, 404);

        let name = import_into(&settings, Alert::Failed, &source).unwrap();
        assert_eq!(name, "failed.wav");
        let copy = dir.join("data").join("ciel-sounds").join("failed.wav");
        assert_eq!(std::fs::read(&copy).unwrap(), b"RIFF-wav");
        assert!(source.exists(), "the source stays");
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
        assert_eq!(saved["cielFailedSound"], serde_json::json!("failed.wav"));
        assert_eq!(saved["theme"], serde_json::json!("Nord"), "other keys stay");
        assert_eq!(read_sound(&settings, Alert::Failed), Some(name));
        assert_eq!(read_sound(&settings, Alert::Warning), None, "one kind only");

        let served = sound_response(&settings, Alert::Failed);
        assert_eq!(served.status, 200);
        assert_eq!(served.content_type, Some("audio/wav"));
        assert_eq!(served.body.as_ref(), b"RIFF-wav");
        assert_eq!(sound_response(&settings, Alert::Warning).status, 404);

        // Another kind of file replaces the copy.
        let mp3 = dir.join("ding.mp3");
        std::fs::write(&mp3, b"ID3").unwrap();
        assert_eq!(
            import_into(&settings, Alert::Failed, &mp3).unwrap(),
            "failed.mp3"
        );
        assert!(!copy.exists(), "the old copy goes");
        assert_eq!(
            sound_response(&settings, Alert::Failed).content_type,
            Some("audio/mpeg")
        );
        // Picking the copy itself keeps it.
        let kept = dir.join("data").join("ciel-sounds").join("failed.mp3");
        assert_eq!(
            import_into(&settings, Alert::Failed, &kept).unwrap(),
            "failed.mp3"
        );
        assert_eq!(std::fs::read(&kept).unwrap(), b"ID3");

        clear_in(&settings, Alert::Failed).unwrap();
        assert_eq!(read_sound(&settings, Alert::Failed), None);
        assert!(!kept.exists(), "its copy goes");
        assert_eq!(sound_response(&settings, Alert::Failed).status, 404);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_sound_of_another_kind_or_too_large_is_refused() {
        use ciel::Alert;
        let dir = scratch("sound-refused");
        let settings = dir.join("settings.json");
        let flac = dir.join("song.flac");
        std::fs::write(&flac, b"fLaC").unwrap();
        assert!(matches!(
            import_into(&settings, Alert::Warning, &flac),
            Err(SoundError::Unsupported)
        ));
        let big = dir.join("big.ogg");
        let file = std::fs::File::create(&big).unwrap();
        file.set_len(ciel::SOUND_MAX_BYTES + 1).unwrap();
        drop(file);
        assert!(matches!(
            import_into(&settings, Alert::Warning, &big),
            Err(SoundError::TooLarge)
        ));
        assert!(matches!(
            import_into(&settings, Alert::Warning, &dir.join("missing.wav")),
            Err(SoundError::Io(_))
        ));
        assert!(!settings.exists(), "nothing saved");
        assert!(!dir.join("ciel-sounds").exists(), "nothing copied");
        assert_eq!(read_sound(&settings, Alert::Warning), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A hand-edited setting naming any other file serves nothing.
    #[test]
    fn a_saved_name_outside_the_alerts_own_files_serves_nothing() {
        use ciel::Alert;
        let dir = scratch("sound-tampered");
        let settings = dir.join("settings.json");
        std::fs::write(dir.join("secret.wav"), b"x").unwrap();
        std::fs::write(&settings, r#"{"cielWarningSound":"../secret.wav"}"#).unwrap();
        assert_eq!(read_sound(&settings, Alert::Warning), None);
        assert_eq!(sound_response(&settings, Alert::Warning).status, 404);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_scene_pages_load_the_host_script_and_allow_their_sounds() {
        let page = serve("idle/index.html");
        let html = std::str::from_utf8(&page.body).unwrap();
        assert!(html.contains("media-src 'self'"));
        assert_eq!(html.matches(ciel::HOST_SCRIPT_TAG).count(), 1);
        let script = serve(ciel::HOST_SCRIPT_PATH);
        assert_eq!(script.status, 200);
        let url = scene_url(Scene::Idle, None, Some(ciel::Alert::Warning));
        assert!(url.ends_with("/idle/index.html?variant=mini&fps=30#sound=warning"));
    }

    #[test]
    fn a_still_keeps_its_transparency_in_gpuis_pixel_order() {
        let mut picture = image::RgbaImage::new(2, 1);
        picture.put_pixel(0, 0, image::Rgba([10, 20, 30, 255]));
        picture.put_pixel(1, 0, image::Rgba([200, 100, 50, 0]));
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(picture)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let still = decode_still(png.get_ref()).expect("a PNG decodes");
        let size = still.size(0);
        assert_eq!((size.width.0, size.height.0), (2, 1));
        assert_eq!(
            still.as_bytes(0).unwrap(),
            &[30, 20, 10, 255, 50, 100, 200, 0]
        );
        assert!(decode_still(b"not a picture").is_none());
    }

    #[test]
    fn scene_urls_are_on_the_scene_origin() {
        let url = scene_url(Scene::Processing, None, None);
        assert!(url.ends_with("/processing/index.html?variant=mini&fps=30"));
        assert!(url.starts_with(&origin_url("")));
    }
}
