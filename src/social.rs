use crate::{
    capture, cloud,
    draw::scale,
    library, markers,
    player::Player,
    upload::{self, Action as Google, Privacy},
    wide,
};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use rewin_social::*;
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    net::Ipv4Addr,
    os::windows::{io::OwnedHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    ptr::null_mut,
    time::Duration,
};
use windows_sys::Win32::{Foundation::HWND, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

fn root() -> Result<PathBuf> {
    Ok(
        PathBuf::from(env::var_os("LOCALAPPDATA").context("LOCALAPPDATA bulunamadı")?)
            .join("Rewin/social-dev"),
    )
}
// Exercise Rewin's actual account-link path without starting capture or posting a clip.
#[cfg(test)]
#[test]
#[ignore = "Interactive Google consent. Stores a grant for the signed-in Rewin user."]
fn youtube_sign_in() -> Result<()> {
    ensure!(
        env::var("REWIN_INTERACTIVE_LINK").as_deref() == Ok("1"),
        "Interactive login must be explicitly requested."
    );
    let root = root()?;
    ensure!(!upload::connected(&root), "YouTube zaten bağlı.");
    let google = Google::connect();
    let request: Google = serde_json::from_slice(&serde_json::to_vec(&google)?)?;
    let dir = root.clone();
    let worker = std::thread::spawn(move || {
        let query = Query {
            tab: Tab::Mine,
            page: 0,
            op: Op::Read,
            token: String::new(),
        };
        cloud::run(&dir, None, &query, None, Some(request), None).map(|_| ())
    });
    while !worker.is_finished() {
        google.open_browser(&root, null_mut())?;
        std::thread::sleep(Duration::from_millis(200));
    }
    worker
        .join()
        .map_err(|_| anyhow::anyhow!("Oturum işlemi durdu."))??;
    ensure!(
        upload::connected(&root),
        "YouTube bağlantısı doğrulanamadı."
    );
    Ok(())
}
fn connection(link: &str) -> Result<(&str, &str)> {
    let (url, key) = link
        .trim()
        .split_once('#')
        .context("Davet bağlantısı adres ve davet kodu içermeli.")?;
    ensure!(
        key.len() == 32 && key.bytes().all(|c| c.is_ascii_hexdigit()),
        "Davet kodu geçersiz."
    );
    let addr = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .context("http:// veya https:// ile başlayan davet gir.")?;
    ensure!(
        !addr.is_empty()
            && addr
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".:-".contains(&c)),
        "Sunucu adresi geçersiz."
    );
    if url.starts_with("http://") {
        let ip: Ipv4Addr = addr
            .split(':')
            .next()
            .unwrap_or("")
            .parse()
            .context("HTTP için özel ağ IP adresini kullan.")?;
        ensure!(
            ip.is_private() || ip.is_loopback(),
            "İnternet üzerinden HTTPS kullan."
        );
    }
    Ok((url, key))
}

#[derive(Serialize, Deserialize)]
struct Task {
    #[serde(default)]
    google: Option<Google>,
    #[serde(default)]
    youtube: Option<String>,
    #[serde(default)]
    auth: Option<cloud::Auth>,
    query: Query,
    link: String,
    source: Option<PathBuf>,
}
fn execute(root: &Path, mut task: Task) -> Result<Board> {
    let q = &mut task.query;
    if task.link == cloud::NETWORK {
        if let (
            Some(path),
            Op::Publish {
                ms,
                markers: events,
                ..
            },
        ) = (&task.source, &mut q.op)
        {
            *ms = library::duration_ms(path).context("Seçili MP4 okunamadı.")?;
            *events = markers::load(path, *ms)?
                .into_iter()
                .filter(|m| m.kind != markers::Kind::Estimated)
                .map(|m| (m.ms, m.count))
                .collect();
        }
        return cloud::run(
            root,
            task.auth,
            q,
            task.youtube,
            task.google,
            task.source.as_deref(),
        );
    }
    let master = root.join("identity");
    if !master.exists() {
        let tmp = root.join("identity.tmp");
        fs::write(&tmp, secret())?;
        fs::rename(tmp, &master)?;
    }
    q.token = digest(&format!("{}|{}", fs::read_to_string(master)?, task.link));
    let mut bytes: Box<dyn Read> = Box::new(io::empty());
    let mut len = 0;
    if let Some(path) = task.source {
        let Op::Publish {
            preview,
            ms,
            markers: events,
            size,
            ..
        } = &mut q.op
        else {
            bail!("Klip seçilmedi.")
        };
        let file = File::open(&path)?;
        len = file.metadata()?.len();
        ensure!(
            len <= MAX_VIDEO,
            "En fazla 512 MB büyüklüğünde bir klip seç."
        );
        *size = len;
        *ms = library::duration_ms(&path).context("MP4 okunamadı.")?;
        *events = markers::load(&path, *ms)?
            .into_iter()
            .filter(|m| m.kind != markers::Kind::Estimated)
            .map(|m| (m.ms, m.count))
            .collect();
        let rgb = library::frame(&path).context("Klip önizlemesi oluşturulamadı.")?;
        let mut small = Vec::with_capacity(PREVIEW);
        for row in rgb.as_chunks::<{ library::W * 3 }>().0.iter().step_by(2) {
            for px in row.as_chunks::<6>().0 {
                small.extend_from_slice(&px[..3]);
            }
        }
        *preview = STANDARD.encode(small);
        bytes = Box::new(file);
    }
    let dest = root.join("watch.mp4");
    if task.link.is_empty() {
        let (board, video) = Store::open(&root.join("local"))?.apply(q, bytes)?;
        if let Some(video) = video {
            copy_video(video, &dest, board.video_size)?;
        }
        return Ok(board);
    }
    let (url, key) = connection(&task.link)?;
    let head = encode(q)?;
    let length = head.len() as u64 + len;
    let config = ureq::Agent::config_builder()
        .max_redirects(0)
        .proxy(None)
        .timeout_connect(Some(Duration::from_secs(6)))
        .timeout_global(Some(Duration::from_secs(300)))
        .build();
    let agent: ureq::Agent = config.into();
    let mut stream = io::Cursor::new(head).chain(bytes);
    let mut response = agent
        .post(format!("{url}/v1"))
        .header("Content-Length", length.to_string())
        .header("X-Rewin-Invite", key)
        .send(ureq::SendBody::from_reader(&mut stream))
        .context("Sunucuya bağlanılamadı. Adresi ve davet kodunu kontrol et.")?;
    ensure!(response.status() == 200, "Sunucu bağlantıyı reddetti.");
    let mut reader = response.body_mut().as_reader();
    let board: Board = decode(&mut reader, 512 * 1024)?;
    if matches!(q.op, Op::Play(_)) && board.error.is_none() {
        copy_video(reader, &dest, board.video_size)?;
    }
    Ok(board)
}
pub fn worker() -> Result<()> {
    let input: Task = serde_json::from_reader(io::stdin().take(16384))?;
    let root = root()?;
    let output = execute(&root, input).unwrap_or_else(|err| Board {
        error: Some(err.to_string()),
        ..Default::default()
    });
    fs::write(root.join("result.json"), serde_json::to_vec(&output)?)?;
    Ok(())
}

struct Worker {
    child: Child,
    _job: OwnedHandle,
}
impl Worker {
    fn run(task: &Task) -> Result<Self> {
        let mut child = Command::new(env::current_exe()?)
            .arg("--social-worker")
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let job = capture::bind_job(&child)?;
        child
            .stdin
            .take()
            .context("İşlem başlatılamadı.")?
            .write_all(&serde_json::to_vec(task)?)?;
        Ok(Self { child, _job: job })
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// Single-line native edit controls keep IME, selection and clipboard handling in Windows.
pub(crate) struct Input {
    pub(crate) hwnd: HWND,
    x: i32,
    y: i32,
    position: std::cell::Cell<(i32, bool)>,
    font: HFONT,
}
impl Input {
    pub(crate) fn new(
        parent: HWND,
        dpi: i32,
        rect: [i32; 4],
        value: &str,
        limit: usize,
    ) -> Result<Self> {
        let [x, y, w, h] = rect.map(|n| scale(n, dpi));
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                wide(value).as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                x,
                y,
                w,
                h,
                parent,
                null_mut(),
                null_mut(),
                null_mut(),
            );
            ensure!(!hwnd.is_null(), "Metin alanı açılamadı.");
            let font = CreateFontW(
                -scale(16, dpi),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET as _,
                0,
                0,
                CLEARTYPE_QUALITY as _,
                0,
                wide("Segoe UI").as_ptr(),
            );
            SendMessageW(hwnd, WM_SETFONT, font as _, 1);
            SendMessageW(hwnd, 0xc5, limit, 0);
            SendMessageW(hwnd, 0xb1, 0, -1);
            windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(hwnd);
            Ok(Self {
                hwnd,
                font,
                x,
                y,
                position: std::cell::Cell::new((0, true)),
            })
        }
    }
    fn password(parent: HWND, dpi: i32) -> Result<Self> {
        let input = Self::new(parent, dpi, [284, 417, 691, 26], "", 72)?;
        unsafe {
            SendMessageW(input.hwnd, 0xcc, '●' as usize, 0);
        }
        Ok(input)
    }
    pub(crate) fn layout(&self, cut: i32, visible: bool) {
        if self.position.replace((cut, visible)) == (cut, visible) {
            return;
        }
        unsafe {
            SetWindowPos(
                self.hwnd,
                null_mut(),
                self.x - cut,
                self.y,
                0,
                0,
                SWP_NOSIZE
                    | SWP_NOZORDER
                    | SWP_NOACTIVATE
                    | if visible {
                        SWP_SHOWWINDOW
                    } else {
                        SWP_HIDEWINDOW
                    },
            );
        }
    }
    pub(crate) fn raw(&self) -> String {
        let mut buf = [0u16; 512];
        let len = unsafe { GetWindowTextW(self.hwnd, buf.as_mut_ptr(), 512) };
        String::from_utf16_lossy(&buf[..len as usize])
    }
    fn value(&self) -> String {
        self.raw().trim().to_owned()
    }
}
impl Drop for Input {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
            DeleteObject(self.font);
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Act {
    Browse(Tab),
    Page(i32),
    Like(i64),
    Follow(i64),
    Watch(i64),
    Delete(i64),
    Remove(i64),
    Comment,
    Connect,
    Join,
    Register,
    Logout,
    GoogleLink,
    GoogleUnlink,
    Mode(bool),
    Visibility(Privacy),
    ToggleFeed,
    Link,
    Studio,
    Reveal,
    External,
    Publish,
    Return,
    Refresh,
}
#[derive(Default, Copy, Clone, PartialEq)]
pub enum Form {
    #[default]
    None,
    Join,
    Draft,
}
struct Pending {
    google: Option<Google>,
    worker: Worker,
    tab: Tab,
    page: usize,
    op: Op,
    auth: bool,
}
pub struct Social {
    pub automatic: bool,
    pub linked: bool,
    pub privacy: Privacy,
    pub feed: bool,
    root: PathBuf,
    pending: Option<Pending>,
    input: Option<Input>,
    password: Option<Input>,
    url: Option<Input>,
    pub viewer: Option<crate::youtube::Viewer>,
    pub tab: Tab,
    pub page: usize,
    pub board: Board,
    pub images: Vec<Vec<u8>>,
    pub form: Form,
    pub draft: Option<PathBuf>,
    pub message: String,
    pub video_title: String,
    pub loading: String,
    previous: (Tab, usize),
}
impl Drop for Social {
    fn drop(&mut self) {
        self.pending = None;
        let _ = fs::remove_file(self.root.join("result.json"));
        let _ = fs::remove_file(self.root.join(upload::PROGRESS));
        self.clear_video();
    }
}
impl Social {
    pub fn new() -> Result<Self> {
        let root = root()?;
        fs::create_dir_all(&root)?;
        let s = Self {
            linked: upload::connected(&root),
            automatic: false,
            privacy: Privacy::Unlisted,
            feed: true,
            root,
            password: None,
            url: None,
            viewer: None,
            pending: None,
            input: None,
            tab: Tab::All,
            page: 0,
            board: Board::default(),
            images: vec![],
            form: Form::None,
            draft: None,
            message: String::new(),
            video_title: String::new(),
            loading: String::new(),
            previous: (Tab::All, 0),
        };
        s.clear_video();
        Ok(s)
    }
    pub fn label(&self) -> &str {
        if self.board.me.id == 0 {
            "Rewin • İnternet"
        } else {
            &self.board.me.name
        }
    }
    fn login(&mut self, h: HWND, dpi: i32) -> Result<()> {
        let password = Input::password(h, dpi)?;
        self.input = Some(Input::new(h, dpi, [284, 334, 691, 26], "", 22)?);
        self.password = Some(password);
        self.form = Form::Join;
        Ok(())
    }
    pub fn focus_next(&self, focused: HWND) -> bool {
        if let (Some(login), Some(pass)) =
            (&self.input, self.password.as_ref().or(self.url.as_ref()))
        {
            unsafe {
                windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(
                    if focused == login.hwnd {
                        pass.hwnd
                    } else {
                        login.hwnd
                    },
                );
            }
            true
        } else {
            false
        }
    }
    pub fn clear_video(&self) {
        let _ = fs::remove_file(self.root.join("watch.mp4"));
    }
    pub fn layout(&self, cut: i32, visible: bool) {
        for input in [&self.input, &self.password, &self.url]
            .into_iter()
            .flatten()
        {
            input.layout(cut, visible)
        }
    }
    pub fn show_input(&self, visible: bool) {
        if let Some(input) = &self.input {
            unsafe {
                ShowWindow(input.hwnd, if visible { SW_SHOW } else { SW_HIDE });
            }
        }
    }
    pub fn draft(&mut self, h: HWND, dpi: i32, path: PathBuf) -> Result<()> {
        if !self.root.join(cloud::SESSION).is_file() {
            self.draft = Some(path);
            return self.login(h, dpi);
        }
        let file = path.file_stem().unwrap_or_default().to_string_lossy();
        let title = file
            .split(" 20")
            .next()
            .unwrap_or("Klip")
            .chars()
            .take(60)
            .collect::<String>();
        self.draft = Some(path);
        self.compose(h, dpi, &title)
    }
    fn compose(&mut self, h: HWND, dpi: i32, title: &str) -> Result<()> {
        self.automatic = self.draft.is_some();
        self.privacy = Privacy::Unlisted;
        self.feed = true;
        self.input = Some(Input::new(h, dpi, [284, 332, 691, 26], title, 64)?);
        self.url = Some(Input::new(h, dpi, [284, 417, 691, 26], "", 500)?);
        self.form = Form::Draft;
        Ok(())
    }
    pub fn submit(&self) -> Act {
        match self.form {
            Form::Join => Act::Join,
            Form::Draft => Act::Publish,
            _ => Act::Comment,
        }
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn lock_draft(&self, locked: bool) {
        if self.form == Form::Draft {
            for input in [&self.input, &self.url].into_iter().flatten() {
                // EM_SETREADONLY keeps the preview consistent with the submitted metadata.
                unsafe {
                    SendMessageW(input.hwnd, 0x00cf, usize::from(locked), 0);
                }
            }
        }
    }
    fn value(&self) -> Result<String> {
        let s = self.input.as_ref().context("Metin alanı kapalı.")?.value();
        ensure!(!s.is_empty(), "Önce metin gir.");
        Ok(s)
    }
    pub fn act(&mut self, h: HWND, dpi: i32, a: Act) -> Result<()> {
        use Act::*;
        if self.busy() {
            return Ok(());
        }
        self.message.clear();
        let (mut tab, mut page) = (self.tab, self.page);
        let mut auth = None;
        if a == Connect
            || (!matches!(a, Join | Register | Logout) && !self.root.join(cloud::SESSION).is_file())
        {
            return self.login(h, dpi);
        }
        let mut youtube = None;
        let mut google = None;
        let mut source = None;
        let op = match a {
            Mode(automatic) => {
                if self.automatic != automatic {
                    self.url = Some(Input::new(h, dpi, [284, 417, 691, 26], "", 500)?);
                    self.automatic = automatic;
                }
                return Ok(());
            }
            Visibility(privacy) => {
                self.privacy = privacy;
                return Ok(());
            }
            ToggleFeed => {
                self.feed = !self.feed;
                return Ok(());
            }
            GoogleLink | GoogleUnlink => {
                google = Some(if a == GoogleLink {
                    Google::connect()
                } else {
                    Google::Disconnect
                });
                Op::Read
            }
            Link => {
                self.draft = None;
                return self.compose(h, dpi, "");
            }
            Studio => return crate::ui::open(h, Path::new("https://www.youtube.com/upload")),
            Reveal => {
                let path = self.draft.as_ref().context("Klip seçilmedi.")?;
                reveal(path)?;
                return Ok(());
            }
            External => {
                let viewer = self.viewer.as_ref().context("Video bulunamadı.")?;
                return crate::ui::open(
                    h,
                    Path::new(&format!("https://www.youtube.com/watch?v={}", viewer.id)),
                );
            }
            Browse(t) => {
                if matches!(t, Tab::Thread(_) | Tab::User(_))
                    && !matches!(self.tab, Tab::Thread(_) | Tab::User(_))
                {
                    self.previous = (self.tab, self.page);
                }
                tab = t;
                page = 0;
                Op::Read
            }
            Refresh => Op::Read,
            Return => {
                (tab, page) = if self.form == Form::None {
                    self.previous
                } else {
                    (self.tab, self.page)
                };
                self.input = None;
                self.password = None;
                self.form = Form::None;
                self.draft = None;
                Op::Read
            }
            Page(delta) => {
                page = page.saturating_add_signed(delta as isize);
                Op::Read
            }
            Like(id) => Op::Like(id),
            Follow(id) => Op::Follow(id),
            Watch(id) => {
                if let Some(post) = self
                    .board
                    .posts
                    .iter()
                    .find(|p| p.id == id && p.youtube_id.is_some())
                {
                    let viewer = crate::youtube::Viewer::open(h, dpi, &self.root, post)
                        .context("YouTube oynatıcısı için Microsoft Edge WebView2 gerekiyor.")?;
                    self.show_input(false);
                    self.viewer = Some(viewer);
                    return Ok(());
                }
                self.clear_video();
                Op::Play(id)
            }
            Delete(id) => {
                tab = Tab::Mine;
                page = 0;
                Op::Delete(id)
            }
            Remove(id) => {
                page = 0;
                Op::RemoveComment(id)
            }
            Comment => {
                let Tab::Thread(id) = tab else { return Ok(()) };
                page = 0;
                Op::Comment(id, self.value()?)
            }
            Join | Register => {
                let login = self.value()?;
                let password = self.password.as_ref().context("Parolayı gir.")?.raw();
                auth = Some(cloud::Auth::SignIn {
                    login,
                    password,
                    register: a == Register,
                });
                tab = Tab::All;
                page = 0;
                Op::Read
            }
            Logout => {
                auth = Some(cloud::Auth::Logout);
                tab = Tab::All;
                page = 0;
                Op::Read
            }
            Connect => unreachable!(),
            Publish => {
                if self.automatic {
                    ensure!(self.linked, "Önce YouTube hesabını bağla.");
                    self.value()?;
                    google = Some(Google::Upload {
                        description: self.url.as_ref().map(Input::value).unwrap_or_default(),
                        privacy: self.privacy,
                        feed: self.feed && self.privacy != Privacy::Private,
                    });
                } else {
                    youtube = Some(
                        self.url
                            .as_ref()
                            .and_then(|input| crate::youtube::video_id(&input.value()))
                            .context("YouTube video veya Shorts bağlantısını yapıştır.")?,
                    );
                }
                source = self.draft.clone();
                tab = Tab::Mine;
                page = 0;
                Op::Publish {
                    title: self.input.as_ref().map(Input::value).unwrap_or_default(),
                    preview: String::new(),
                    size: 0,
                    ms: 0,
                    markers: vec![],
                }
            }
        };
        let task = Task {
            google,
            youtube,
            query: Query {
                tab,
                page,
                op: op.clone(),
                token: String::new(),
            },
            link: cloud::NETWORK.to_owned(),
            auth,
            source,
        };
        if matches!(task.google, Some(Google::Upload { .. })) {
            let _ = fs::remove_file(self.root.join(upload::PROGRESS));
        }
        let worker = Worker::run(&task)?;
        if matches!(op, Op::Publish { .. }) {
            self.lock_draft(true);
        }
        self.loading = match op {
            _ if matches!(task.google, Some(Google::Connect { .. })) => "Google onayı bekleniyor…",
            _ if matches!(task.google, Some(Google::Upload { .. })) => "YouTube’a yükleniyor…",
            Op::Publish { .. } => "Paylaşılıyor…",
            Op::Play(_) => "Klip indiriliyor…",
            _ => "Yükleniyor…",
        }
        .to_owned();
        self.pending = Some(Pending {
            google: task.google,
            worker,
            tab,
            page,
            op,
            auth: task.auth.is_some(),
        });
        Ok(())
    }
    pub fn poll(&mut self, h: HWND, dpi: i32, player: &mut Option<Player>) -> Result<bool> {
        if let Some(viewer) = &self.viewer {
            if viewer.take_back() {
                self.viewer = None;
                self.show_input(true);
                return Ok(true);
            }
            return Ok(false);
        }
        let Some(p) = &mut self.pending else {
            return Ok(false);
        };
        if let Some(action) = &p.google
            && let Err(e) = action.open_browser(&self.root, h)
        {
            self.pending = None;
            return Err(e);
        }
        let Some(exit) = p.worker.child.try_wait()? else {
            if matches!(p.google, Some(Google::Upload { .. }))
                && let Ok([percent]) = fs::read(self.root.join(upload::PROGRESS)).as_deref()
            {
                let label = if *percent == 100 {
                    "Rewin’de paylaşılıyor…".to_owned()
                } else {
                    format!("Yükleniyor  %{percent}")
                };
                if self.loading != label {
                    self.loading = label;
                    return Ok(true);
                }
            }
            return Ok(false);
        };
        let pending = self.pending.take().unwrap();
        self.lock_draft(false);
        ensure!(exit.success(), "Topluluk işlemi tamamlanamadı.");
        let result = self.root.join("result.json");
        let mut board: Board = serde_json::from_slice(&fs::read(&result)?)?;
        let _ = fs::remove_file(result);
        self.linked = upload::connected(&self.root);
        if let Some(err) = board.error {
            bail!("{err}")
        }
        match pending.google {
            Some(Google::Connect { .. } | Google::Disconnect) => {
                self.message = if self.linked {
                    "YouTube bağlandı."
                } else {
                    "YouTube bağlantısı kaldırıldı."
                }
                .into();
                return Ok(true);
            }
            Some(Google::Upload { feed: false, .. }) => {
                self.form = Form::None;
                self.draft = None;
                self.input = None;
                self.url = None;
                self.act(h, dpi, Act::Browse(Tab::Mine))?;
                self.message =
                    "Video yalnızca YouTube’a yüklendi. Studio’dan kontrol edebilirsin.".into();
                return Ok(true);
            }
            _ => (),
        }
        if let Op::Play(id) = pending.op {
            let post = self
                .board
                .posts
                .iter()
                .find(|p| p.id == id)
                .context("Klip bulunamadı.")?;
            let mut p = Player::open(h, dpi, &self.root.join("watch.mp4"))?;
            p.marks = post
                .markers
                .iter()
                .filter(|(ms, n)| *ms < p.duration && (1..=64).contains(n))
                .map(|&(ms, count)| markers::Marker {
                    ms,
                    count,
                    kind: markers::Kind::Manual,
                })
                .collect();
            self.video_title = format!("{}    •    @{}", post.title, post.name);
            self.show_input(false);
            *player = Some(p);
            return Ok(true);
        }
        self.password = None;
        self.url = None;
        if pending.auth {
            self.previous = (Tab::All, 0);
            self.input = None;
            if board.me.id == 0 {
                self.board = Board::default();
                self.images.clear();
                self.draft = None;
                self.tab = Tab::All;
                self.page = 0;
                self.login(h, dpi)?;
                self.message = "Oturum kapatıldı.".into();
                return Ok(true);
            }
            if let Some(path) = self.draft.take() {
                self.board = board;
                self.draft(h, dpi, path)?;
                return Ok(true);
            }
        }
        let mut images = vec![];
        for post in &mut board.posts {
            let image = STANDARD.decode(std::mem::take(&mut post.preview))?;
            ensure!(
                image.len() == PREVIEW || (post.youtube_id.is_some() && image.is_empty()),
                "Kapak geçersiz."
            );
            images.push(image);
        }
        if matches!(pending.tab, Tab::Thread(_)) {
            if self.tab != pending.tab
                || self.form != Form::None
                || self.input.is_none()
                || matches!(pending.op, Op::Comment(..))
            {
                self.input = Some(Input::new(h, dpi, [254, 618, 617, 26], "", 120)?);
            }
        } else {
            self.input = None;
        }
        self.board = board;
        self.images = images;
        self.tab = pending.tab;
        self.page = pending.page;
        self.form = Form::None;
        self.draft = None;
        self.message = match pending.op {
            Op::Read if !self.message.is_empty() => return Ok(true),
            Op::Publish { .. } if pending.google.is_some() => {
                "Klip paylaşıldı. YouTube videoyu işlerken oynatma ve HD kalitesi gecikebilir."
            }
            Op::Publish { .. } => "Klip paylaşıldı.",
            Op::Delete(_) => "Paylaşım Rewin'den kaldırıldı. Kaynak video korunuyor.",
            Op::Rename(_) => "Profil güncellendi.",
            _ => "",
        }
        .to_owned();
        Ok(true)
    }
}

pub(crate) fn reveal(path: &Path) -> Result<()> {
    ensure!(path.is_file(), "Dosya bulunamadı.");
    let explorer = PathBuf::from(env::var_os("WINDIR").context("Windows yolu bulunamadı")?)
        .join("explorer.exe");
    Command::new(explorer).arg("/select,").arg(path).spawn()?;
    Ok(())
}
