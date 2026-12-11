//! Sound playback: one player process at a time on a background thread,
//! bounded by a deadline; built-in tones are cached as WAV files first.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::tones::builtin_wav;
use gentle_core::notifications::player_error_line;

/// Gentle Shell's bounded playback deadline.
const PLAYBACK_TIMEOUT: Duration = Duration::from_millis(11_000);

/// One playback at a time, like Gentle Shell's shared playback reservation.
static PLAYING: AtomicBool = AtomicBool::new(false);

/// Play `sound` now; while another sound plays, after it ([`queue`]): with
/// the Companion in the task panel, a notification's sound and a Companion
/// alert's for the same moment are both heard, one after the other.
pub(super) fn play(sound: String) {
    play_with(sound, queue);
}

/// Play `sound` now, or hand it to `later` while the player is busy.
fn play_with(sound: String, later: impl FnOnce(String)) {
    let Some(_reservation) = reserve() else {
        later(sound);
        return;
    };
    let _spawned = std::thread::Builder::new()
        .name("alert-sound".into())
        .spawn(move || {
            let _ = play_reserved(&sound, false);
            drop(_reservation);
        });
    // A failed spawn drops the closure and its reservation.
}

/// Play `sound` now; skipped while another sound plays.
pub(super) fn play_now(sound: String) {
    play_with(sound, drop);
}

/// Test playback uses the same reservation, tone resolution and player as a
/// real alert, but returns the failure instead of swallowing it. The caller
/// runs this away from the UI thread.
pub(super) fn test(sound: String) -> Result<(), PlaybackError> {
    let _reservation = reserve().ok_or(PlaybackError::Busy)?;
    play_reserved(&sound, true)
}

/// How many sounds may wait for the player at once; one more is dropped.
const QUEUE_LIMIT: usize = 16;

/// How long a queued sound waits for the player before it is dropped: a
/// sound playing now always ends within its deadline.
const QUEUE_WAIT: Duration = Duration::from_millis(PLAYBACK_TIMEOUT.as_millis() as u64 + 1_000);

/// How often a queued sound asks whether the player is free.
const QUEUE_POLL: Duration = Duration::from_millis(50);

/// Play `sound` after the sounds queued before it, waiting for the player
/// instead of skipping while it is busy (the Companion's alerts: one per
/// agent tab, and after a notification's sound for the same moment). A
/// full queue drops it.
pub(super) fn queue(sound: String) {
    static QUEUE: std::sync::OnceLock<Option<std::sync::mpsc::SyncSender<String>>> =
        std::sync::OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let queue = spawn_queue(|sound| {
            let _ = play_reserved(sound, false);
        });
        if queue.is_none() {
            eprintln!("gentle-shell-gpui: the alert sound queue could not start");
        }
        queue
    });
    let Some(queue) = queue else {
        return;
    };
    match queue.try_send(sound) {
        Ok(()) => {}
        Err(std::sync::mpsc::TrySendError::Full(_)) => {
            eprintln!("gentle-shell-gpui: an alert sound was dropped: too many waiting");
        }
        Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
            eprintln!("gentle-shell-gpui: an alert sound was dropped: the queue stopped");
        }
    }
}

/// The thread that plays queued sounds in order with `play`, each once the
/// player is free (bounded by [`QUEUE_WAIT`]); `None` when it can't start.
fn spawn_queue(
    play: impl Fn(&str) + Send + 'static,
) -> Option<std::sync::mpsc::SyncSender<String>> {
    let (tx, rx) = std::sync::mpsc::sync_channel::<String>(QUEUE_LIMIT);
    std::thread::Builder::new()
        .name("alert-sound-queue".into())
        .spawn(move || {
            for sound in rx {
                // A sound that never gets the player within its wait is
                // dropped (the next one waits afresh).
                let deadline = Instant::now() + QUEUE_WAIT;
                let reservation = loop {
                    if let Some(reservation) = reserve() {
                        break Some(reservation);
                    }
                    if Instant::now() >= deadline {
                        break None;
                    }
                    std::thread::sleep(QUEUE_POLL);
                };
                match reservation {
                    Some(reservation) => {
                        play(&sound);
                        drop(reservation);
                    }
                    None => eprintln!(
                        "gentle-shell-gpui: an alert sound was dropped: the player stayed busy"
                    ),
                }
            }
        })
        .ok()?;
    Some(tx)
}

struct Reservation;

fn reserve() -> Option<Reservation> {
    if PLAYING.swap(true, Ordering::AcqRel) {
        None
    } else {
        Some(Reservation)
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        PLAYING.store(false, Ordering::Release);
    }
}

fn play_reserved(sound: &str, capture_stderr: bool) -> Result<(), PlaybackError> {
    let path = match sound_path(sound) {
        Ok(path) => path,
        Err(SoundPathError::CacheUnavailable) => {
            return Err(PlaybackError::CacheUnavailable);
        }
        Err(SoundPathError::CacheWrite { dir, error }) => {
            return Err(PlaybackError::CacheWrite { dir, error });
        }
    };
    run_player(&path, capture_stderr)
}

#[derive(Debug)]
pub(super) enum SoundPathError {
    CacheUnavailable,
    CacheWrite {
        dir: std::path::PathBuf,
        error: String,
    },
}

/// The file to play: the user's, or the bundled tone written once to the cache.
fn sound_path(sound: &str) -> Result<std::path::PathBuf, SoundPathError> {
    if let Some(path) = sound.strip_prefix("file:") {
        return Ok(std::path::PathBuf::from(path));
    }
    let id = sound
        .strip_prefix("builtin:")
        .ok_or(SoundPathError::CacheUnavailable)?;
    let bytes = builtin_wav(id).ok_or(SoundPathError::CacheUnavailable)?;
    let dir = dirs::cache_dir()
        .ok_or(SoundPathError::CacheUnavailable)?
        .join("gentle-shell-gpui")
        .join("sounds");
    let path = dir.join(format!("{id}.wav"));
    let current = std::fs::metadata(&path).is_ok_and(|m| m.len() == bytes.len() as u64);
    if !current {
        let write = (|| {
            std::fs::create_dir_all(&dir)?;
            let temp = dir.join(format!("{id}.{}.tmp", std::process::id()));
            std::fs::write(&temp, &bytes)?;
            std::fs::rename(&temp, &path)
        })();
        if let Err(error) = write {
            return Err(SoundPathError::CacheWrite {
                dir,
                error: error.to_string(),
            });
        }
    }
    Ok(path)
}

/// Gentle Shell's players: `afplay` on macOS, the first of
/// `paplay`/`pw-play`/`aplay` on Linux (nothing found: silent), and on Windows
/// the fixed system PowerShell, hidden: WAV through .NET `SoundPlayer` (as
/// Gentle Shell does) and anything else (an imported MP3 or OGG) through
/// WPF's `MediaPlayer`, which `SoundPlayer` cannot decode.
#[cfg(target_os = "macos")]
fn player_command(path: &Path) -> Option<std::process::Command> {
    let mut command = pi_rpc::command("/usr/bin/afplay");
    command.arg(path);
    Some(command)
}

#[cfg(target_os = "windows")]
fn player_command(path: &Path) -> Option<std::process::Command> {
    // Same trust anchor as Gentle Shell's adapter; the path travels in the
    // environment, so no byte of it becomes command text.
    let mut command =
        pi_rpc::command("C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe");
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            windows_player_script(path),
        ])
        .env("GENTLE_ALERT_SOUND", path);
    Some(command)
}

/// `SoundPlayer` plays WAV synchronously.
#[cfg(any(target_os = "windows", test))]
const WINDOWS_WAV_SCRIPT: &str =
    "(New-Object System.Media.SoundPlayer $env:GENTLE_ALERT_SOUND).PlaySync()";

/// `MediaPlayer` plays asynchronously, so the script waits for the file's
/// length to load (at most 3 s), plays it and sleeps through it (at most
/// 10 s, under [`PLAYBACK_TIMEOUT`]; 3 s when the length never loads).
#[cfg(any(target_os = "windows", test))]
const WINDOWS_MEDIA_SCRIPT: &str = "Add-Type -AssemblyName PresentationCore; \
    $p = New-Object System.Windows.Media.MediaPlayer; \
    $p.Open([Uri]$env:GENTLE_ALERT_SOUND); \
    $t = 0; \
    while (-not $p.NaturalDuration.HasTimeSpan -and $t -lt 30) { Start-Sleep -Milliseconds 100; $t++ }; \
    $p.Play(); \
    $ms = 3000; \
    if ($p.NaturalDuration.HasTimeSpan) { $ms = [Math]::Min(10000, [int]$p.NaturalDuration.TimeSpan.TotalMilliseconds) }; \
    Start-Sleep -Milliseconds ($ms + 200); \
    $p.Close()";

/// The PowerShell script that plays `path` on Windows: WAV (any case) through
/// `SoundPlayer`, every other file through `MediaPlayer`.
#[cfg(any(target_os = "windows", test))]
fn windows_player_script(path: &Path) -> &'static str {
    let wav = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("wav"));
    if wav {
        WINDOWS_WAV_SCRIPT
    } else {
        WINDOWS_MEDIA_SCRIPT
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn player_command(path: &Path) -> Option<std::process::Command> {
    let player = ["/usr/bin/paplay", "/usr/bin/pw-play", "/usr/bin/aplay"]
        .into_iter()
        .find(|p| Path::new(p).is_file())?;
    let mut command = pi_rpc::command(player);
    command.arg(path);
    Some(command)
}

#[derive(Debug)]
pub(super) enum PlaybackError {
    Busy,
    CacheUnavailable,
    CacheWrite { dir: PathBuf, error: String },
    NoPlayer,
    Start(String),
    Exit { code: Option<i32>, stderr: String },
    TimedOut,
    Wait(String),
}

fn run_player(path: &Path, capture_stderr: bool) -> Result<(), PlaybackError> {
    use std::process::Stdio;
    let Some(mut command) = player_command(path) else {
        return Err(PlaybackError::NoPlayer);
    };
    let mut child = match command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(if capture_stderr {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            return Err(PlaybackError::Start(format!(
                "{}: {error}",
                command.get_program().to_string_lossy()
            )));
        }
    };
    if !capture_stderr {
        // Real alerts keep the original silent player loop and deadline.
        let started = Instant::now();
        while let Ok(None) = child.try_wait() {
            if started.elapsed() >= PLAYBACK_TIMEOUT {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        return Ok(());
    }
    // Keep the actual spawn error rather than only the program name.
    let stderr = child
        .stderr
        .take()
        .ok_or(PlaybackError::Start("stderr pipe".into()))?;
    let started = Instant::now();
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = sender.send(bounded_stderr(stderr));
    });
    let mut wait_error = None;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(error) => {
                wait_error = Some(error.to_string());
                break None;
            }
        }
        if started.elapsed() >= PLAYBACK_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    // A descendant can inherit stderr and keep the pipe open after the player
    // exits. Never let that extend the playback deadline.
    let detail = receiver
        .recv_timeout(Duration::from_millis(100))
        .unwrap_or_default();
    if let Some(error) = wait_error {
        return Err(PlaybackError::Wait(error));
    }
    let Some(status) = status else {
        return Err(PlaybackError::TimedOut);
    };
    if status.success() {
        Ok(())
    } else {
        Err(PlaybackError::Exit {
            code: status.code(),
            stderr: detail,
        })
    }
}

/// Drain stderr (so a full pipe cannot stall playback) but keep only a small
/// prefix for the Test result.
fn bounded_stderr(mut stderr: impl Read) -> String {
    const LIMIT: usize = 4096;
    let mut kept = Vec::new();
    let mut buffer = [0; 1024];
    loop {
        let count = match stderr.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => count,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        let keep = count.min(LIMIT.saturating_sub(kept.len()));
        kept.extend_from_slice(&buffer[..keep]);
    }
    let decoded = decode_player_output(&kept);
    player_error_line(&decoded).to_string()
}

#[cfg(windows)]
fn decode_player_output(bytes: &[u8]) -> String {
    use windows::Win32::Globalization::{
        CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar,
    };

    let fallback = || {
        String::from_utf8_lossy(bytes)
            .chars()
            .filter(|c| !c.is_control() && *c != '\u{fffd}')
            .collect()
    };
    unsafe {
        let len = MultiByteToWideChar(CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, None);
        if len <= 0 {
            return fallback();
        }
        let mut wide = vec![0u16; len as usize];
        let written = MultiByteToWideChar(
            CP_OEMCP,
            MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
            bytes,
            Some(&mut wide),
        );
        if written <= 0 {
            return fallback();
        }
        String::from_utf16_lossy(&wide[..written as usize])
    }
}

#[cfg(not(windows))]
fn decode_player_output(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::{Reservation, bounded_stderr, play_with, reserve, spawn_queue};
    use super::{WINDOWS_MEDIA_SCRIPT, WINDOWS_WAV_SCRIPT, windows_player_script};
    use std::path::Path;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    #[test]
    fn windows_plays_wav_with_sound_player_and_the_rest_with_media_player() {
        for wav in ["C:\\s\\failed.wav", "C:\\s\\failed.WAV", "/tmp/tone.wav"] {
            assert_eq!(windows_player_script(Path::new(wav)), WINDOWS_WAV_SCRIPT);
        }
        for other in ["C:\\s\\failed.mp3", "C:\\s\\warning.ogg", "C:\\s\\noext"] {
            assert_eq!(
                windows_player_script(Path::new(other)),
                WINDOWS_MEDIA_SCRIPT
            );
        }
        // The path only ever travels in the environment, never in the script.
        assert!(WINDOWS_MEDIA_SCRIPT.contains("$env:GENTLE_ALERT_SOUND"));
        assert!(WINDOWS_MEDIA_SCRIPT.contains("[Math]::Min(10000"));
    }

    #[test]
    fn queued_sounds_wait_for_the_player_and_play_in_order() {
        let played = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = played.clone();
        let busy = reserve_within(Duration::from_secs(3)).expect("the player is free");
        let queue = spawn_queue(move |sound| log.lock().unwrap().push(sound.to_string()))
            .expect("the queue starts");
        queue.try_send("failed.wav".into()).unwrap();
        queue.try_send("warning.mp3".into()).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(
            played.lock().unwrap().is_empty(),
            "nothing plays while another sound holds the player"
        );
        drop(busy);
        let deadline = Instant::now() + Duration::from_secs(3);
        while played.lock().unwrap().len() < 2 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(*played.lock().unwrap(), ["failed.wav", "warning.mp3"]);
        assert!(
            reserve_within(Duration::from_secs(3)).is_some(),
            "each queued sound frees the player"
        );
    }

    /// The player's reservation, once free within `wait` (another test may
    /// hold it a moment).
    fn reserve_within(wait: Duration) -> Option<Reservation> {
        let deadline = Instant::now() + wait;
        loop {
            if let Some(reservation) = reserve() {
                return Some(reservation);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_busy_player_hands_the_sound_to_the_queue() {
        let busy = reserve_within(Duration::from_secs(3)).expect("the player is free");
        let mut later = None;
        play_with("builtin:needs-you".into(), |sound| later = Some(sound));
        drop(busy);
        assert_eq!(later.as_deref(), Some("builtin:needs-you"));
    }

    #[test]
    fn stderr_keeps_the_first_line_and_drains_the_pipe() {
        let input = "error: ".repeat(2000);
        assert_eq!(bounded_stderr(input.as_bytes()), &input[..200]);
        assert_eq!(bounded_stderr(&b"\n \n first \nsecond"[..]), "first");
    }

    #[cfg(windows)]
    #[test]
    fn windows_output_decodes_the_console_oem_code_page() {
        use super::decode_player_output;
        use windows::Win32::Globalization::{CP_OEMCP, WideCharToMultiByte};

        let text = "Excepción al llamar a \"PlaySync\" - español";
        let wide: Vec<u16> = text.encode_utf16().collect();
        let len = unsafe { WideCharToMultiByte(CP_OEMCP, 0, &wide, None, None, None) };
        assert!(len > 0);
        let mut bytes = vec![0u8; len as usize];
        let written =
            unsafe { WideCharToMultiByte(CP_OEMCP, 0, &wide, Some(&mut bytes), None, None) };
        assert_eq!(written, len);
        assert_eq!(decode_player_output(&bytes), text);
    }
}
