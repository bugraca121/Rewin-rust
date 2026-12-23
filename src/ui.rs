use super::{
    app::App,
    draw::{self, Action, Action::*, Hit, Menu, Page, Panel, scale},
    wide,
};
use anyhow::{Context, Result, bail, ensure};
use std::{
    cell::RefCell,
    mem::size_of,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{
        Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*,
        WindowsAndMessaging::*,
    },
};

const RECORD_KEY: u32 = VK_F10 as u32;
const RECORD_MOD: u32 = MOD_CONTROL;
const TRAY: u32 = WM_APP + 1;
const EXIT: u32 = WM_APP + 3;
const SHOW: u32 = WM_APP + 2;
struct View {
    model: App,
    icon: HICON,
    panel: Panel,
    hover: Option<Action>,
    hits: Vec<Hit>,
    dpi: i32,
    tooltip: String,
    taskbar: u32,
}
thread_local! {static VIEW:RefCell<Option<View>>=const{RefCell::new(None)};}
fn with_view<T>(f: impl FnOnce(&mut View) -> T) -> Option<T> {
    VIEW.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f))
}
fn write_text(dst: &mut [u16], text: &str) {
    for (i, ch) in text.encode_utf16().take(dst.len() - 1).enumerate() {
        dst[i] = ch;
    }
}
fn tray(h: HWND, icon: HICON, action: u32, tip: &str, balloon: &str) {
    let mut n = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        hWnd: h,
        uID: 1,
        uFlags: NIF_TIP | NIF_ICON | NIF_MESSAGE,
        uCallbackMessage: TRAY,
        hIcon: icon,
        ..Default::default()
    };
    write_text(&mut n.szTip, tip);
    if !balloon.is_empty() {
        n.uFlags |= NIF_INFO;
        n.dwInfoFlags = NIIF_NOSOUND;
        write_text(&mut n.szInfoTitle, "Rewin");
        write_text(&mut n.szInfo, balloon);
    }
    unsafe {
        Shell_NotifyIconW(action, &n);
    }
}
pub(crate) fn open(h: HWND, p: &Path) -> Result<()> {
    let path = wide(&p.to_string_lossy());
    ensure!(
        unsafe { ShellExecuteW(h, null(), path.as_ptr(), null(), null(), SW_SHOWNORMAL) } as isize
            > 32,
        "Dosya açılamadı"
    );
    Ok(())
}
fn choose(h: HWND) -> Option<PathBuf> {
    let mut path = [0u16; 2048];
    let filter = wide("Oyun uygulaması (*.exe)\0*.exe\0");
    let title = wide("Oyun ekle veya çıkar");
    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        hwndOwner: h,
        lpstrFilter: filter.as_ptr(),
        lpstrTitle: title.as_ptr(),
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as _,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &path[..path.iter().position(|c| *c == 0)?],
    )))
}

const SECONDS: &[usize] = &[5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240, 300];
fn key_name(key: u32, mods: u32) -> String {
    let mut name = String::new();
    for (flag, label) in [
        (MOD_CONTROL, "Ctrl + "),
        (MOD_ALT, "Alt + "),
        (MOD_SHIFT, "Shift + "),
    ] {
        if mods & flag != 0 {
            name.push_str(label);
        }
    }
    let mut buf = [0u16; 64];
    let scan = unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_VSC_EX) };
    let ext = if scan & 0xff00 != 0 { 1 << 24 } else { 0 };
    let len = unsafe { GetKeyNameTextW((((scan & 255) << 16) | ext) as i32, buf.as_mut_ptr(), 64) };
    if len > 0 {
        name.push_str(&String::from_utf16_lossy(&buf[..len as usize]));
    } else {
        name.push_str(&format!("VK {key}"));
    }
    name
}
fn bind(h: HWND, k: u32, m: u32) -> bool {
    unsafe { RegisterHotKey(h, 1, m | MOD_NOREPEAT, k) != 0 }
}
fn choices(action: Action, s: &crate::app::Settings) -> Menu {
    use crate::app::{BITRATES, FRAME_RATES, HEIGHTS};
    let lang = s.lang;
    let t = |k: &str| crate::i18n::t(lang, k).to_owned();
    let (choices, current, y) = match action {
        Fps => (
            FRAME_RATES.iter().map(|f| format!("{f} FPS")).collect(),
            FRAME_RATES.iter().position(|f| *f == s.fps),
            523,
        ),
        Rate => (
            BITRATES.iter().map(|r| format!("{r} Mbps")).collect(),
            BITRATES.iter().position(|r| *r == s.rate),
            587,
        ),
        Resolution => (
            HEIGHTS
                .iter()
                .map(|h| crate::i18n::resolution_label(lang, *h, true))
                .collect(),
            HEIGHTS.iter().position(|v| *v == s.height),
            459,
        ),
        LowPresetMenu => (
            crate::app::LowPreset::ALL
                .iter()
                .map(|p| p.label().to_owned())
                .collect(),
            crate::app::LowPreset::ALL
                .iter()
                .position(|p| *p == s.low_preset),
            459,
        ),
        LangMenu => (
            crate::i18n::Lang::ALL
                .iter()
                .map(|l| l.name().to_owned())
                .collect(),
            crate::i18n::Lang::ALL.iter().position(|l| *l == lang),
            92,
        ),
        Duration => (
            SECONDS
                .iter()
                .map(|n| crate::i18n::seconds(lang, *n))
                .chain(Some(t("Özel süre gir…")))
                .collect(),
            Some(
                SECONDS
                    .iter()
                    .position(|v| *v == s.seconds)
                    .unwrap_or(SECONDS.len()),
            ),
            319,
        ),
        Monitor => (
            (1..=unsafe { GetSystemMetrics(SM_CMONITORS) }.max(1))
                .map(|n| crate::i18n::monitor(lang, n as u32))
                .collect(),
            Some(s.display as usize),
            395,
        ),
        Source(i) => {
            let mut options = vec![t("Kapalı"), t("Windows varsayılanı")];
            options.extend(crate::audio::devices(i == 2));
            let current = match &s.sources[i] {
                None => Some(0),
                Some(n) if n.is_empty() => Some(1),
                Some(n) => options.iter().position(|v| v == n),
            };
            (options, current, 228 + i as i32 * 157)
        }
        _ => unreachable!(),
    };
    Menu {
        action,
        x: if matches!(action, Source(_)) {
            262
        } else {
            749
        },
        file: None,
        current,
        choices,
        offset: 0,
        y,
    }
}
impl View {
    fn background(&mut self) {
        self.panel.search = None;
        self.panel.player = None;
        self.panel.social = None;
        if self.panel.page == Page::Social {
            self.panel.page = Page::Library;
        }
        self.panel.library.clear_previews();
        self.panel.library.target = self.panel.library.scroll;
        self.panel.listen = false;
        self.panel.numeric = None;
        self.panel.menu = None;
        self.hits = Vec::new();
        self.hover = None;
    }
    fn hit(&self, lp: isize) -> Option<Action> {
        let x = (lp as i16 as i32) * 96 / self.dpi + self.panel.cut;
        let y = ((lp >> 16) as i16 as i32) * 96 / self.dpi;
        self.hits
            .iter()
            .rev()
            .find(|z| z.contains(x, y))
            .map(|z| z.1)
    }

    fn key(&mut self, h: HWND, k: u32) -> Result<()> {
        let p = &mut self.panel;
        if k == VK_ESCAPE as u32 {
            p.numeric = None;
            p.listen = false;
            p.menu = None;
            return Ok(());
        }
        if let Some(text) = &mut p.numeric {
            match k {
                48..=57 | 96..=105 if text.len() < 3 => {
                    text.push((if k >= 96 { k - 48 } else { k }) as u8 as char)
                }
                8 => {
                    text.pop();
                }
                13 => {
                    let n = text.parse::<usize>().unwrap_or_default();
                    ensure!(
                        (1..=300).contains(&n),
                        "{}",
                        crate::i18n::t(
                            self.model.settings.lang,
                            "1 ile 300 arasında bir süre gir."
                        )
                    );
                    p.numeric = None;
                    self.model.settings.seconds = n;
                    self.model.configure(false)?;
                }
                _ => {}
            }
        } else if p.listen {
            if matches!(k,16..=18|91..=92|160..=165) {
                return Ok(());
            }
            let mut mods = 0;
            for (vk, flag) in [
                (VK_SHIFT, MOD_SHIFT),
                (VK_CONTROL, MOD_CONTROL),
                (VK_MENU, MOD_ALT),
            ] {
                if unsafe { GetKeyState(vk as i32) } < 0 {
                    mods |= flag;
                }
            }
            let s = &mut self.model.settings;
            p.listen = false;
            if s.key == k && s.modifiers == mods {
                return Ok(());
            }
            unsafe {
                UnregisterHotKey(h, 1);
            }
            if !bind(h, k, mods) {
                bind(h, s.key, s.modifiers);
                bail!(
                    "{}",
                    crate::i18n::t(s.lang, "Bu kısayol kullanımda. Başka bir tuş seç.")
                );
            }
            s.key = k;
            s.modifiers = mods;
            p.shortcut = key_name(k, mods);
            let msg = crate::i18n::new_hotkey(s.lang, &p.shortcut);
            self.model.save()?;
            self.model.tell(msg, false);
        }
        Ok(())
    }
    fn act(&mut self, h: HWND, a: Action, exe: Option<&Path>) -> Result<()> {
        let m = &mut self.model;
        let p = &mut self.panel;
        if !matches!(a, Pick(_) | Scroll(_)) {
            p.menu = None;
            p.listen = false;
            p.numeric = None;
        }
        if !matches!(a, Search | Clip | Record) {
            p.search = None;
        }
        let lib = &mut p.library;
        let mut restart = false;
        match a {
            Collapse => {
                p.collapsed = !p.collapsed;
                self.hover = None;
                return Ok(());
            }
            Search => {
                p.search = Some(crate::social::Input::new(
                    h,
                    self.dpi,
                    [574, 178, 109, 24],
                    &lib.query,
                    80,
                )?);
                return Ok(());
            }
            ClearSearch => {
                lib.query.clear();
                lib.reset(&m.recent);
                return Ok(());
            }
            Wheel(d) => {
                lib.target = lib.target.saturating_add(d).clamp(0, lib.max_scroll());
                return Ok(());
            }
            Retry(idx) => {
                if let Some(f) = m.recent.get(idx) {
                    lib.images.retain(|im| im.path != f.path)
                }
                return Ok(());
            }
            Quality | Account | GameFilter | Sort | Card(_) => {
                let mut menu = Menu {
                    action: a,
                    choices: vec![],
                    current: None,
                    offset: 0,
                    x: 240,
                    y: 20,
                    file: None,
                };
                match a {
                    Quality => {
                        let s = &m.settings;
                        let lang = s.lang;
                        if s.profile == crate::app::Profile::LowGpu {
                            menu.choices = crate::app::LowPreset::ALL
                                .iter()
                                .map(|p| p.label().to_owned())
                                .chain(Some(crate::i18n::t(lang, "Standart moda geç").to_owned()))
                                .collect();
                            menu.current = crate::app::LowPreset::ALL
                                .iter()
                                .position(|p| *p == s.low_preset);
                        } else {
                            let resolution = crate::i18n::resolution_label(lang, s.height, false);
                            menu.choices =
                                crate::i18n::quality_menu_items(lang, &resolution, s.fps, s.rate);
                        }
                    }
                    Account => {
                        let lang = m.settings.lang;
                        menu.x = 778;
                        menu.y = 90;
                        menu.choices = vec![
                            crate::i18n::t(lang, "Profilim").into(),
                            crate::i18n::t(lang, "Çıkış yap").into(),
                        ]
                    }
                    GameFilter => {
                        let lang = m.settings.lang;
                        menu.x = 723;
                        menu.y = 172;
                        menu.choices
                            .push(crate::i18n::t(lang, "Tüm oyunlar").into());
                        menu.choices
                            .extend(lib.games.iter().map(|g| crate::i18n::t(lang, g).to_owned()));
                        menu.current = Some(
                            lib.game
                                .as_ref()
                                .and_then(|g| lib.games.iter().position(|v| v == g))
                                .map_or(0, |i| i + 1),
                        );
                    }
                    Sort => {
                        let lang = m.settings.lang;
                        menu.x = 869;
                        menu.y = 172;
                        menu.choices = crate::library::SORTS
                            .iter()
                            .map(|s| crate::i18n::t(lang, s).to_string())
                            .collect();
                        menu.current = Some(lib.sort)
                    }
                    Card(idx) => {
                        let lang = m.settings.lang;
                        let Some(pos) = lib.visible().position(|i| i == idx) else {
                            return Ok(());
                        };
                        menu.x = 290 + (pos % 3) as i32 * 267;
                        menu.y = 226 + (pos / 3) as i32 * 223 - lib.scroll % 223;
                        menu.file = Some(m.recent[idx].path.clone());
                        menu.choices = vec![
                            crate::i18n::t(lang, "Paylaş").into(),
                            crate::i18n::t(lang, "Klasörde göster").into(),
                        ];
                    }
                    _ => unreachable!(),
                }
                p.menu = Some(menu);
                return Ok(());
            }
            Nav(page) => {
                if page == Page::Social {
                    if p.social.is_none() {
                        p.social = Some(Box::new(crate::social::Social::new()?));
                    }
                    p.page = page;
                    lib.clear_previews();
                    return p.social.as_mut().unwrap().act(
                        h,
                        self.dpi,
                        crate::social::Act::Browse(rewin_social::Tab::All),
                    );
                }
                p.social = None;
                p.page = page;
                if page == Page::Library {
                    m.refresh();
                    lib.update(&m.recent);
                }
                return Ok(());
            }
            Record => return m.toggle_record(),
            Clip => return m.request(m.settings.seconds),
            Share => {
                let Some(video) = p.player.as_ref() else {
                    return Ok(());
                };
                if p.social.is_none() {
                    let mut s = Box::new(crate::social::Social::new()?);
                    s.draft(h, self.dpi, video.path.clone())?;
                    p.player = None;
                    p.social = Some(s);
                    p.page = Page::Social;
                }
                return Ok(());
            }
            Social(action) => {
                if let Some(s) = &mut p.social {
                    if action == crate::social::Act::Return
                        && matches!(
                            s.form,
                            crate::social::Form::Draft | crate::social::Form::Join
                        )
                    {
                        p.social = None;
                        p.page = Page::Library;
                        lib.update(&m.recent);
                        return Ok(());
                    }
                    return s.act(h, self.dpi, action);
                }
                return Ok(());
            }
            Open => {
                std::fs::create_dir_all(&m.settings.folder)?;
                return open(h, &m.settings.folder);
            }
            Recent(i) => {
                if let Some(f) = m.recent.get(i) {
                    p.player = Some(
                        crate::player::Player::open(h, self.dpi, &f.path)
                            .context("Rewin videoyu açamadı")?,
                    );
                    lib.clear_previews();
                    m.message = None;
                }
                return Ok(());
            }
            Back => {
                p.player = None;
                if let Some(s) = &mut p.social {
                    s.viewer = None;
                    s.clear_video();
                    s.show_input(true);
                }
                lib.update(&m.recent);
                return Ok(());
            }
            Play | Mute | Skip(_) | Seek | Jump(_) | NewMark | RemoveMark(_) | MarkPage(_) => {
                let Some(player) = &mut p.player else {
                    return Ok(());
                };
                use crate::player::{LEFT, LIST_ROWS, SPAN};
                match a {
                    Play => player.toggle()?,
                    Mute => player.mute()?,
                    Skip(sec) => {
                        player.seek(player.position.saturating_add_signed(sec as i64 * 1000))?
                    }
                    Seek => player.seek(
                        (p.pointer - LEFT).clamp(0, SPAN) as u64 * player.duration / SPAN as u64,
                    )?,
                    Jump(i) => player.jump(i)?,
                    NewMark => player.change_mark(None)?,
                    RemoveMark(i) => player.change_mark(Some(i))?,
                    MarkPage(d) => {
                        player.offset = player
                            .offset
                            .saturating_add_signed(d as isize * LIST_ROWS as isize)
                            .min(player.marks.len().saturating_sub(1) / LIST_ROWS * LIST_ROWS)
                    }
                    _ => {}
                }
                return Ok(());
            }
            Filter(_) | Refresh => {
                match a {
                    Filter(i) => {
                        lib.filter = i;
                        lib.scroll = 0;
                        lib.target = 0;
                    }
                    Refresh => {
                        m.refresh();
                        lib.images.clear();
                    }
                    _ => {}
                }
                lib.update(&m.recent);
                return Ok(());
            }
            Hotkey => {
                p.listen = true;
                return Ok(());
            }
            Desktop => {
                ensure!(
                    m.elapsed().is_none(),
                    "{}",
                    crate::i18n::t(m.settings.lang, "Önce tam kaydı bitir.")
                );
                m.settings.desktop = !m.settings.desktop;
                restart = !m.settings.desktop;
            }
            ExitClip => m.settings.exit_clip = !m.settings.exit_clip,
            Cs => return m.cs_toggle(),
            Extra => {
                if let Some(path) = exe {
                    m.extra_game(path)
                }
            }
            ProfileMode(profile) => {
                ensure!(
                    m.elapsed().is_none(),
                    "{}",
                    crate::i18n::t(
                        m.settings.lang,
                        "Profili değiştirmek için önce tam kaydı bitir."
                    )
                );
                if m.settings.profile == profile {
                    return Ok(());
                }
                m.settings.profile = profile;
                restart = true;
            }
            EnableLowGpu => {
                ensure!(
                    m.elapsed().is_none(),
                    "{}",
                    crate::i18n::t(
                        m.settings.lang,
                        "Profili değiştirmek için önce tam kaydı bitir."
                    )
                );
                m.settings.profile = crate::app::Profile::LowGpu;
                restart = true;
            }
            DismissLowGpuHint => return m.dismiss_low_gpu_hint(),
            Fps | Rate | Duration | Resolution | LowPresetMenu | LangMenu | Monitor | Source(_) => {
                ensure!(
                    m.elapsed().is_none() || matches!(a, Duration | LangMenu),
                    "{}",
                    crate::i18n::t(
                        m.settings.lang,
                        "Görüntü ve ses aygıtlarını değiştirmek için tam kaydı bitir."
                    )
                );
                p.menu = Some(choices(a, &m.settings));
                return Ok(());
            }
            Scroll(d) => {
                if let Some(menu) = &mut p.menu {
                    menu.offset = (menu.offset as i32 + 14 * d)
                        .clamp(0, menu.choices.len().saturating_sub(14) as i32)
                        as usize;
                }
                return Ok(());
            }
            Pick(i) => {
                let Some(menu) = p.menu.take() else {
                    return Ok(());
                };
                if menu.current == Some(i) && !(menu.action == Duration && i == SECONDS.len()) {
                    return Ok(());
                }
                if i >= menu.choices.len() {
                    return Ok(());
                }
                match menu.action {
                    Quality => {
                        ensure!(
                            m.elapsed().is_none(),
                            "{}",
                            crate::i18n::t(
                                m.settings.lang,
                                "Görüntü ayarlarını değiştirmek için tam kaydı bitir."
                            )
                        );
                        if m.settings.profile == crate::app::Profile::LowGpu {
                            if i < crate::app::LowPreset::ALL.len() {
                                m.settings.low_preset = crate::app::LowPreset::ALL[i];
                            } else {
                                m.settings.profile = crate::app::Profile::Standard;
                            }
                            return m.configure(true);
                        }
                        if i == 3 {
                            m.settings.profile = crate::app::Profile::LowGpu;
                            return m.configure(true);
                        }
                        let mut sub = choices([Resolution, Fps, Rate][i], &m.settings);
                        sub.x = 240;
                        sub.y = 20;
                        p.menu = Some(sub);
                        return Ok(());
                    }
                    Account => {
                        use crate::social::Act;
                        if let Some(s) = &mut p.social {
                            return s.act(
                                h,
                                self.dpi,
                                if i == 0 {
                                    Act::Browse(rewin_social::Tab::Mine)
                                } else {
                                    Act::Logout
                                },
                            );
                        }
                        return Ok(());
                    }
                    GameFilter | Sort => {
                        if menu.action == Sort {
                            lib.sort = i
                        } else {
                            lib.game = (i > 0).then(|| lib.games[i - 1].clone())
                        }
                        lib.reset(&m.recent);
                        return Ok(());
                    }
                    LangMenu => {
                        m.settings.lang = crate::i18n::Lang::ALL[i];
                        return m.save();
                    }
                    Card(_) => {
                        let path = menu.file.context("Video bulunamadı.")?;
                        ensure!(path.is_file(), "Video artık bu klasörde değil.");
                        if i == 1 {
                            return crate::social::reveal(&path);
                        }
                        let mut s = Box::new(crate::social::Social::new()?);
                        s.draft(h, self.dpi, path)?;
                        lib.clear_previews();
                        p.social = Some(s);
                        p.page = Page::Social;
                        return Ok(());
                    }
                    _ => (),
                }
                restart = menu.action != Duration;
                ensure!(
                    !restart || m.elapsed().is_none(),
                    "{}",
                    crate::i18n::t(m.settings.lang, "Önce tam kaydı bitir.")
                );
                let s = &mut m.settings;
                match menu.action {
                    Fps => s.fps = crate::app::FRAME_RATES[i],
                    Rate => s.rate = crate::app::BITRATES[i],
                    Resolution => s.height = crate::app::HEIGHTS[i],
                    LowPresetMenu => s.low_preset = crate::app::LowPreset::ALL[i],
                    Monitor => s.display = i as u32,
                    Duration => {
                        if i == SECONDS.len() {
                            p.numeric = Some(String::new());
                            return Ok(());
                        } else {
                            s.seconds = SECONDS[i];
                        }
                    }
                    Source(k) => {
                        let name = match i {
                            0 => None,
                            1 => Some(String::new()),
                            _ => Some(menu.choices[i].clone()),
                        };
                        if k < 2 && name.is_some() {
                            ensure!(
                                s.sources[1 - k] != name,
                                "{}",
                                crate::i18n::t(s.lang, "Bu çıkış zaten seçili.")
                            );
                        }
                        s.sources[k] = name;
                    }
                    _ => return Ok(()),
                }
            }
            MicNoise(mode) => m.settings.mic_noise = mode,
            Gain(i, d) => {
                m.settings.gains[i] = (m.settings.gains[i] as i32 + d).clamp(0, 200) as u32
            }
            _ => return Ok(()),
        }
        m.configure(restart)
    }
    fn sync_tray(&mut self, h: HWND) {
        let m = &mut self.model;
        let lang = m.settings.lang;
        let tip = format!(
            "Rewin  •  {}{}",
            m.title(),
            if m.elapsed().is_some() {
                format!("  •  {}", crate::i18n::t(lang, "Kayıtta"))
            } else if m.cap.is_some() {
                format!("  •  {}", crate::i18n::t(lang, "Tampon açık"))
            } else {
                String::new()
            }
        );
        if self.tooltip != tip || m.notice {
            let balloon = if m.notice && unsafe { IsWindowVisible(h) } == 0 {
                m.message.as_ref().map_or("", |(s, _, _)| {
                    if s == "Klip hazırlanıyor…" || s == "Kayıt tamamlanıyor…" {
                        ""
                    } else {
                        s.as_str()
                    }
                })
            } else {
                ""
            };
            self.tooltip = tip;
            tray(h, self.icon, NIM_MODIFY, &self.tooltip, balloon);
            m.notice = false;
        }
    }
}
fn sync_timer(h: HWND) {
    unsafe {
        let interval = with_view(|v| {
            let hidden = IsWindowVisible(h) == 0 || IsIconic(h) != 0;
            if hidden && v.model.settings.profile == crate::app::Profile::LowGpu {
                1000
            } else {
                250
            }
        })
        .unwrap_or(250);
        SetTimer(h, 1, interval, None);
    }
}
// Keep the right edge fixed while the sidebar slides. Playback owns the full canvas.
fn animate(h: HWND, step: bool) {
    unsafe {
        let Some((size, moving)) = with_view(|v| {
            let p = &mut v.panel;
            let low = v.model.settings.profile == crate::app::Profile::LowGpu;
            let target = p.target_cut();
            let old = p.cut;
            if p.full() {
                p.cut = 0
            } else if low {
                p.cut = target;
                if p.page == Page::Library && p.library.moving() {
                    p.library.scroll = p.library.target;
                    p.library.advance(&v.model.recent);
                    v.hover = None;
                }
            } else if step {
                p.cut += (target - old).clamp(-18, 18);
                if p.page == Page::Library && p.library.moving() {
                    p.library.advance(&v.model.recent);
                    v.hover = None;
                }
            }
            let size = (p.cut != old).then(|| {
                (
                    scale(draw::WIDTH, v.dpi) - scale(p.cut, v.dpi),
                    scale(draw::HEIGHT, v.dpi),
                )
            });
            (
                size,
                !low && (p.cut != target
                    || (!p.full() && p.page == Page::Library && p.library.moving())),
            )
        }) else {
            return;
        };
        if let Some((width, height)) = size {
            let mut rect = RECT::default();
            GetWindowRect(h, &mut rect);
            SetWindowPos(
                h,
                null_mut(),
                (rect.right - width).max(GetSystemMetrics(SM_XVIRTUALSCREEN)),
                rect.top,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        if moving && !step {
            SetTimer(h, 2, 16, None);
        }
        if !moving {
            KillTimer(h, 2);
        }
        if step || size.is_some() {
            InvalidateRect(h, null(), 0);
        }
    }
}
fn invoke(h: HWND, a: Action) {
    unsafe {
        match a {
            Quit => {
                PostMessageW(h, EXIT, 0, 0);
                return;
            }
            Minimize => {
                with_view(View::background);
                ShowWindow(h, SW_MINIMIZE);
                sync_timer(h);
                return;
            }
            Hide => {
                with_view(View::background);
                ShowWindow(h, SW_HIDE);
                sync_timer(h);
                return;
            }
            Social(crate::social::Act::Delete(_)) => {
                let lang = with_view(|v| v.model.settings.lang).unwrap_or_default();
                if MessageBoxW(
                    h,
                    wide(crate::i18n::t(
                        lang,
                        "Paylaşım ve yorumları Rewin'den kaldırılsın mı? YouTube'daki video ve bilgisayarındaki klip korunur.",
                    ))
                    .as_ptr(),
                    wide(crate::i18n::t(lang, "Rewin • Topluluk")).as_ptr(),
                    MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                ) != IDYES
                {
                    return;
                }
            }
            Cs => {
                let (enabled, lang) =
                    with_view(|v| (v.model.cs_enabled, v.model.settings.lang)).unwrap_or_default();
                let msg = crate::i18n::t(
                    lang,
                    if enabled {
                        "Rewin'in CS2 bağlantı dosyası kaldırılsın mı?"
                    } else {
                        "CS2 ayar klasörüne gamestate_integration_rewin.cfg eklensin mi?\n\nCS2 maç istatistiklerini bu bilgisayardaki Rewin'e iletir. Otomatik klipler için oyun algılama açık olmalı."
                    },
                );
                if MessageBoxW(
                    h,
                    wide(msg).as_ptr(),
                    wide(crate::i18n::t(lang, "Rewin • CS2")).as_ptr(),
                    MB_YESNO | MB_ICONINFORMATION,
                ) != IDYES
                {
                    return;
                }
            }
            _ => {}
        }
        let path = if a == Extra { choose(h) } else { None };
        with_view(|v| {
            if let Err(e) = v.act(h, a, path.as_deref()) {
                if let Some(s) = &mut v.panel.social {
                    s.message = e.to_string();
                } else {
                    v.model.tell(format!("{e:#}"), true);
                }
            }
            v.sync_tray(h);
        });
        animate(h, false);
        InvalidateRect(h, null(), 0);
    }
}
fn show(h: HWND) {
    unsafe {
        ShowWindow(h, SW_RESTORE);
        ShowWindow(h, SW_SHOW);
        SetForegroundWindow(h);
        sync_timer(h);
        animate(h, false);
        InvalidateRect(h, null(), 0);
    }
}
fn menu(h: HWND) {
    unsafe {
        let popup = CreatePopupMenu();

        let (clip, recording, record_key, lang) = with_view(|v| {
            let lang = v.model.settings.lang;
            (
                format!(
                    "{}\t{}",
                    crate::i18n::last_seconds(lang, v.model.settings.seconds),
                    v.panel.shortcut
                ),
                v.model.elapsed().is_some(),
                v.panel.record_key.clone(),
                lang,
            )
        })
        .unwrap_or_default();
        let record = format!(
            "{}\t{}",
            crate::i18n::t(
                lang,
                if recording {
                    "Kaydı bitir"
                } else {
                    "Tam kayıt"
                }
            ),
            record_key
        );
        for (id, label) in [
            (1, crate::i18n::t(lang, "Rewin'i aç")),
            (2, clip.as_str()),
            (4, record.as_str()),
            (6, crate::i18n::t(lang, "Klasörü aç")),
            (7, crate::i18n::t(lang, "Rewin'den çık")),
        ] {
            if id == 2 || id == 7 {
                AppendMenuW(popup, MF_SEPARATOR, 0, null());
            }
            AppendMenuW(popup, MF_STRING, id, wide(label).as_ptr());
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(h);
        let id = TrackPopupMenu(
            popup,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            h,
            null(),
        );
        DestroyMenu(popup);
        match id {
            1 => show(h),
            2 => invoke(h, Clip),
            4 => invoke(h, Record),
            6 => invoke(h, Open),
            7 => invoke(h, Quit),
            _ => {}
        }
        PostMessageW(h, WM_NULL, 0, 0);
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_SIZE if w == SIZE_MINIMIZED as usize => {
                with_view(View::background);
                sync_timer(h);
            }
            WM_SHOWWINDOW if w != 0 => {
                sync_timer(h);
                with_view(|v| {
                    if v.panel.page == Page::Library {
                        v.panel.library.update(&v.model.recent);
                    }
                });
            }
            WM_SIZE if w == SIZE_RESTORED as usize => {
                sync_timer(h);
                with_view(|v| {
                    if v.panel.page == Page::Library && v.hits.is_empty() {
                        v.panel.library.update(&v.model.recent);
                    }
                });
                InvalidateRect(h, null(), 0);
            }
            WM_CTLCOLOREDIT => {
                SetTextColor(w as _, 0xfaf6f6);
                SetBkColor(w as _, 0x332b28);
                SetDCBrushColor(w as _, 0x332b28);
                return GetStockObject(DC_BRUSH) as LRESULT;
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                with_view(|v| {
                    let p = &v.panel;
                    let cut = scale(p.cut, v.dpi);
                    if let Some(input) = &p.search {
                        input.layout(cut, !p.full());
                    }
                    if let Some(feed) = &p.social {
                        feed.layout(cut, !p.full() && p.menu.is_none());
                    }
                    v.hits = draw::paint(dc, &v.model, p, v.hover, v.dpi, v.icon)
                });
                EndPaint(h, &ps);
            }
            WM_ERASEBKGND => return 1,
            WM_MOUSEMOVE => {
                with_view(|v| {
                    if v.hover.is_none() {
                        let mut track = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: h,
                            dwHoverTime: 0,
                        };
                        TrackMouseEvent(&mut track);
                    }
                    let hover = v.hit(l);
                    v.panel.pointer = (l as i16 as i32) * 96 / v.dpi;
                    if v.hover != hover || hover == Some(Seek) {
                        v.hover = hover;
                        InvalidateRect(h, null(), 0);
                    }
                    SetCursor(LoadCursorW(
                        null_mut(),
                        if matches!(hover, Some(Info | Estimate(_))) {
                            IDC_HELP
                        } else if hover.is_some() {
                            IDC_HAND
                        } else {
                            IDC_ARROW
                        },
                    ));
                });
            }
            0x02a3 => {
                // WM_MOUSELEAVE
                with_view(|v| v.hover = None);
                InvalidateRect(h, null(), 0);
            }
            WM_LBUTTONDOWN => {
                let hit = with_view(|v| {
                    v.panel.pointer = (l as i16 as i32) * 96 / v.dpi;
                    let a = v.hit(l).map(|a| {
                        if a == ScrollTrack {
                            let lib = &v.panel.library;
                            let max = lib.max_scroll();
                            let thumb = (432 * 432 / (432 + max)).clamp(22, 431);
                            let y = ((l >> 16) as i16 as i32) * 96 / v.dpi - 225 - thumb / 2;
                            Wheel(
                                (y.clamp(0, 432 - thumb) as i64 * i64::from(max)
                                    / i64::from(432 - thumb))
                                    as i32
                                    - lib.target,
                            )
                        } else {
                            a
                        }
                    });
                    (a, ((l >> 16) as i32) < scale(67, v.dpi))
                });
                if let Some((Some(action), _)) = hit {
                    invoke(h, action);
                } else if hit == Some((None, true)) {
                    ReleaseCapture();
                    SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as _, 0);
                }
            }
            WM_COMMAND if (w & 0xffff) == crate::player::VIDEO_ID && w >> 16 == 0 => {
                invoke(h, Play)
            }
            WM_COMMAND if w >> 16 == 0x300 => {
                with_view(|v| {
                    if let Some(input) = &v.panel.search
                        && input.hwnd == l as HWND
                    {
                        v.panel.library.query = input.raw();
                        v.panel.library.reset(&v.model.recent);
                        InvalidateRect(h, null(), 0);
                    }
                });
            }
            WM_TIMER if w == 2 => {
                if IsIconic(h) == 0 && IsWindowVisible(h) != 0 {
                    animate(h, true)
                } else {
                    KillTimer(h, 2);
                }
            }
            WM_TIMER => {
                with_view(|v| {
                    let m = &mut v.model;
                    let prev = (
                        m.length(),
                        m.elapsed(),
                        m.jobs,
                        m.message.is_some(),
                        m.audio_ok(),
                        m.cap.is_some(),
                    );
                    m.tick();
                    let visible = IsWindowVisible(h) != 0 && IsIconic(h) == 0;
                    if prev.2 != m.jobs || m.notice {
                        if visible && v.panel.page == Page::Library && !v.panel.full() {
                            v.panel.library.update(&m.recent);
                        } else {
                            v.panel.library.indices.clear();
                        }
                    }
                    let refresh = (visible
                        && if let Some(player) = &mut v.panel.player {
                            let changed = player.playing;
                            player.tick();
                            changed
                        } else {
                            match v.panel.page {
                                Page::Social => {
                                    if let Some(s) = &mut v.panel.social {
                                        match s.poll(h, v.dpi, &mut v.panel.player) {
                                            Ok(done) => done,
                                            Err(e) => {
                                                s.message = e.to_string();
                                                true
                                            }
                                        }
                                    } else {
                                        false
                                    }
                                }
                                Page::Library => v.panel.library.pump(&m.recent),
                                Page::Sound => m.cap.is_some(),
                                _ => false,
                            }
                        })
                        || prev
                            != (
                                m.length(),
                                m.elapsed(),
                                m.jobs,
                                m.message.is_some(),
                                m.audio_ok(),
                                m.cap.is_some(),
                            )
                        || m.notice
                        || !v.tooltip.contains(m.title());
                    if refresh && visible {
                        InvalidateRect(h, null(), 0);
                    }
                    v.sync_tray(h);
                });
                if with_view(|v| v.panel.full() && v.panel.cut != 0).unwrap_or(false) {
                    animate(h, false)
                }
            }
            WM_HOTKEY if with_view(|v| v.panel.listen).unwrap_or(false) => {
                with_view(|v| {
                    v.panel.listen = false;
                    if w == 3 {
                        let msg = crate::i18n::t(
                            v.model.settings.lang,
                            "Ctrl + F10 tam kayda ayrıldı. Farklı bir tuş seç.",
                        );
                        v.model.tell(msg, true);
                    }
                });
                InvalidateRect(h, null(), 0);
            }
            WM_HOTKEY => match w {
                1 => invoke(h, Clip),
                3 => invoke(h, Record),
                _ => {}
            },
            WM_KEYDOWN | WM_SYSKEYDOWN
                if with_view(|v| {
                    v.panel.listen || v.panel.numeric.is_some() || v.panel.menu.is_some()
                })
                .unwrap_or(false) =>
            {
                if l & (1 << 30) == 0 {
                    with_view(|v| {
                        if let Err(e) = v.key(h, w as u32) {
                            v.model.tell(e, true);
                        }
                    });
                    InvalidateRect(h, null(), 0);
                }
            }
            WM_KEYDOWN if with_view(|v| v.panel.player.is_some()).unwrap_or(false) => {
                let action = match w as u16 {
                    VK_ESCAPE => Some(Back),
                    VK_SPACE => Some(Play),
                    VK_LEFT => Some(Skip(-5)),
                    VK_RIGHT => Some(Skip(5)),
                    _ => None,
                };
                if let Some(a) = action {
                    invoke(h, a);
                }
            }
            WM_KEYDOWN
                if w == VK_ESCAPE as usize
                    && with_view(|v| {
                        v.panel.social.as_ref().is_some_and(|s| s.viewer.is_some())
                    })
                    .unwrap_or(false) =>
            {
                invoke(h, Back)
            }
            WM_KEYDOWN
                if w == VK_ESCAPE as usize
                    && with_view(|v| v.panel.social.is_some()).unwrap_or(false) =>
            {
                invoke(h, Social(crate::social::Act::Return))
            }
            WM_KEYDOWN if w == VK_ESCAPE as usize => invoke(h, Hide),
            WM_MOUSEWHEEL => {
                let delta = (w >> 16) as i16 as i32;
                let up = delta > 0;
                if with_view(|v| v.panel.player.is_some()).unwrap_or(false) {
                    invoke(h, MarkPage(if up { -1 } else { 1 }));
                } else if with_view(|v| v.panel.menu.is_some()).unwrap_or(false) {
                    invoke(h, Scroll(if up { -1 } else { 1 }));
                } else if with_view(|v| v.panel.page == Page::Library).unwrap_or(false) {
                    invoke(h, Wheel(-delta));
                }
            }
            TRAY => match l as u32 {
                WM_LBUTTONUP => show(h),
                WM_RBUTTONUP => menu(h),
                _ => {}
            },
            SHOW => show(h),
            WM_CLOSE => invoke(h, Hide),
            EXIT => {
                KillTimer(h, 1);
                with_view(|v| {
                    tray(h, v.icon, NIM_DELETE, "", "");
                    v.background();
                    v.model.shutdown();
                });
                DestroyWindow(h);
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => {
                if msg >= 0xc000 {
                    with_view(|v| {
                        if msg == v.taskbar {
                            tray(h, v.icon, NIM_ADD, &v.tooltip, "");
                        }
                    });
                }
                return DefWindowProcW(h, msg, w, l);
            }
        }
        0
    }
}
pub fn run() -> Result<()> {
    let _com = crate::player::Apartment::init()?;
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        SetCurrentProcessExplicitAppUserModelID(wide("com.rewin.desktop").as_ptr());
        let class = wide("Rewin.Native.01");
        let lock = CreateMutexW(null(), 0, wide("Local\\Rewin.Native.01").as_ptr());
        ensure!(!lock.is_null(), "Rewin başlatılamadı");
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let h = FindWindowW(class.as_ptr(), null());
            if !h.is_null() {
                PostMessageW(h, SHOW, 0, 0);
            }
            return Ok(());
        }
        let mut model = App::new()?;
        let instance = GetModuleHandleW(null());
        let icon = LoadIconW(instance, 1usize as _);
        let wc = WNDCLASSW {
            hInstance: instance,
            hIcon: icon,
            lpfnWndProc: Some(proc),
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        ensure!(RegisterClassW(&wc) != 0, "Pencere sınıfı kaydedilemedi");
        let dpi = (GetDpiForSystem() as i32)
            .min((GetSystemMetrics(SM_CXSCREEN) - 16) * 96 / draw::WIDTH)
            .min((GetSystemMetrics(SM_CYSCREEN) - 62) * 96 / draw::HEIGHT)
            .clamp(72, 240);
        let (w, h) = (scale(draw::WIDTH, dpi), scale(draw::HEIGHT, dpi));
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class.as_ptr(),
            wide("Rewin").as_ptr(),
            WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
            (GetSystemMetrics(SM_CXSCREEN) - w) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - h) / 2,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        ensure!(!hwnd.is_null(), "Pencere oluşturulamadı");
        let round = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as _,
            (&round as *const i32).cast(),
            4,
        );
        let mut panel = Panel {
            shortcut: key_name(model.settings.key, model.settings.modifiers),
            record_key: key_name(RECORD_KEY, RECORD_MOD).replace(" + ", "+"),
            ..Default::default()
        };
        panel.library.update(&model.recent);
        if RegisterHotKey(hwnd, 3, RECORD_MOD | MOD_NOREPEAT, RECORD_KEY) == 0 {
            model.tell("Ctrl + F10 başka bir uygulamada kullanılıyor.", true);
        }
        if !bind(hwnd, model.settings.key, model.settings.modifiers) {
            let msg = crate::i18n::hotkey_in_use(model.settings.lang, &panel.shortcut);
            model.tell(msg, true);
        }
        model.tick();
        let taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        VIEW.with(|v| {
            *v.borrow_mut() = Some(View {
                model,
                icon,
                panel,
                hover: None,
                hits: Vec::new(),
                dpi,
                tooltip: String::new(),
                taskbar,
            })
        });
        tray(hwnd, icon, NIM_ADD, "Rewin", "");
        if std::env::args().any(|x| x == "--tray") {
            sync_timer(hwnd);
        } else {
            SetTimer(hwnd, 1, 250, None);
            show(hwnd);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if message.message == WM_KEYDOWN
                && (message.wParam == VK_ESCAPE as usize || message.wParam == VK_RETURN as usize)
                && with_view(|v| {
                    v.panel
                        .search
                        .as_ref()
                        .is_some_and(|s| s.hwnd == message.hwnd)
                })
                .unwrap_or(false)
            {
                invoke(
                    hwnd,
                    if message.wParam == VK_ESCAPE as usize {
                        ClearSearch
                    } else {
                        Dismiss
                    },
                );
                SetFocus(hwnd);
                continue;
            }
            if message.message == WM_KEYDOWN
                && message.wParam == VK_TAB as usize
                && with_view(|v| {
                    v.panel
                        .social
                        .as_ref()
                        .is_some_and(|s| s.focus_next(message.hwnd))
                })
                .unwrap_or(false)
            {
                continue;
            }
            if message.message == WM_KEYDOWN
                && message.hwnd != hwnd
                && (message.wParam == VK_RETURN as usize || message.wParam == VK_ESCAPE as usize)
                && let Some(Some(a)) = with_view(|v| v.panel.social.as_ref().map(|s| s.submit()))
            {
                if message.wParam == VK_ESCAPE as usize {
                    invoke(hwnd, Social(crate::social::Act::Return));
                } else if a != crate::social::Act::Publish {
                    invoke(hwnd, Social(a));
                }
                continue;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        VIEW.with(|v| v.borrow_mut().take());
        CloseHandle(lock);
    }
    Ok(())
}
