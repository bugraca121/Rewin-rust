use super::wide;
mod community;
use crate::app::App;
use chrono::{DateTime, Local};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub const WIDTH: i32 = 1056;
pub const HEIGHT: i32 = 724;

use crate::library::{self, Library};
use std::sync::atomic::Ordering::Relaxed;

const BG: u32 = 0x111216;
const RAIL: u32 = 0x18191e;
const PANEL: u32 = 0x1c1e24;
const FIELD: u32 = 0x282b33;
const EDGE: u32 = 0x30333d;
const INK: u32 = 0xf6f6fa;
const SUB: u32 = 0xa4a7b4;
const ACCENT: u32 = 0xff9b47;
const AMBER: u32 = 0x3e2e24;
const RED: u32 = 0xff717e;
const GREEN: u32 = 0x57dea3;
const DARK: u32 = 0x20180f;
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Page {
    #[default]
    Library,
    Social,
    Capture,
    Sound,
    Games,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Nav(Page),
    Collapse,
    Quality,
    Account,
    Info,
    Estimate(usize),
    Search,
    ClearSearch,
    GameFilter,
    Sort,
    Card(usize),
    Wheel(i32),
    ScrollTrack,
    Retry(usize),
    Hide,
    Minimize,
    Quit,
    Clip,
    Record,
    Open,
    Recent(usize),
    Share,
    Social(crate::social::Act),
    Back,
    Play,
    Mute,
    Skip(i32),
    Seek,
    Jump(usize),
    NewMark,
    RemoveMark(usize),
    MarkPage(i32),
    Desktop,
    ExitClip,
    Cs,
    Extra,
    Fps,
    Rate,
    Monitor,
    Resolution,
    Duration,
    Hotkey,
    ProfileMode(crate::app::Profile),
    LowPresetMenu,
    EnableLowGpu,
    DismissLowGpuHint,
    LangMenu,
    Source(usize),
    Gain(usize, i32),
    MicNoise(crate::denoise::Mode),
    Filter(usize),

    Pick(usize),
    Dismiss,
    Scroll(i32),
    Refresh,
}
pub struct Menu {
    pub action: Action,
    pub choices: Vec<String>,
    pub current: Option<usize>,
    pub offset: usize,
    pub y: i32,
    pub x: i32,
    pub file: Option<std::path::PathBuf>,
}
#[derive(Default)]
pub struct Panel {
    pub page: Page,
    pub library: Library,
    pub player: Option<crate::player::Player>,
    pub social: Option<Box<crate::social::Social>>,
    pub pointer: i32,
    pub menu: Option<Menu>,
    pub listen: bool,
    pub numeric: Option<String>,
    pub shortcut: String,
    pub record_key: String,
    pub collapsed: bool,
    pub cut: i32,
    pub search: Option<crate::social::Input>,
}
impl Panel {
    pub fn full(&self) -> bool {
        self.player.is_some() || self.social.as_ref().is_some_and(|s| s.viewer.is_some())
    }
    pub fn target_cut(&self) -> i32 {
        if self.collapsed && !self.full() {
            144
        } else {
            0
        }
    }
}
use Action::*;
#[derive(Clone, Copy)]
pub struct Area(pub i32, pub i32, pub i32, pub i32);
pub struct Hit(Area, pub Action);
impl Hit {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        let Area(l, t, w, h) = self.0;
        x >= l && x < l + w && y >= t && y < t + h
    }
}
pub fn scale(n: i32, dpi: i32) -> i32 {
    (n * dpi + 48) / 96
}
fn color(v: u32) -> u32 {
    (v & 0xff00) | ((v & 255) << 16) | (v >> 16)
}

struct Canvas {
    dc: HDC,
    dpi: i32,
    lang: crate::i18n::Lang,
    hover: Option<Action>,
    hits: Vec<Hit>,
}
const NAV: [(Page, &str, &str, i32); 5] = [
    (Page::Library, "Kütüphanem", "\u{e8b2}", 106),
    (Page::Social, "Topluluk", "\u{e716}", 153),
    (Page::Capture, "Klip ve kayıt", "\u{e714}", 251),
    (Page::Sound, "Ses kaynakları", "\u{e767}", 298),
    (Page::Games, "Oyunlar", "\u{e7fc}", 345),
];
fn buffer_label(app: &App, lang: crate::i18n::Lang) -> &str {
    if app.cap.is_none() {
        app.title()
    } else if app.length() >= app.settings.seconds {
        crate::i18n::t(lang, "Tampon hazır")
    } else {
        crate::i18n::t(lang, "Tampon doluyor")
    }
}
impl Canvas {
    fn t<'a>(&self, key: &'a str) -> &'a str {
        crate::i18n::t(self.lang, key)
    }
    fn s(&self, n: i32) -> i32 {
        scale(n, self.dpi)
    }
    fn rect(&self, a: Area) -> RECT {
        let Area(x, y, w, h) = a;
        RECT {
            left: self.s(x),
            top: self.s(y),
            right: self.s(x + w),
            bottom: self.s(y + h),
        }
    }
    fn hit(&mut self, a: Area, action: Action) -> bool {
        self.hits.push(Hit(a, action));
        self.hover == Some(action)
    }
    fn block(&self, a: Area, r: i32, rgb: u32) {
        let p = self.rect(a);
        unsafe {
            let b = CreateSolidBrush(color(rgb));
            if r == 0 {
                FillRect(self.dc, &p, b);
            } else {
                let old = SelectObject(self.dc, b);
                let pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
                RoundRect(
                    self.dc,
                    p.left,
                    p.top,
                    p.right + 1,
                    p.bottom + 1,
                    self.s(r * 2),
                    self.s(r * 2),
                );
                SelectObject(self.dc, pen);
                SelectObject(self.dc, old);
            }
            DeleteObject(b);
        }
    }
    fn panel(&self, a: Area, r: i32, bg: u32, edge: u32) {
        let Area(x, y, w, h) = a;
        self.block(a, r, edge);
        self.block(Area(x + 1, y + 1, w - 2, h - 2), r - 1, bg);
    }
    fn text(&self, a: Area, t: &str, sz: i32, weight: i32, rgb: u32, align: u32) {
        let face = if weight == 0 {
            "Segoe Fluent Icons"
        } else if weight < 0 {
            "Consolas"
        } else {
            self.lang.ui_font()
        };
        unsafe {
            let f = CreateFontW(
                -self.s(sz),
                0,
                0,
                0,
                if weight == 0 { 400 } else { weight.abs() },
                0,
                0,
                0,
                DEFAULT_CHARSET as _,
                0,
                0,
                CLEARTYPE_QUALITY as _,
                0,
                wide(face).as_ptr(),
            );
            let old = SelectObject(self.dc, f);
            SetTextColor(self.dc, color(rgb));
            DrawTextW(
                self.dc,
                wide(t).as_ptr(),
                -1,
                &mut self.rect(a),
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | align,
            );
            SelectObject(self.dc, old);
            DeleteObject(f);
        }
    }
    fn icon(&self, a: Area, glyph: &str, size: i32, col: u32) {
        self.text(a, glyph, size, 0, col, DT_CENTER)
    }

    fn button(&mut self, a: Area, action: Action, name: &str, primary: bool) {
        let hot = self.hit(a, action);
        self.block(
            a,
            8,
            match (primary, hot) {
                (true, true) => 0xffbb7a,
                (true, false) => ACCENT,
                (false, true) => 0x393c46,
                _ => FIELD,
            },
        );
        self.text(
            a,
            name,
            14,
            600,
            if primary { DARK } else { INK },
            DT_CENTER,
        );
    }
    fn switch(&mut self, x: i32, y: i32, a: Action, on: bool) {
        let hot = self.hit(Area(x - 5, y - 7, 54, 38), a);
        self.block(
            Area(x, y, 42, 22),
            11,
            match (on, hot) {
                (true, true) => 0xffb171,
                (true, false) => ACCENT,
                (false, true) => 0x636977,
                _ => 0x474b58,
            },
        );
        self.block(
            Area(x + if on { 23 } else { 3 }, y + 3, 16, 16),
            8,
            if on { DARK } else { INK },
        );
    }
    fn choice(&mut self, r: Area, action: Action, text: &str) {
        let hot = self.hit(r, action);
        let Area(x, y, w, h) = r;
        self.panel(
            r,
            8,
            if hot { 0x353844 } else { FIELD },
            if hot { ACCENT } else { 0x393c46 },
        );
        self.text(Area(x + 14, y, w - 50, h), text, 14, 500, INK, 0);
        self.icon(Area(x + w - 35, y, 29, h), "\u{e70d}", 12, SUB);
    }
    fn shell(&mut self, app: &App, p: &Panel, icon: HICON) {
        self.block(Area(0, 0, 210, HEIGHT), 0, RAIL);
        self.block(Area(209, 0, 1, HEIGHT), 0, EDGE);
        let compact = p.cut > 0;
        let left = p.cut;
        let width = 210 - left;
        let mid = left + width / 2;
        if !compact {
            unsafe {
                DrawIconEx(
                    self.dc,
                    self.s(left + 20),
                    self.s(21),
                    icon,
                    self.s(33),
                    self.s(33),
                    0,
                    null_mut(),
                    DI_NORMAL,
                );
            }
            self.text(Area(left + 62, 12, 98, 50), "Rewin", 24, 700, INK, 0);
            for (y, label) in [(80, "İÇERİK"), (225, "AYARLAR"), (414, "HIZLI AYARLAR")] {
                self.text(Area(left + 24, y, 158, 21), self.t(label), 11, 700, SUB, 0)
            }
        }
        let toggle = Area(if compact { mid - 19 } else { 157 }, 18, 38, 38);
        if self.hit(toggle, Collapse) {
            self.block(toggle, 8, FIELD)
        }
        self.icon(
            toggle,
            if compact { "\u{e700}" } else { "\u{e76b}" },
            16,
            SUB,
        );
        for y in [210, 400, 650] {
            self.block(Area(left + 15, y, width - 30, 1), 0, EDGE)
        }
        for (page, name, g, y) in NAV {
            let area = Area(left + 10, y, width - 20, 42);
            let hot = self.hit(area, Nav(page));
            let active = p.page == page;
            if active || hot {
                self.block(area, 8, if active { AMBER } else { FIELD })
            }
            if active {
                self.block(Area(left, y + 6, 3, 30), 1, ACCENT)
            }
            let col = if active {
                ACCENT
            } else if hot {
                INK
            } else {
                SUB
            };
            self.icon(
                Area(if compact { mid - 17 } else { left + 20 }, y, 34, 42),
                g,
                18,
                col,
            );
            if !compact {
                self.text(Area(left + 61, y, 132, 42), self.t(name), 15, 600, col, 0)
            }
        }
        let goal = app.settings.seconds;
        let n = app.length().min(goal);
        let status = if app.cap.is_some() { GREEN } else { SUB };
        if compact {
            let r = Area(mid - 21, 444, 42, 42);
            if self.hit(r, Desktop) || app.settings.desktop {
                self.block(r, 9, AMBER)
            }
            self.icon(
                r,
                "\u{e7f4}",
                18,
                if app.settings.desktop { ACCENT } else { SUB },
            );
            self.block(Area(mid - 4, 531, 8, 8), 4, status);
            self.text(
                Area(mid - 29, 543, 58, 25),
                &crate::i18n::sec_short(self.lang, n),
                12,
                500,
                SUB,
                DT_CENTER,
            );
        } else {
            self.text(
                Area(left + 23, 444, 121, 32),
                self.t("Yakalama modu"),
                14,
                600,
                INK,
                0,
            );
            self.switch(left + 145, 449, Desktop, app.settings.desktop);
            self.text(
                Area(left + 23, 474, 172, 23),
                self.t(if app.settings.desktop {
                    "Oyun ve masaüstü"
                } else {
                    "Yalnızca oyunlar"
                }),
                13,
                400,
                SUB,
                0,
            );
            self.panel(Area(left + 15, 512, 180, 77), 10, 0x202228, EDGE);
            self.block(Area(left + 27, 526, 8, 8), 4, status);
            self.text(
                Area(left + 43, 518, 144, 24),
                buffer_label(app, self.lang),
                13,
                600,
                INK,
                0,
            );
            self.text(
                Area(left + 27, 542, 155, 22),
                &crate::i18n::buffer_progress(self.lang, n, goal),
                13,
                500,
                SUB,
                0,
            );
            self.block(Area(left + 27, 569, 154, 5), 2, EDGE);
            if n > 0 {
                self.block(
                    Area(left + 27, 569, (n * 154 / goal).max(2) as i32, 5),
                    2,
                    ACCENT,
                )
            }
        }
        for (a, y, g, name) in [
            (Open, 600, "\u{e838}", "Klasörü aç"),
            (Quit, 665, "\u{e7e8}", "Rewin’den çık"),
        ] {
            let r = Area(left + 10, y, width - 20, 39);
            let hot = self.hit(r, a);
            if hot {
                self.block(r, 7, if a == Quit { 0x42232b } else { FIELD })
            }
            let c = if hot && a == Quit {
                RED
            } else if hot {
                INK
            } else {
                SUB
            };
            self.icon(
                Area(if compact { mid - 16 } else { left + 21 }, y, 32, 39),
                g,
                17,
                c,
            );
            if !compact {
                self.text(Area(left + 61, y, 133, 39), self.t(name), 14, 500, c, 0)
            }
        }
        self.block(Area(210, 69, 846, 1), 0, EDGE);
        let s = &app.settings;
        let quality_label = match s.profile {
            crate::app::Profile::Standard => {
                let height = crate::i18n::resolution_label(self.lang, s.height, false);
                format!("{}   /   {} FPS   /   {} Mbps", height, s.fps, s.rate)
            }
            crate::app::Profile::LowGpu => {
                format!("{}   /   {}", self.t("Düşük GPU"), s.low_preset.short())
            }
        };
        self.choice(Area(240, 15, 277, 39), Quality, &quality_label);
        let rec = app.elapsed();
        let area = Area(528, 15, 196, 39);
        let hot = self.hit(area, Record);
        self.panel(area, 8, if hot { FIELD } else { PANEL }, EDGE);
        self.icon(
            Area(533, 15, 30, 39),
            if rec.is_some() {
                "\u{e71a}"
            } else {
                "\u{e7c8}"
            },
            16,
            RED,
        );
        let label = rec
            .map(|s| crate::i18n::stop_record(self.lang, s))
            .unwrap_or_else(|| self.t("Tam kayıt").into());
        self.text(Area(564, 15, 82, 39), &label, 14, 600, INK, 0);
        self.block(Area(647, 23, 69, 23), 5, EDGE);
        self.text(
            Area(647, 23, 69, 23),
            &p.record_key,
            12,
            600,
            INK,
            DT_CENTER,
        );
        let clip = Area(734, 15, 204, 39);
        let hot = self.hit(clip, Clip);
        self.block(clip, 8, if hot { 0xffb06b } else { ACCENT });
        let clip_text = self.t("Klip al");
        let badge = (p.shortcut.chars().count() as i32 * 7 + 17).clamp(34, 119);
        let char_px = if self.lang == crate::i18n::Lang::Ja {
            14
        } else {
            8
        };
        let text_w =
            (clip_text.chars().count() as i32 * char_px + 10).clamp(53, (204 - badge - 20).max(53));
        let gap = 8;
        let start = 734 + (204 - badge - text_w - gap) / 2;
        self.text(
            Area(start, 15, text_w, 39),
            clip_text,
            14,
            700,
            DARK,
            DT_CENTER,
        );
        self.block(Area(start + text_w + gap, 23, badge, 23), 5, 0xffbd84);
        self.text(
            Area(start + text_w + gap, 23, badge, 23),
            &p.shortcut,
            12,
            700,
            DARK,
            DT_CENTER,
        );
        for (x, a, g) in [(958, Minimize, "\u{e921}"), (1002, Hide, "\u{e8bb}")] {
            let rect = Area(x, 15, 39, 39);
            if self.hit(rect, a) {
                self.block(rect, 7, FIELD);
            }
            self.icon(rect, g, 14, SUB);
        }
    }
    fn heading(&self, title: &str, hint: &str) {
        self.text(Area(240, 87, 775, 44), title, 28, 700, INK, 0);
        self.text(Area(241, 133, 785, 25), hint, 14, 400, SUB, 0);
    }
    fn gallery(&mut self, app: &App, lib: &Library, shortcut: &str) {
        let total = app.recent.len();
        let mb = app.recent.iter().map(|f| f.size).sum::<u64>();
        self.heading(
            self.t("Kütüphanem"),
            &format!(
                "{}   •   {}   •   {}",
                crate::i18n::video_count(self.lang, total),
                library::size(mb),
                self.t(if lib.sorting() {
                    "Süreler okunuyor…"
                } else {
                    "Bu bilgisayarda"
                })
            ),
        );
        let r = Area(982, 98, 42, 36);
        if self.hit(r, Refresh) {
            self.block(r, 8, FIELD);
        }
        self.icon(r, "\u{e72c}", 17, SUB);
        for (i, (x, w, name)) in [
            (240, 70, "Tümü"),
            (318, 84, "Klipler"),
            (410, 120, "Tam kayıtlar"),
        ]
        .into_iter()
        .enumerate()
        {
            let a = Area(x, 173, w, 34);
            let hot = self.hit(a, Filter(i));
            if lib.filter == i || hot {
                self.block(a, 16, if lib.filter == i { AMBER } else { FIELD });
            }
            self.text(
                a,
                self.t(name),
                14,
                600,
                if lib.filter == i { ACCENT } else { SUB },
                DT_CENTER,
            );
        }
        let search = Area(541, 173, 173, 34);
        let hot = self.hit(search, Search);
        self.panel(search, 8, FIELD, if hot { ACCENT } else { EDGE });
        self.icon(Area(545, 173, 27, 34), "\u{e721}", 14, SUB);
        self.text(
            Area(575, 173, 110, 34),
            if lib.query.is_empty() {
                self.t("Video ara")
            } else {
                &lib.query
            },
            14,
            400,
            SUB,
            0,
        );
        if !lib.query.is_empty() {
            let a = Area(685, 173, 28, 34);
            self.hit(a, ClearSearch);
            self.icon(a, "\u{e711}", 12, SUB)
        }
        self.choice(
            Area(723, 173, 158, 34),
            GameFilter,
            lib.game
                .as_deref()
                .map(|g| if g == "Diğer" { self.t("Diğer") } else { g })
                .unwrap_or_else(|| self.t("Tüm oyunlar")),
        );
        self.choice(
            Area(890, 173, 135, 34),
            Sort,
            self.t(library::SORTS[lib.sort]),
        );
        if lib.indices.is_empty() {
            self.panel(Area(240, 227, 786, 412), 15, RAIL, EDGE);
            self.block(Area(602, 330, 64, 64), 18, AMBER);
            self.icon(Area(602, 330, 64, 64), "\u{e8b2}", 31, ACCENT);
            self.text(
                Area(250, 410, 766, 37),
                self.t("Burada henüz video yok"),
                21,
                600,
                INK,
                DT_CENTER,
            );
            let hint = if !lib.query.is_empty() || lib.game.is_some() {
                self.t("Aramayı veya oyun filtresini değiştir.").into()
            } else if lib.filter == 2 {
                self.t("Tam kayıt düğmesiyle ilk videonu kaydet.").into()
            } else {
                crate::i18n::press_for_clip(self.lang, app.settings.seconds, shortcut)
            };
            self.text(Area(250, 451, 766, 29), &hint, 15, 400, SUB, DT_CENTER);
        }
        let start = self.hits.len();
        unsafe {
            SaveDC(self.dc);
            IntersectClipRect(self.dc, self.s(239), self.s(223), self.s(1029), self.s(658));
        }
        for (i, idx) in lib.visible().enumerate() {
            let f = &app.recent[idx];
            let x = 240 + (i % 3) as i32 * 267;
            let y = 225 + (i / 3) as i32 * 223 - lib.scroll % library::ROW;
            let cell = Area(x, y, 252, 208);
            let hot = self.hit(cell, Recent(idx))
                || matches!(self.hover,Some(Card(k)|Estimate(k)|Retry(k)) if k==idx);
            self.panel(
                cell,
                10,
                if hot { FIELD } else { PANEL },
                if hot { ACCENT } else { EDGE },
            );
            let image = lib.images.iter().find(|img| img.path == f.path);
            if let Some(img) = image.filter(|im| !im.rgb.is_empty()) {
                let mut info = BITMAPINFO::default();
                info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
                info.bmiHeader.biWidth = library::W as i32;
                info.bmiHeader.biHeight = -(library::H as i32);
                info.bmiHeader.biPlanes = 1;
                info.bmiHeader.biBitCount = 24;
                unsafe {
                    StretchDIBits(
                        self.dc,
                        self.s(x + 2),
                        self.s(y + 2),
                        self.s(248),
                        self.s(139),
                        0,
                        0,
                        library::W as i32,
                        library::H as i32,
                        img.rgb.as_ptr().cast(),
                        &info,
                        DIB_RGB_COLORS,
                        SRCCOPY,
                    );
                }
            } else {
                self.block(Area(x + 2, y + 2, 248, 139), 8, 0x272832);
                self.icon(Area(x + 2, y + 2, 248, 139), "\u{e768}", 29, SUB);
                if image.is_some() {
                    let a = Area(x + 10, y + 104, 32, 30);
                    self.hit(a, Retry(idx));
                    self.block(a, 6, BG);
                    self.icon(a, "\u{e72c}", 14, INK)
                }
            }
            if let Some(img) = image.filter(|im| !im.duration.is_empty()) {
                if let Some(label) = &img.badge {
                    let badge = Area(x + 10, y + 10, 88, 23);
                    if label == "Tahmini" {
                        self.hit(badge, Estimate(idx));
                    }
                    self.block(badge, 5, BG);
                    self.text(badge, self.t(label), 13, 600, ACCENT, DT_CENTER);
                }
                self.block(Area(x + 180, y + 109, 61, 23), 5, BG);
                self.text(
                    Area(x + 180, y + 109, 61, 23),
                    &img.duration,
                    13,
                    600,
                    INK,
                    DT_CENTER,
                );
            }
            if hot {
                let more = Area(x + 205, y + 9, 36, 31);
                let over = self.hit(more, Card(idx));
                self.block(more, 7, if over { AMBER } else { BG });
                self.icon(more, "\u{e712}", 17, if over { ACCENT } else { INK });
                self.block(Area(x + 104, y + 48, 44, 44), 22, ACCENT);
                self.icon(Area(x + 104, y + 48, 44, 44), "\u{e768}", 19, DARK);
            }
            let name = f.path.file_stem().unwrap_or_default().to_string_lossy();
            let title = if name.contains(" 20") && name.contains('.') {
                name.split(" 20").next().unwrap_or(&name)
            } else {
                &name
            };
            self.text(Area(x + 12, y + 146, 224, 27), title, 15, 600, INK, 0);
            let time = DateTime::<Local>::from(f.time);
            self.text(
                Area(x + 12, y + 172, 228, 24),
                &format!(
                    "{}   ·   {}",
                    time.format("%d.%m.%Y   %H:%M"),
                    library::size(f.size)
                ),
                13,
                400,
                SUB,
                0,
            );
        }
        unsafe {
            RestoreDC(self.dc, -1);
        }
        for Hit(a, _) in &mut self.hits[start..] {
            let bottom = (a.1 + a.3).min(658);
            a.1 = a.1.max(223);
            a.3 = bottom - a.1;
        }
        let max = lib.max_scroll();
        if max > 0 {
            let track = Area(1029, 225, 18, 432);
            let over = self.hit(track, ScrollTrack);
            let thumb = (432 * 432 / (432 + max)).max(22);
            self.block(Area(1036, 225, 4, 432), 2, EDGE);
            self.block(
                Area(1036, 225 + lib.scroll * (432 - thumb) / max, 4, thumb),
                2,
                if over { ACCENT } else { SUB },
            );
        }
    }

    fn playback(&mut self, app: &App, p: &crate::player::Player, mouse: i32, shared: Option<&str>) {
        use crate::markers::Kind;
        use crate::player::{LEFT, LIST_ROWS, SPAN, clock};
        self.block(Area(0, 0, WIDTH, 67), 0, RAIL);
        self.block(Area(0, 67, WIDTH, 1), 0, EDGE);
        let back = Area(22, 14, 150, 40);
        if self.hit(back, Back) {
            self.block(back, 8, FIELD);
        }
        self.icon(Area(25, 14, 32, 40), "\u{e72b}", 17, ACCENT);
        self.text(
            Area(62, 14, 109, 40),
            self.t(if shared.is_some() {
                "Topluluk"
            } else {
                "Kütüphanem"
            }),
            14,
            600,
            ACCENT,
            0,
        );
        self.block(Area(183, 20, 1, 27), 0, EDGE);
        let name = p.path.file_stem().unwrap_or_default().to_string_lossy();
        self.text(
            Area(203, 8, 735, 51),
            shared.unwrap_or(&name),
            17,
            600,
            INK,
            0,
        );
        for (x, a, g) in [(958, Minimize, "\u{e921}"), (1002, Hide, "\u{e8bb}")] {
            let r = Area(x, 14, 39, 39);
            if self.hit(r, a) {
                self.block(r, 8, FIELD);
            }
            self.icon(r, g, 14, SUB);
        }
        self.block(Area(LEFT, 86, SPAN, 414), 0, 0);
        let x_for = |ms: u64| LEFT + ((ms as f64 / p.duration as f64) * SPAN as f64).round() as i32;
        let x = x_for(p.position);
        let hover = self.hit(Area(LEFT - 4, 510, SPAN + 8, 40), Seek);
        self.block(Area(LEFT, 535, SPAN, 6), 3, 0x414450);
        if x > LEFT {
            self.block(Area(LEFT, 535, x - LEFT, 6), 3, ACCENT);
        }
        self.block(Area(x - 6, 532, 12, 12), 6, INK);
        for (i, m) in p.marks.iter().enumerate() {
            let x = x_for(m.ms);
            let active = self.hit(Area(x - 7, 509, 15, 27), Jump(i)) || p.selected == Some(i);
            let col = if active {
                INK
            } else if m.kind == Kind::Manual {
                GREEN
            } else {
                ACCENT
            };
            self.block(Area(x - 1, 521, 2, 21), 1, col);
            self.block(Area(x - 6, 514, 12, 12), 6, col);
            self.block(Area(x - 2, 518, 4, 4), 2, DARK);
        }
        if hover {
            let ms = (mouse - LEFT).clamp(0, SPAN) as u64 * p.duration / SPAN as u64;
            self.text(
                Area((mouse - 38).clamp(LEFT, LEFT + SPAN - 76), 503, 76, 25),
                &clock(ms),
                13,
                600,
                INK,
                DT_CENTER,
            );
        }
        for (x, act, g) in [
            (26, Play, if p.playing { "\u{e769}" } else { "\u{e768}" }),
            (599, Mute, if p.muted { "\u{e74f}" } else { "\u{e767}" }),
        ] {
            let rect = Area(x, 565, 44, 44);
            let hot = self.hit(rect, act);
            self.block(
                rect,
                22,
                if act == Play {
                    ACCENT
                } else if hot {
                    EDGE
                } else {
                    FIELD
                },
            );
            self.icon(rect, g, 19, if act == Play { DARK } else { INK });
        }
        self.button(Area(82, 568, 62, 38), Skip(-5), self.t("−5 sn"), false);
        self.button(Area(151, 568, 62, 38), Skip(5), self.t("+5 sn"), false);
        self.text(
            Area(232, 563, 335, 46),
            &format!("{}  /  {}", clock(p.position), clock(p.duration)),
            17,
            -600,
            INK,
            0,
        );
        if shared.is_none() {
            self.button(Area(657, 568, 105, 38), Share, self.t("Paylaş"), true);
            self.button(Area(469, 568, 114, 38), Open, self.t("Klasörü aç"), false);
        }
        self.block(Area(26, 631, 736, 1), 0, EDGE);
        let (hint, col) = if let Some(warning) = p.warning.as_deref() {
            (warning, RED)
        } else if let Some((message, error, _)) = &app.message {
            (message.as_str(), if *error { RED } else { GREEN })
        } else if p.marks.iter().any(|m| m.kind == Kind::Estimated) {
            (
                self.t(
                    "Eski otomatik klipte son eleme zamanı tahminidir. İşareti silip doğru anda ekleyebilirsin.",
                ),
                SUB,
            )
        } else {
            (
                self.t(
                    "Boşluk   Oynat / duraklat         ←  →   5 saniye atla         Esc   Kütüphaneye dön",
                ),
                SUB,
            )
        };
        self.text(Area(26, 643, 736, 49), hint, 14, 400, col, 0);
        self.panel(Area(784, 86, 246, 614), 14, PANEL, EDGE);
        self.text(Area(802, 102, 160, 34), self.t("Elemeler"), 19, 700, INK, 0);
        let n = p.marks.iter().map(|m| m.count as usize).sum::<usize>();
        self.block(Area(965, 104, 47, 28), 12, AMBER);
        self.text(
            Area(965, 104, 47, 28),
            &n.to_string(),
            14,
            600,
            ACCENT,
            DT_CENTER,
        );
        self.block(Area(801, 149, 211, 1), 0, EDGE);
        if p.marks.is_empty() {
            self.icon(Area(808, 289, 198, 48), "\u{e81d}", 29, SUB);
            self.text(
                Area(798, 340, 218, 30),
                self.t("Eleme işareti yok"),
                15,
                600,
                INK,
                DT_CENTER,
            );
            self.text(
                Area(794, 372, 226, 24),
                self.t(if shared.is_some() {
                    "Bu klipte paylaşılmış"
                } else {
                    "Videoyu duraklatıp"
                }),
                13,
                400,
                SUB,
                DT_CENTER,
            );
            self.text(
                Area(794, 393, 226, 24),
                self.t(if shared.is_some() {
                    "bir işaret yok."
                } else {
                    "işaret ekleyebilirsin."
                }),
                13,
                400,
                SUB,
                DT_CENTER,
            );
        }
        for (i, m) in p.marks.iter().enumerate().skip(p.offset).take(LIST_ROWS) {
            let y = 158 + ((i - p.offset) as i32) * 52;
            let hot = self.hit(Area(795, y, 181, 47), Jump(i));
            let selected = hot || p.selected == Some(i) || p.position.abs_diff(m.ms) < 350;
            if selected {
                self.block(Area(795, y, 181, 47), 8, AMBER);
            }
            let col = if m.kind == Kind::Manual {
                GREEN
            } else {
                ACCENT
            };
            self.icon(Area(798, y, 30, 47), "\u{e81d}", 17, col);
            let kind = self.t(match m.kind {
                Kind::Estimated => "Tahmini",
                Kind::Cs2 => "CS2",
                Kind::Manual => {
                    if shared.is_some() {
                        "Klip"
                    } else {
                        "Elle"
                    }
                }
            });
            let title = crate::i18n::mark_title(self.lang, i, m.count);
            self.text(Area(834, y + 2, 90, 23), &title, 14, 600, INK, 0);
            self.text(Area(834, y + 23, 91, 20), kind, 12, 400, SUB, 0);
            let time = if m.kind == Kind::Estimated {
                clock(m.ms)
            } else {
                format!("{}.{:01}", clock(m.ms), (m.ms % 1000) / 100)
            };
            self.text(Area(898, y, 71, 47), &time, 15, -600, col, DT_RIGHT);
            if shared.is_some() {
                continue;
            }
            let remove = Area(978, y + 7, 35, 34);
            let hot = self.hit(remove, RemoveMark(i));
            self.icon(remove, "\u{e74d}", 14, if hot { RED } else { SUB });
        }
        if p.marks.len() > LIST_ROWS {
            self.button(Area(803, 579, 44, 34), MarkPage(-1), "‹", false);
            self.button(Area(968, 579, 44, 34), MarkPage(1), "›", false);
            self.text(
                Area(849, 579, 117, 34),
                &format!(
                    "{} / {}",
                    p.offset / LIST_ROWS + 1,
                    p.marks.len().div_ceil(LIST_ROWS)
                ),
                13,
                500,
                SUB,
                DT_CENTER,
            );
        }
        if shared.is_some() {
            self.button(Area(802, 638, 210, 42), Back, self.t("Topluluğa dön"), true);
            return;
        }
        self.button(
            Area(802, 638, 210, 42),
            NewMark,
            &crate::i18n::add_mark(self.lang, &clock(p.position)),
            true,
        );
    }
    fn row(&self, y: i32, title: &str, desc: &str) {
        self.text(Area(262, y + 10, 443, 27), title, 16, 600, INK, 0);
        self.text(Area(262, y + 37, 460, 23), desc, 13, 400, SUB, 0);
    }
    fn box_rows(&self, y: i32, n: i32) {
        self.panel(Area(240, y, 786, n * 72), 12, PANEL, EDGE);
        for i in 1..n {
            self.block(Area(260, y + i * 72, 746, 1), 0, EDGE);
        }
    }
    fn compact_row(&self, y: i32, title: &str, desc: &str) {
        self.text(Area(262, y + 7, 455, 25), title, 15, 600, INK, 0);
        self.text(Area(262, y + 32, 465, 22), desc, 13, 400, SUB, 0);
    }
    fn compact_box(&self, y: i32, n: i32, row_h: i32) {
        self.panel(Area(240, y, 786, n * row_h), 12, PANEL, EDGE);
        for i in 1..n {
            self.block(Area(260, y + i * row_h, 746, 1), 0, EDGE);
        }
    }
    fn capture(&mut self, app: &App, p: &Panel) {
        use crate::app::Profile;
        let s = &app.settings;
        let low = s.profile == Profile::LowGpu;
        self.text(
            Area(240, 87, 495, 44),
            self.t("Klip ve kayıt"),
            28,
            700,
            INK,
            0,
        );
        self.text(
            Area(241, 133, 785, 25),
            self.t(
                "Oyunlarda yakalama otomatik başlar. Görüntü kaynağı seçilen ekranın tamamıdır.",
            ),
            14,
            400,
            SUB,
            0,
        );
        let lang_box = Area(749, 92, 254, 38);
        let hot = self.hit(lang_box, LangMenu);
        self.panel(
            lang_box,
            8,
            if hot { 0x353844 } else { FIELD },
            if hot { ACCENT } else { 0x393c46 },
        );
        self.icon(Area(757, 92, 28, 38), "\u{e774}", 15, SUB);
        self.text(Area(789, 92, 179, 38), self.lang.name(), 14, 500, INK, 0);
        self.icon(Area(968, 92, 29, 38), "\u{e70d}", 12, SUB);
        self.compact_box(168, 1, 62);
        self.compact_row(
            168,
            self.t("Performans profili"),
            self.t(if low {
                "Eski/düşük GPU için H.264 + NV12 ve hafif kuyruk ayarları."
            } else {
                "Mevcut varsayılan kalite ve manuel çözünürlük/FPS ayarları."
            }),
        );
        self.button(
            Area(749, 180, 122, 38),
            ProfileMode(Profile::Standard),
            self.t("Standart"),
            !low,
        );
        self.button(
            Area(881, 180, 122, 38),
            ProfileMode(Profile::LowGpu),
            self.t("Düşük GPU"),
            low,
        );
        self.compact_box(242, 2, 64);
        self.compact_row(
            242,
            self.t("Klip tuşu"),
            self.t("Tuşa ya da tuş kombinasyonuna basarak değiştir."),
        );
        self.button(
            Area(749, 255, 254, 38),
            Hotkey,
            if p.listen {
                self.t("Bir tuşa bas…   Esc iptal")
            } else {
                &p.shortcut
            },
            p.listen,
        );
        self.compact_row(
            306,
            self.t("Klip süresi"),
            self.t("Elle ve otomatik kaydedilen klipler için 1–300 saniye."),
        );
        if let Some(val) = &p.numeric {
            self.button(
                Area(749, 319, 254, 38),
                Duration,
                &crate::i18n::custom_duration_input(self.lang, val),
                true,
            );
        } else {
            self.choice(
                Area(749, 319, 254, 38),
                Duration,
                &crate::i18n::seconds(self.lang, s.seconds),
            );
        }
        if low {
            self.compact_box(382, 3, 64);
            self.compact_row(
                382,
                self.t("Ekran"),
                self.t("Oyununu oynadığın monitörü seç."),
            );
            self.choice(
                Area(749, 395, 254, 38),
                Monitor,
                &crate::i18n::monitor(self.lang, s.display + 1),
            );
            self.compact_row(
                446,
                self.t("Kalite hedefi"),
                self.t("Donanım kodlayıcı yükünü sınırlayan hazır profiller."),
            );
            self.choice(Area(749, 459, 254, 38), LowPresetMenu, s.low_preset.label());
            self.compact_row(
                510,
                self.t("Kodlayıcı ve ses"),
                self.t("Otomatik fallback: NVENC → AMF → QSV → x264 · ~112 kbps AAC."),
            );
            let enc = app.active_encoder.unwrap_or(self.t("Otomatik"));
            self.block(Area(749, 524, 254, 36), 8, FIELD);
            self.text(
                Area(749, 524, 254, 36),
                &format!("{enc}  ·  H.264  ·  NV12"),
                13,
                600,
                GREEN,
                DT_CENTER,
            );
        } else {
            self.compact_box(382, 4, 64);
            self.compact_row(
                382,
                self.t("Ekran"),
                self.t("Oyununu oynadığın monitörü seç."),
            );
            self.choice(
                Area(749, 395, 254, 38),
                Monitor,
                &crate::i18n::monitor(self.lang, s.display + 1),
            );
            self.compact_row(
                446,
                self.t("Çözünürlük"),
                self.t("Doğal çözünürlük en az işlemci gücünü kullanır."),
            );
            self.choice(
                Area(749, 459, 254, 38),
                Resolution,
                &crate::i18n::resolution_label(self.lang, s.height, true),
            );
            self.compact_row(
                510,
                self.t("Kare hızı"),
                self.t("Yüksek FPS daha fazla GPU gücü gerektirir."),
            );
            self.choice(Area(749, 523, 254, 38), Fps, &format!("{} FPS", s.fps));
            self.compact_row(
                574,
                self.t("Video bit hızı"),
                self.t("Daha yüksek değer, daha fazla ayrıntı ve daha büyük dosya."),
            );
            self.choice(Area(749, 587, 254, 38), Rate, &format!("{} Mbps", s.rate));
        }
        if !low && let Some(hint) = &app.low_gpu_hint {
            self.panel(Area(240, 642, 786, 28), 7, AMBER, ACCENT);
            self.text(Area(252, 642, 626, 28), hint, 12, 500, INK, 0);
            self.button(Area(884, 645, 64, 22), EnableLowGpu, self.t("Aç"), true);
            self.button(
                Area(954, 645, 66, 22),
                DismissLowGpuHint,
                self.t("Kapat"),
                false,
            );
        } else {
            self.text(
                Area(242, 645, 782, 24),
                self.t(
                    "Profil veya görüntü ayarını değiştirdiğinde klip geçmişi yeniden dolmaya başlar.",
                ),
                13,
                400,
                SUB,
                0,
            );
        }
    }
    fn sound(&mut self, app: &App) {
        use crate::denoise::Mode;
        self.heading(
            self.t("Ses kaynakları"),
            self.t(
                "Çıkışları ve mikrofonu ayrı seç. Açık kaynaklar videoda tek stereo ses izinde birleşir.",
            ),
        );
        for (i, label) in ["Sistem ve oyun sesi", "İkinci çıkış", "Mikrofon"]
            .into_iter()
            .enumerate()
        {
            let y = 174 + i as i32 * 157;
            self.panel(Area(240, y, 786, 144), 12, PANEL, EDGE);
            self.icon(
                Area(256, y + 13, 31, 31),
                if i == 2 { "\u{e720}" } else { "\u{e767}" },
                17,
                ACCENT,
            );
            self.text(Area(296, y + 11, 365, 34), self.t(label), 16, 600, INK, 0);
            if i == 2 {
                self.text(
                    Area(466, y + 11, 174, 34),
                    self.t("Gürültü engelleme"),
                    14,
                    600,
                    SUB,
                    DT_RIGHT,
                );
                for (mode, name, x, w) in [
                    (Mode::Off, "Kapalı", 656, 88),
                    (Mode::Light, "Hafif", 751, 86),
                    (Mode::RnNoise, "RNNoise · Yüksek", 844, 160),
                ] {
                    self.button(
                        Area(x, y + 12, w, 33),
                        MicNoise(mode),
                        self.t(name),
                        app.settings.mic_noise == mode,
                    );
                }
            }
            let device = &app.settings.sources[i];
            let name = match device {
                None => self.t("Kapalı"),
                Some(n) if n.is_empty() => self.t("Windows varsayılanı"),
                Some(n) => n,
            };
            self.choice(Area(262, y + 54, 470, 37), Source(i), name);
            let gain = app.settings.gains[i];
            self.button(Area(806, y + 54, 38, 37), Gain(i, -10), "−", false);
            self.text(
                Area(844, y + 54, 122, 37),
                &format!("%{gain}"),
                15,
                600,
                INK,
                DT_CENTER,
            );
            self.button(Area(966, y + 54, 38, 37), Gain(i, 10), "+", false);
            let meter = app.cap.as_ref().map(|c| &c.meters[i]);
            let failed = meter.is_some_and(|m| m.failed.load(Relaxed));
            let peak = meter.map_or(0, |m| m.peak.load(Relaxed));
            let info = if device.is_none() {
                self.t([
                    "Bilgisayarın çaldığı sesleri kaydet.",
                    "Örneğin sesli sohbet başka bir aygıttaysa onu seç.",
                    "Sesini de eklemek için bir mikrofon seç.",
                ][i])
                    .into()
            } else if let Some(m) = meter {
                m.name.lock().unwrap().clone()
            } else {
                self.t("Yakalama başlayınca seviye burada görünür.").into()
            };
            self.text(
                Area(262, y + 98, 490, 31),
                &info,
                13,
                400,
                if failed { RED } else { SUB },
                0,
            );
            for j in 0..25 {
                let col = if j * 4 >= peak {
                    0x373a43
                } else if j > 22 {
                    RED
                } else if j > 18 {
                    ACCENT
                } else {
                    GREEN
                };
                self.block(Area(806 + j as i32 * 8, y + 106, 5, 14), 2, col);
            }
        }
        let note = if app.settings.sources[2].is_none() {
            "Gürültü engelleme yalnızca mikrofon açıkken çalışır. Oyun ve sohbet seslerini etkilemez."
        } else {
            match app.settings.mic_noise {
                Mode::Off => "Mikrofon sesi filtrelenmeden kaydedilir.",
                Mode::Light => {
                    "Hafif mod düşük işlemci yüküyle fan sesi ve sürekli arka plan gürültüsünü azaltır."
                }
                Mode::RnNoise => {
                    "RNNoise konuşmayı arka plan gürültüsünden ayırır. Hafif moda göre daha fazla işlemci kullanır."
                }
            }
        };
        self.text(Area(242, 639, 784, 25), self.t(note), 13, 400, SUB, 0);
    }
    fn games(&mut self, app: &App) {
        self.heading(
            self.t("Oyunlar"),
            self.t(
                "Tanınan oyunlarda klipler otomatik hazırlanır. Yeni bir oyun için çalışan .exe dosyasını ekle.",
            ),
        );
        self.box_rows(174, 3);
        self.row(
            174,
            self.t("Oyun kapanınca klip al"),
            &crate::i18n::exit_clip_desc(self.lang, app.settings.seconds),
        );
        self.switch(959, 199, ExitClip, app.settings.exit_clip);
        self.row(
            246,
            self.t("CS2 eleme klipleri"),
            self.t("Eleme anlarını işaretle ve peş peşe elemeleri tek klipte topla."),
        );
        self.switch(959, 271, Cs, app.cs_enabled);
        self.row(
            318,
            self.t("Özel oyunlar"),
            self.t("Listeden çıkarmak için aynı .exe dosyasını tekrar seç."),
        );
        self.button(
            Area(797, 335, 206, 38),
            Extra,
            self.t("Oyun ekle veya çıkar"),
            false,
        );
        self.text(
            Area(241, 416, 764, 33),
            self.t("Eklediğin oyunlar"),
            18,
            600,
            INK,
            0,
        );
        let names = &app.settings.extra;
        if names.is_empty() {
            self.text(
                Area(242, 458, 777, 26),
                self.t("Özel oyun yok. CS2, Fortnite, Valorant ve diğer tanınan oyunlar hazır."),
                14,
                400,
                SUB,
                0,
            );
        }
        for (i, row) in names.chunks(3).take(5).enumerate() {
            self.text(
                Area(242, 454 + i as i32 * 34, 780, 32),
                &row.join("    •    "),
                14,
                500,
                SUB,
                0,
            );
        }
    }
    fn tips(&self, p: &Panel, app: &App) {
        let Some(a) = self.hover else { return };
        let tip = self.t(match a {
            Collapse => {
                if p.collapsed {
                    "Menüyü genişlet"
                } else {
                    "Menüyü daralt"
                }
            }
            Hide => "Sistem tepsisine gizle",
            Minimize => "Görev çubuğuna küçült",
            Quit => "Rewin’den çık ve kaydı durdur",
            Open => "Kayıt klasörünü aç",
            Desktop => {
                if app.settings.desktop {
                    "Oyun ve masaüstü"
                } else {
                    "Yalnızca oyunlar"
                }
            }
            Nav(page) if p.collapsed => NAV
                .iter()
                .find(|row| row.0 == page)
                .map(|row| row.1)
                .unwrap_or(""),
            Info => "Küçültünce topluluk kapanır. Klip kaydı devam eder.",
            Estimate(_) => "Eski kliplerde eleme, bitişten 5 sn önce kabul edilir.",
            Retry(_) => "Kapağı yeniden yükle",
            _ => return,
        });
        let Some(Hit(Area(x, y, w, h), _)) = self.hits.iter().find(|hit| hit.1 == a) else {
            return;
        };
        let width = tip.chars().count() as i32 * 7 + 30;
        let (tx, ty) = if *x < 210 {
            (x + w + 7, *y)
        } else {
            ((*x).min(WIDTH - width - 10), y + h + 4)
        };
        self.panel(Area(tx, ty, width, 32), 7, FIELD, 0x535766);
        self.text(Area(tx, ty, width, 32), tip, 13, 500, INK, DT_CENTER)
    }
    fn dropdown(&mut self, m: &Menu) {
        let total = m.choices.len();
        let rows = total.min(14);
        let h = rows as i32 * 32 + 12 + if total > 14 { 34 } else { 0 };
        let x = m.x;
        let w = match m.action {
            Source(_) => 470,
            Account | Card(_) => 194,
            Sort => 156,
            GameFilter => 220,
            _ => 254,
        };
        let y = (m.y + 40).min(664 - h).max(60);
        self.hits.clear();
        self.hit(Area(0, 0, WIDTH, HEIGHT), Dismiss);
        self.panel(Area(x, y, w, h), 9, 0x2c2e36, 0x565b68);
        for (row, (idx, name)) in m
            .choices
            .iter()
            .enumerate()
            .skip(m.offset)
            .take(rows)
            .enumerate()
        {
            let r = Area(x + 6, y + 6 + row as i32 * 32, w - 12, 32);
            let hot = self.hit(r, Pick(idx));
            if hot {
                self.block(r, 6, 0x414450);
            }
            let sel = Some(idx) == m.current;
            self.text(
                Area(x + 17, r.1, w - 51, 32),
                name,
                14,
                500,
                if sel { ACCENT } else { INK },
                0,
            );
            if sel {
                self.icon(Area(x + w - 39, r.1, 30, 32), "\u{e73e}", 14, ACCENT);
            }
        }
        if total > 14 {
            self.button(
                Area(x + 7, y + h - 37, w / 2 - 10, 30),
                Scroll(-1),
                self.t("Önceki"),
                false,
            );
            self.button(
                Area(x + w / 2 + 2, y + h - 37, w / 2 - 9, 30),
                Scroll(1),
                self.t("Sonraki"),
                false,
            );
        }
    }
    fn footer(&self, app: &App, p: &Panel) {
        self.block(Area(210, 673, 846, 1), 0, EDGE);
        {
            let sound = if !app.audio_ok() {
                self.t("Ses aygıtını kontrol et").to_string()
            } else {
                let n = app.settings.sources.iter().flatten().count();
                crate::i18n::audio_count(self.lang, n)
            };
            let enc = app.active_encoder.unwrap_or("NVENC");
            let mode = crate::i18n::encoder_mode(
                self.lang,
                enc,
                app.settings.profile == crate::app::Profile::LowGpu,
            );
            self.text(
                Area(241, 693, 420, 29),
                &format!("{mode}   •   H.264   •   {sound}"),
                13,
                500,
                if app.audio_ok() { SUB } else { RED },
                0,
            );
            self.text(
                Area(646, 693, 379, 29),
                &crate::i18n::footer_hotkey_hint(self.lang, &p.shortcut, &p.record_key),
                13,
                500,
                SUB,
                DT_RIGHT,
            );
        }
    }
}
pub fn paint(
    target: HDC,
    app: &App,
    p: &Panel,
    hover: Option<Action>,
    dpi: i32,
    icon: HICON,
) -> Vec<Hit> {
    unsafe {
        let dc = CreateCompatibleDC(target);
        let (w, h) = (scale(WIDTH, dpi), scale(HEIGHT, dpi));
        let buffer = CreateCompatibleBitmap(target, w, h);
        let old = SelectObject(dc, buffer);
        SetBkMode(dc, TRANSPARENT as i32);
        let mut c = Canvas {
            dc,
            dpi,
            lang: app.settings.lang,
            hover,
            hits: Vec::new(),
        };
        c.block(Area(0, 0, WIDTH, HEIGHT), 0, BG);
        if let Some(viewer) = p.social.as_ref().and_then(|s| s.viewer.as_ref()) {
            c.youtube(viewer);
        } else if let Some(player) = &p.player {
            c.playback(
                app,
                player,
                p.pointer,
                p.social.as_ref().map(|s| s.video_title.as_str()),
            );
        } else {
            c.shell(app, p, icon);
            match p.page {
                Page::Library => c.gallery(app, &p.library, &p.shortcut),
                Page::Social => {
                    if let Some(s) = p.social.as_ref() {
                        c.community(s)
                    }
                }
                Page::Capture => c.capture(app, p),
                Page::Sound => c.sound(app),
                Page::Games => c.games(app),
            }
            c.footer(app, p);
            let feedback = p
                .social
                .as_ref()
                .and_then(|s| {
                    if s.busy() {
                        Some((s.loading.as_str(), ACCENT))
                    } else if !s.message.is_empty() {
                        Some((s.message.as_str(), ACCENT))
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    app.message
                        .as_ref()
                        .map(|(msg, err, _)| (msg.as_str(), if *err { RED } else { GREEN }))
                });
            if let Some((msg, col)) = feedback {
                c.text(Area(241, 674, 784, 21), msg, 13, 500, col, 0);
            }
            c.tips(p, app);
            if let Some(menu) = &p.menu {
                c.dropdown(menu);
            }
        }
        let cut = scale(p.cut, dpi);
        BitBlt(target, 0, 0, w - cut, h, dc, cut, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(buffer);
        DeleteDC(dc);
        c.hits
    }
}

#[cfg(test)]
#[test]
fn native_navigation() -> anyhow::Result<()> {
    let root = std::env::temp_dir().join(format!("rewin-render-{}", rewin_social::secret()));
    let mut app = App::load(root.clone())?;
    app.recent = (0..10)
        .map(|i| crate::app::Recent {
            path: format!("CS2 - Klip 2026-01-{i}.mp4").into(),
            time: std::time::UNIX_EPOCH,
            size: 1837000000,
        })
        .collect();
    let mut p = Panel {
        shortcut: "F8".into(),
        record_key: "Ctrl+F10".into(),
        ..Default::default()
    };
    p.library.update(&app.recent);
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = WIDTH;
        info.bmiHeader.biHeight = HEIGHT;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut pixels = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
        assert!(!bmp.is_null());
        let old = SelectObject(dc, bmp);
        let icon = LoadIconW(null_mut(), IDI_APPLICATION);
        for cut in [0, 144] {
            p.cut = cut;
            p.collapsed = cut != 0;
            p.library.scroll = 0;
            let hits = paint(dc, &app, &p, Some(Recent(0)), 96, icon);
            let at = |x, y| hits.iter().rev().find(|z| z.contains(x, y)).map(|z| z.1);
            assert_eq!(at(250, 30), Some(Quality));
            assert_eq!(at(470, 246), Some(Card(0)));
            assert_eq!(at(181, 36), Some(Collapse));
            assert_eq!(at(175, 120), Some(Nav(Page::Library)));
            assert_eq!(at(578, 184), Some(Search));
            p.menu = Some(Menu {
                action: Quality,
                current: None,
                choices: vec!["Çözünürlük".into(), "Kare hızı".into()],
                x: 240,
                y: 20,
                offset: 0,
                file: None,
            });
            let menu_hits = paint(dc, &app, &p, None, 96, icon);
            assert!(
                menu_hits
                    .iter()
                    .any(|hit| hit.1 == Pick(0) && hit.contains(260, 80))
            );
            assert!(!menu_hits.iter().any(|hit| matches!(hit.1, Recent(_))));
            p.menu = None;
            p.library.scroll = 115;
            let hits = paint(dc, &app, &p, None, 96, icon);
            assert!(
                hits.iter()
                    .filter(|hit| matches!(hit.1, Recent(_)))
                    .all(|hit| hit.0.1 >= 223 && hit.0.1 + hit.0.3 <= 658)
            );
        }
        // Verify Capture page profile controls and dismissible low-GPU hint hit regions.
        p.cut = 0;
        p.collapsed = false;
        p.page = Page::Capture;
        app.low_gpu_hint = Some("Düşük VRAM algılandı.".into());
        let hits = paint(dc, &app, &p, None, 96, icon);
        let at = |x, y| hits.iter().rev().find(|z| z.contains(x, y)).map(|z| z.1);
        assert_eq!(at(820, 110), Some(LangMenu));
        assert_eq!(
            at(800, 195),
            Some(ProfileMode(crate::app::Profile::Standard))
        );
        assert_eq!(at(930, 195), Some(ProfileMode(crate::app::Profile::LowGpu)));
        assert_eq!(at(910, 656), Some(EnableLowGpu));
        assert_eq!(at(980, 656), Some(DismissLowGpuHint));
        for lang in crate::i18n::Lang::ALL {
            app.settings.lang = lang;
            p.page = Page::Library;
            let _ = paint(dc, &app, &p, None, 96, icon);
            p.page = Page::Capture;
            let hits = paint(dc, &app, &p, None, 96, icon);
            assert!(hits.iter().any(|h| h.1 == LangMenu));
        }
        p.page = Page::Capture;
        app.settings.lang = crate::i18n::Lang::Tr;
        app.settings.profile = crate::app::Profile::LowGpu;
        app.low_gpu_hint = None;
        let low_hits = paint(dc, &app, &p, None, 96, icon);
        assert!(low_hits.iter().any(|h| h.1 == LowPresetMenu));
        assert!(
            !low_hits
                .iter()
                .any(|h| h.1 == Resolution || h.1 == Fps || h.1 == Rate)
        );
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
    }
    std::fs::remove_dir(&root)?;
    Ok(())
}
