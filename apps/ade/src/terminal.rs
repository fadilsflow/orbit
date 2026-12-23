use std::{
    collections::{HashMap, HashSet},
    io::{self, Read, Write},
    num::NonZeroU16,
    sync::{
        Arc,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use portable_pty::{Child, ExitStatus, MasterPty, PtySize, native_pty_system};

use crate::{agent, process::signal_group, store::Snapshot};

const BYTES: usize = 2 * 1024 * 1024;
const CHUNK: usize = 8192;

#[derive(Clone, Debug)]
pub struct Frame {
    pub rows: Vec<Arc<Vec<vt100::Cell>>>,
    pub cols: u16,
    pub cursor: Option<(u16, u16)>,
    pub scroll: usize,
    pub history: usize,
    pub application_cursor: bool,
    pub bracketed_paste: bool,
    pub mouse: vt100::MouseProtocolMode,
    pub mouse_encoding: vt100::MouseProtocolEncoding,
}

#[derive(Default)]
struct VtEvents {
    responses: Vec<Vec<u8>>,
    activity: Option<ProgramActivity>,
}

struct ProgramActivity {
    provider: Option<&'static str>,
    state: Option<&'static str>,
}

fn program_activity(body: &[u8]) -> Option<ProgramActivity> {
    if body.len() > 4087 {
        return None;
    }
    let mut provider = None;
    let mut state = None;
    for field in std::str::from_utf8(body).ok()?.split(':') {
        let Some((key, value)) = field.split_once('=') else {
            continue;
        };
        match key {
            "id" => return None,
            "app" => {
                provider = Some(match value {
                    "codex" => "codex",
                    "claude" | "claude-code" => "claude",
                    "agy" | "antigravity" => "antigravity",
                    "opencode" => "opencode",
                    _ => return None,
                })
            }
            "state" => state = Some(value),
            _ => {}
        }
    }
    let state = match state? {
        "working" => Some("working"),
        "blocked" => Some("waiting"),
        "done" => Some("done"),
        "error" => Some("error"),
        "idle" | "clear" => None,
        _ => return None,
    };
    Some(ProgramActivity { provider, state })
}

impl vt100::Callbacks for VtEvents {
    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        first: Option<u8>,
        second: Option<u8>,
        params: &[&[u16]],
        final_byte: char,
    ) {
        if self.responses.len() >= 64 || second.is_some() {
            return;
        }
        let value = params
            .first()
            .and_then(|value| value.first())
            .copied()
            .unwrap_or(0);
        let response = match (first, final_byte, value) {
            (None, 'c', 0) => "\x1b[?1;2c".into(),
            (Some(b'>'), 'c', 0) => "\x1b[>0;100;0c".into(),
            (None, 'n', 5) => "\x1b[0n".into(),
            (None | Some(b'?'), 'n', 6) => {
                let (row, col) = screen.cursor_position();
                let prefix = if first.is_some() { "?" } else { "" };
                format!("\x1b[{prefix}{};{}R", row + 1, col + 1)
            }
            (None, 't', 18) => {
                let (row, col) = screen.size();
                format!("\x1b[8;{row};{col}t")
            }
            _ => return,
        };
        self.responses.push(response.into_bytes());
    }

    fn unhandled_osc(&mut self, _: &mut vt100::Screen, params: &[&[u8]]) {
        if let [b"7501", body] = params {
            if *body == b"?" && self.responses.len() < 64 {
                self.responses.push(b"\x1b]7501;?:states=idle,working,blocked,done,error:kinds=permission,question,auth\x1b\\".to_vec());
            } else {
                self.activity = program_activity(body);
            }
        }
    }
}

pub struct Screen {
    parser: vt100::Parser<VtEvents>,
    sequence: i64,
    truncated: bool,
    previous: Option<Frame>,
}

impl Screen {
    pub fn new(snapshot: Option<Snapshot>, scrollback: usize, size: PtySize) -> Self {
        let mut parser = vt100::Parser::new_with_callbacks(
            nonzero(size.rows),
            nonzero(size.cols),
            scrollback.clamp(100, 20000),
            VtEvents::default(),
        );
        let mut sequence = 0;
        let mut truncated = false;
        if let Some(snapshot) = snapshot {
            parser.set_size(
                nonzero(snapshot.rows.unwrap_or(size.rows)),
                nonzero(snapshot.cols.unwrap_or(size.cols)),
            );
            parser.process(snapshot.data.as_bytes());
            sequence = snapshot.sequence;
            truncated = snapshot.truncated;
            *parser.callbacks_mut() = VtEvents::default();
        }
        Self {
            parser,
            sequence,
            truncated,
            previous: None,
        }
    }

    fn feed(&mut self, data: &[u8]) -> Vec<Vec<u8>> {
        self.sequence = self.sequence.saturating_add(1);
        self.parser.process(data);
        std::mem::take(&mut self.parser.callbacks_mut().responses)
    }

    pub fn frame(&mut self) -> Frame {
        let screen = self.parser.screen();
        let (rows, cols) = screen.size();
        let cols = cols.get();
        let scroll = screen.scrollback();
        let content: Vec<_> = (0..rows.get())
            .map(|row| {
                let cells = || (0..cols).filter_map(|col| screen.cell(row, col));
                if let Some(old) = self
                    .previous
                    .as_ref()
                    .and_then(|prev| prev.rows.get(row as usize))
                    && cells().eq(old.iter())
                {
                    return old.clone();
                }
                Arc::new(cells().cloned().collect())
            })
            .collect();
        let frame = Frame {
            rows: content,
            cols,
            cursor: (!screen.hide_cursor() && scroll == 0).then(|| screen.cursor_position()),
            scroll,
            history: screen.scrollback_len(),
            application_cursor: screen.application_cursor(),
            bracketed_paste: screen.bracketed_paste(),
            mouse: screen.mouse_protocol_mode(),
            mouse_encoding: screen.mouse_protocol_encoding(),
        };
        self.previous = Some(frame.clone());
        frame
    }

    pub fn scroll(&mut self, delta: isize) {
        let screen = self.parser.screen_mut();
        screen.set_scrollback(screen.scrollback().saturating_add_signed(delta));
    }

    #[cfg(test)]
    pub fn contents(&self) -> String {
        let screen = self.parser.screen();
        screen.contents()
    }

    pub fn search(&mut self, text: &str) -> Option<usize> {
        let text = text.to_lowercase();
        if text.is_empty() {
            return None;
        }
        let screen = self.parser.screen_mut();
        let original = screen.scrollback();
        let height = screen.size().0.get() as usize;
        let limit = screen.scrollback_len();
        for offset in (0..=limit).step_by(height).chain(std::iter::once(limit)) {
            screen.set_scrollback(offset);
            if screen.contents().to_lowercase().contains(&text) {
                return Some(offset);
            }
        }
        screen.set_scrollback(original);
        None
    }

    pub fn resize(&mut self, size: PtySize) {
        self.parser.set_size(nonzero(size.rows), nonzero(size.cols));
        self.sequence = self.sequence.saturating_add(1);
    }

    pub fn snapshot(&mut self) -> Snapshot {
        use vt100::capture::{BasicFormattedCaptureRange, BasicFormattedCaptureState};
        let screen = self.parser.screen_mut();
        let (rows, cols) = screen.size();
        let offset = screen.scrollback();
        screen.set_scrollback(0);
        let mut capture = Capture::default();
        let mut state = BasicFormattedCaptureState::new();
        if screen.alternate_screen() {
            let mut primary = vt100::Parser::new(rows, cols, 0);
            *primary.screen_mut() = screen.clone();
            primary.process(b"\x1b[?1049l");
            primary
                .screen()
                .write_contents_formatted_basic(
                    &mut capture,
                    BasicFormattedCaptureRange::Full(&mut state),
                )
                .unwrap();
            capture.push(&primary.screen().cursor_state_formatted());
            capture.push("\x1b[?1049h");
            capture.push(&screen.contents_formatted());
        } else {
            screen
                .write_contents_formatted_basic(
                    &mut capture,
                    BasicFormattedCaptureRange::Full(&mut state),
                )
                .unwrap();
            capture.push(&screen.cursor_state_formatted());
        }
        capture.push(&screen.input_mode_formatted());
        screen.set_scrollback(offset);
        Snapshot {
            sequence: self.sequence,
            data: format!("\x1b[0m{}", capture.text.replace('\n', "\r\n")),
            truncated: self.truncated || capture.truncated,
            cols: Some(cols.get()),
            rows: Some(rows.get()),
        }
    }
}

#[derive(Default)]
struct Capture {
    text: String,
    truncated: bool,
}

impl Capture {
    fn push(&mut self, text: &str) {
        self.text.push_str(text);
        if self.text.len() > BYTES {
            let cut = self.text[..self.text.floor_char_boundary(self.text.len() / 4)]
                .rfind('\n')
                .map_or(
                    self.text.floor_char_boundary(self.text.len() / 4),
                    |index| index + 1,
                );
            self.text.drain(..cut);
            self.truncated = true;
        }
    }
}

impl std::fmt::Write for Capture {
    fn write_str(&mut self, value: &str) -> std::fmt::Result {
        self.push(value);
        Ok(())
    }
}

fn nonzero(value: u16) -> NonZeroU16 {
    NonZeroU16::new(value.max(1)).unwrap()
}

enum ReadEvent {
    Data(Vec<u8>),
    Closed(Option<io::Error>),
}

pub struct Terminal {
    master: Box<dyn MasterPty + Send>,
    input: SyncSender<Vec<u8>>,
    output: Receiver<ReadEvent>,
    child: Box<dyn Child + Send + Sync>,
    pub screen: Screen,
    pub pid: u32,
    pub process: Option<(String, u32)>,
    launched_provider: Option<String>,
    groups: HashSet<u32>,
    kill_after: Option<Instant>,
    stopped: bool,
    exit: Option<ExitStatus>,
    output_closed: bool,
    pub dirty: bool,
    pub snapshot_dirty: bool,
    pub activity: Option<String>,
    pub activity_from_osc: bool,
    pending_activity: Option<ProgramActivity>,
    stop_error: Option<String>,
}

pub struct Tick {
    pub exit: Option<i64>,
    pub error: Option<String>,
}

impl Terminal {
    pub fn resume_agent(&mut self, provider: &str) {
        self.launched_provider = Some(provider.to_owned());
        self.process = Some((provider.to_owned(), self.pid));
        self.activity = None;
        self.activity_from_osc = false;
        self.pending_activity = None;
    }

    pub fn spawn(
        command: portable_pty::CommandBuilder,
        snapshot: Option<Snapshot>,
        scrollback: usize,
        size: PtySize,
        launched_provider: Option<&str>,
    ) -> Result<Self> {
        let pair = native_pty_system().openpty(size)?;
        let mut io = pair.master.try_clone_reader()?;
        let mut writer = pair.master.take_writer()?;
        let mut child = pair.slave.spawn_command(command)?;
        drop(pair.slave);
        let pid = child
            .process_id()
            .context("PTY child has no process identifier")?;
        let (output, rx) = sync_channel(32);
        let (input, tx) = sync_channel::<Vec<u8>>(32);
        let read = thread::Builder::new()
            .name("Orbit PTY reader".into())
            .spawn(move || {
                let mut buffer = [0; CHUNK];
                loop {
                    let event = match io.read(&mut buffer) {
                        Ok(0) => ReadEvent::Closed(None),
                        Ok(n) => ReadEvent::Data(buffer[..n].into()),
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                        Err(error) if error.raw_os_error() == Some(libc::EIO) => {
                            ReadEvent::Closed(None)
                        }
                        Err(error) => ReadEvent::Closed(Some(error)),
                    };
                    let closed = matches!(event, ReadEvent::Closed(_));
                    if output.send(event).is_err() || closed {
                        break;
                    }
                }
            });
        let write = thread::Builder::new()
            .name("Orbit PTY writer".into())
            .spawn(move || {
                for bytes in tx {
                    if let Err(error) = writer.write_all(&bytes)
                        && error.raw_os_error() != Some(libc::EIO)
                    {
                        eprintln!("Orbit PTY input failed: {error}");
                        break;
                    }
                }
            });
        if let Err(error) = read.and(write) {
            child
                .kill()
                .context("Could not stop a PTY after thread startup failed")?;
            child.wait()?;
            return Err(error.into());
        }
        let mut screen = Screen::new(snapshot, scrollback, size);
        if screen.parser.screen().size() != (nonzero(size.rows), nonzero(size.cols)) {
            screen.resize(size);
        }
        // A fresh process always starts in the normal screen with its own input
        // modes. Leaving the alternate screen restores the saved primary cursor,
        // so only do that when the restored snapshot actually used it.
        if screen.parser.screen().alternate_screen() {
            screen.feed(b"\x1b[?1049l");
        }
        screen.feed(
            b"\x1b[?1l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?2004l\x1b[?25h\x1b[0m\r\n",
        );
        Ok(Self {
            master: pair.master,
            input,
            output: rx,
            child,
            screen,
            pid,
            process: launched_provider.map(|provider| (provider.into(), pid)),
            launched_provider: launched_provider.map(str::to_owned),
            groups: HashSet::from([pid]),
            kill_after: None,
            stopped: false,
            exit: None,
            output_closed: false,
            dirty: true,
            snapshot_dirty: false,
            activity: None,
            activity_from_osc: false,
            pending_activity: None,
            stop_error: None,
        })
    }

    pub fn input(&self, bytes: Vec<u8>) -> Result<()> {
        ensure!(
            bytes.len() <= 256 * 1024,
            "Terminal input is limited to 256 KiB per paste"
        );
        self.input
            .try_send(bytes)
            .context("Terminal cannot accept more input")
    }

    pub fn resize(&mut self, rows: u16, cols: u16) -> Result<()> {
        let size = geometry(rows, cols);
        if self.master.get_size()? != size {
            self.master.resize(size)?;
            self.screen.resize(size);
            self.dirty = true;
            self.snapshot_dirty = true;
        }
        Ok(())
    }

    pub fn refresh_process(&mut self, processes: &[agent::Process]) {
        let current = agent::foreground(processes, self.pid)
            .filter(|(name, _)| {
                self.launched_provider
                    .as_deref()
                    .is_none_or(|provider| provider == *name)
            })
            .or_else(|| {
                let provider = self.launched_provider.as_deref()?;
                processes
                    .iter()
                    .any(|row| row.pid == self.pid && i64::from(row.group) == row.foreground)
                    .then_some((provider, self.pid))
            })
            .map(|(name, pid)| (name.into(), pid));
        if current != self.process {
            self.activity = None;
            self.activity_from_osc = false;
            self.process = current;
        }
        // A CLI can emit its first state before the next foreground process scan.
        if let Some(activity) = self.pending_activity.take() {
            self.apply_program_activity(activity);
        }
        if self.exit.is_none() && self.kill_after.is_none() {
            let owned = agent::descendants(processes, self.pid);
            self.groups.retain(|group| {
                *group == self.pid || processes.iter().any(|row| row.group == *group)
            });
            self.groups.extend(
                processes
                    .iter()
                    .filter(|row| owned.contains(&row.pid))
                    .map(|row| row.group)
                    .filter(|pid| *pid > 1),
            );
        }
    }

    fn apply_program_activity(&mut self, activity: ProgramActivity) {
        if self
            .process
            .as_ref()
            .is_some_and(|(name, _)| activity.provider.is_none_or(|provider| provider == name))
        {
            self.activity = activity.state.map(str::to_owned);
            self.activity_from_osc = self.activity.is_some();
        }
    }

    pub fn stop(&mut self) -> Result<()> {
        if self.kill_after.is_none() {
            self.signal(libc::SIGTERM)?;
            self.stopped = true;
        }
        Ok(())
    }

    /// Terminates the process group when Orbit closes. Shells receive SIGHUP so
    /// their native history is flushed; agent CLIs receive SIGTERM first.
    pub fn suspend(&mut self, shell: bool) -> Result<()> {
        if self.kill_after.is_none() {
            self.signal(if shell { libc::SIGHUP } else { libc::SIGTERM })?;
        }
        Ok(())
    }

    fn signal(&mut self, signal: libc::c_int) -> Result<()> {
        let mut failure = None;
        for group in &self.groups {
            if let Err(error) = signal_group(*group, signal) {
                failure = Some(error);
            }
        }
        match signal {
            libc::SIGTERM => {
                self.kill_after = Some(Instant::now() + Duration::from_millis(220));
            }
            libc::SIGHUP => {
                self.kill_after = Some(Instant::now() + Duration::from_millis(400));
            }
            _ => {}
        }
        if let Some(error) = failure {
            return Err(error.into());
        }
        Ok(())
    }

    pub fn tick(&mut self) -> Result<Option<Tick>> {
        for _ in 0..32 {
            let Ok(event) = self.output.try_recv() else {
                break;
            };
            match event {
                ReadEvent::Data(data) => {
                    for response in self.screen.feed(&data) {
                        if let Err(error) = self.input(response) {
                            self.stop_error =
                                Some(format!("Could not answer terminal query: {error}"));
                        }
                    }
                    if let Some(activity) = self.screen.parser.callbacks_mut().activity.take() {
                        if self.process.is_none() && activity.provider.is_some() {
                            self.pending_activity = Some(activity);
                        } else {
                            self.apply_program_activity(activity);
                        }
                    }
                    self.dirty = true;
                    self.snapshot_dirty = true;
                }
                ReadEvent::Closed(error) => {
                    self.output_closed = true;
                    if let Some(error) = error {
                        self.stop_error = Some(error.to_string());
                    }
                }
            }
        }
        if self.exit.is_none() {
            self.exit = self.child.try_wait()?;
        }
        if (self.exit.is_some() || self.output_closed)
            && self.kill_after.is_none()
            && !self.groups.is_empty()
        {
            self.signal(libc::SIGTERM)?;
        }
        if self.kill_after.is_some_and(|time| Instant::now() >= time) {
            self.signal(libc::SIGKILL)?;
            self.kill_after = None;
            self.groups.clear();
        }
        if let Some(status) = &self.exit
            && self.output_closed
            && self.kill_after.is_none()
        {
            return Ok(Some(Tick {
                exit: (!self.stopped).then(|| i64::from(status.exit_code())),
                error: self.stop_error.take(),
            }));
        }
        Ok(None)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        if let Err(error) = self.signal(libc::SIGKILL) {
            eprintln!("Orbit terminal cleanup failed: {error}");
        }
        if self.exit.is_none()
            && let Err(error) = self.child.wait()
        {
            eprintln!("Orbit could not reap a terminal child: {error}");
        }
    }
}

pub fn geometry(rows: u16, cols: u16) -> PtySize {
    PtySize {
        rows: rows.clamp(2, 200),
        cols: cols.clamp(4, 400),
        pixel_width: 0,
        pixel_height: 0,
    }
}

#[derive(Default)]
pub struct Terminals {
    pub live: HashMap<String, Terminal>,
    pub history: HashMap<String, Screen>,
}

#[cfg(test)]
mod tests {
    use super::program_activity;

    #[test]
    fn activity_frames_require_a_supported_root_provider() {
        let activity = program_activity(b"app=claude-code:state=blocked:kind=permission").unwrap();
        assert_eq!(activity.provider, Some("claude"));
        assert_eq!(activity.state, Some("waiting"));
        assert!(program_activity(b"app=codex:state=working:id=child").is_none());
        assert!(program_activity(b"app=unknown:state=done").is_none());
        assert_eq!(program_activity(b"state=clear").unwrap().state, None);
    }
}
