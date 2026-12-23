use super::*;
use crate::social::{Act, Form, Social as Feed};
use rewin_social::{Post, Tab};

impl Canvas {
    fn cover(&mut self, a: Area, post: &Post, pixels: &[u8]) {
        let Area(x, y, w, h) = a;
        let hot = self.hit(a, Social(Act::Watch(post.id)));
        if pixels.len() == rewin_social::PREVIEW {
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = 160;
            info.bmiHeader.biHeight = -90;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 24;
            let src_h = (160 * h / w).min(90);
            unsafe {
                let old = SetStretchBltMode(self.dc, HALFTONE);
                StretchDIBits(
                    self.dc,
                    self.s(x),
                    self.s(y),
                    self.s(w),
                    self.s(h),
                    0,
                    (90 - src_h) / 2,
                    160,
                    src_h,
                    pixels.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
                SetStretchBltMode(self.dc, old);
            }
        } else {
            self.block(a, 6, 0x23242b);
            let retry = Area(x + w - 40, y + 6, 33, 30);
            let hot = self.hit(retry, Social(Act::Refresh));
            self.block(retry, 6, if hot { AMBER } else { BG });
            self.icon(retry, "\u{e72c}", 14, INK);
        }
        let btn = Area(x + w / 2 - 19, y + h / 2 - 19, 38, 38);
        self.block(btn, 19, if hot { ACCENT } else { BG });
        self.icon(btn, "\u{e768}", 16, if hot { DARK } else { INK });
        if post.youtube_id.is_some() {
            let tag = Area(x + 9, y + h - 30, 76, 23);
            self.block(tag, 5, BG);
            self.text(tag, "YouTube", 13, 600, INK, DT_CENTER);
        }
        if post.ms > 0 {
            let time = Area(x + w - 70, y + h - 30, 62, 23);
            self.block(time, 5, BG);
            self.text(
                time,
                &crate::player::clock(post.ms),
                13,
                600,
                INK,
                DT_CENTER,
            );
        }
        if !post.markers.is_empty() {
            let kills = post.markers.iter().map(|x| u64::from(x.1)).sum::<u64>();
            let b = Area(x + 9, y + 9, 84, 22);
            self.block(b, 5, BG);
            self.text(
                b,
                &crate::i18n::kill_badge(self.lang, kills),
                13,
                600,
                ACCENT,
                DT_CENTER,
            );
        }
    }
    fn reactions(&mut self, x: i32, y: i32, p: &Post) {
        for (dx, action, count, icon, selected) in [
            (
                0,
                Act::Like(p.id),
                p.likes,
                if p.liked { "\u{eb52}" } else { "\u{eb51}" },
                p.liked,
            ),
            (
                65,
                Act::Browse(Tab::Thread(p.id)),
                p.replies,
                "\u{e90a}",
                false,
            ),
        ] {
            let hot = self.hit(Area(x + dx, y, 63, 34), Social(action));
            let c = if selected {
                RED
            } else if hot {
                ACCENT
            } else {
                SUB
            };
            self.icon(Area(x + dx, y, 25, 34), icon, 16, c);
            self.text(
                Area(x + dx + 27, y, 36, 34),
                &count.to_string(),
                13,
                600,
                c,
                0,
            );
        }
    }
    pub(super) fn youtube(&mut self, v: &crate::youtube::Viewer) {
        self.block(Area(0, 0, WIDTH, 67), 0, RAIL);
        self.block(Area(0, 67, WIDTH, 1), 0, EDGE);
        self.button(Area(22, 14, 137, 39), Back, self.t("‹   Topluluk"), false);
        self.text(Area(183, 10, 579, 46), &v.title, 17, 600, INK, 0);
        self.button(
            Area(796, 14, 143, 39),
            Social(Act::External),
            self.t("YouTube’da aç"),
            false,
        );
        for (x, a, g) in [(958, Minimize, "\u{e921}"), (1002, Hide, "\u{e8bb}")] {
            let r = Area(x, 14, 39, 39);
            if self.hit(r, a) {
                self.block(r, 8, FIELD);
            }
            self.icon(r, g, 14, SUB);
        }
        self.text(Area(31, 315, 994, 64), v.state(), 16, 500, SUB, DT_CENTER);
    }
    pub(super) fn community(&mut self, s: &Feed) {
        use Act::*;
        let b = &s.board;
        self.text(Area(240, 83, 250, 43), self.t("Topluluk"), 28, 700, INK, 0);
        let info = Area(370, 90, 34, 32);
        let hot = self.hit(info, Info);
        self.icon(info, "\u{e946}", 16, if hot { ACCENT } else { SUB });
        if s.form == Form::None {
            if b.me.id == 0 {
                self.button(
                    Area(836, 89, 137, 35),
                    Social(Connect),
                    self.t("Giriş yap"),
                    false,
                )
            } else {
                let a = Area(769, 88, 203, 37);
                let hot = self.hit(a, Account);
                self.block(a, 9, if hot { FIELD } else { PANEL });
                self.block(Area(776, 93, 27, 27), 14, AMBER);
                self.text(
                    Area(776, 93, 27, 27),
                    &s.label().chars().take(1).collect::<String>().to_uppercase(),
                    14,
                    700,
                    ACCENT,
                    DT_CENTER,
                );
                self.text(Area(812, 88, 127, 37), s.label(), 14, 600, INK, 0);
                self.icon(Area(940, 88, 25, 37), "\u{e70d}", 12, SUB);
            }
            let a = Area(982, 89, 42, 35);
            if self.hit(a, Social(Act::Refresh)) {
                self.block(a, 7, FIELD)
            }
            self.icon(a, "\u{e72c}", 17, SUB)
        }
        if s.form == Form::Join {
            self.panel(Area(240, 155, 785, 443), 14, PANEL, EDGE);
            self.text(
                Area(271, 181, 720, 44),
                self.t("Rewin'e katıl"),
                25,
                700,
                INK,
                0,
            );
            self.text(
                Area(272, 227, 715, 33),
                self.t(
                    "Kliplerini paylaş, oyuncuları takip et ve her bilgisayardan hesabına eriş.",
                ),
                15,
                400,
                SUB,
                0,
            );
            self.text(
                Area(272, 281, 710, 34),
                self.t("Kullanıcı adı    ·    3–22 karakter, İngilizce harf, rakam veya alt çizgi"),
                14,
                600,
                ACCENT,
                0,
            );
            self.block(Area(271, 323, 722, 47), 8, FIELD);
            self.text(
                Area(272, 373, 712, 33),
                self.t("Parola    ·    En az 10 karakter"),
                14,
                600,
                ACCENT,
                0,
            );
            self.block(Area(271, 406, 722, 47), 8, FIELD);
            self.text(
                Area(272, 462, 712, 32),
                self.t("Kullanıcı adın herkese görünür. Parola sıfırlama henüz yok. Parolanı güvenle sakla."),
                14,
                400,
                SUB,
                0,
            );
            self.button(
                Area(270, 522, 149, 43),
                Nav(super::Page::Library),
                self.t("Kütüphanem"),
                false,
            );
            self.button(
                Area(677, 522, 151, 43),
                Social(Register),
                self.t("Hesap aç"),
                false,
            );
            self.button(
                Area(842, 522, 151, 43),
                Social(Join),
                self.t("Giriş yap"),
                true,
            );
            return;
        }
        if s.form == Form::Draft {
            self.panel(Area(240, 144, 785, 508), 14, PANEL, EDGE);
            self.text(
                Area(271, 159, 714, 47),
                self.t("YouTube klibi paylaş"),
                23,
                700,
                INK,
                0,
            );
            if let Some(path) = &s.draft {
                let label = path.file_name().unwrap_or_default().to_string_lossy();
                self.text(Area(272, 208, 692, 29), &label, 14, 600, SUB, 0);
                self.button(
                    Area(272, 245, 165, 36),
                    Social(Mode(true)),
                    self.t("Doğrudan yükle"),
                    s.automatic,
                );
                self.button(
                    Area(447, 245, 169, 36),
                    Social(Mode(false)),
                    self.t("Bağlantı yapıştır"),
                    !s.automatic,
                );
                self.button(
                    Area(628, 245, 154, 36),
                    Social(Reveal),
                    self.t("Dosyayı göster"),
                    false,
                );
                if !s.automatic {
                    self.button(
                        Area(795, 245, 198, 36),
                        Social(Studio),
                        "YouTube Studio",
                        false,
                    );
                } else if s.linked {
                    self.button(
                        Area(795, 245, 198, 36),
                        Social(GoogleUnlink),
                        self.t("YouTube bağını kes"),
                        false,
                    );
                }
            } else {
                self.text(
                    Area(272, 206, 714, 33),
                    self.t("Daha önce yüklediğin bir videoyu veya Shorts bağlantısını paylaş."),
                    15,
                    400,
                    SUB,
                    0,
                );
                self.button(
                    Area(272, 245, 176, 36),
                    Social(Studio),
                    "YouTube Studio",
                    false,
                );
            }
            self.text(
                Area(272, 285, 715, 30),
                self.t(if s.automatic {
                    "Video başlığı"
                } else {
                    "Rewin başlığı   ·   Boş bırakırsan YouTube başlığı kullanılır"
                }),
                14,
                600,
                ACCENT,
                0,
            );
            self.block(Area(271, 321, 722, 47), 8, FIELD);
            self.text(
                Area(272, 374, 715, 30),
                self.t(if s.automatic {
                    "YouTube açıklaması   ·   İsteğe bağlı"
                } else {
                    "YouTube bağlantısı"
                }),
                14,
                600,
                ACCENT,
                0,
            );
            self.block(Area(271, 406, 722, 47), 8, FIELD);
            if s.automatic {
                use crate::upload::Privacy::*;
                for (x, w, p, label) in [
                    (272, 131, Unlisted, "Liste dışı"),
                    (413, 151, Public, "Herkese açık"),
                    (574, 113, Private, "Gizli"),
                ] {
                    self.button(
                        Area(x, 468, w, 36),
                        Social(Visibility(p)),
                        self.t(label),
                        s.privacy == p,
                    );
                }
                let share = s.privacy != Private && s.feed;
                if s.privacy != Private {
                    self.button(
                        Area(702, 468, 291, 36),
                        Social(ToggleFeed),
                        self.t(if share {
                            "✓   Rewin’de de paylaş"
                        } else {
                            "Yalnızca YouTube’a yükle"
                        }),
                        share,
                    );
                }
                let hint = self.t(match s.privacy {
                    Unlisted => "Liste dışı videoyu bağlantıyı alan herkes izleyebilir.",
                    Private => "Gizli video yalnızca YouTube’a yüklenir.",
                    Public => "Video YouTube kanalında herkese açık olur.",
                });
                self.text(Area(272, 511, 721, 26), hint, 14, 500, INK, 0);
                self.text(
                    Area(272, 538, 721, 26),
                    self.t(if share {
                        "Rewin’de tüm üyeler videoyu, başlığı ve varsa eleme zamanlarını görür."
                    } else {
                        "Rewin akışında paylaşım yapılmaz."
                    }),
                    14,
                    400,
                    SUB,
                    0,
                );
                self.text(
                    Area(272, 579, 368, 38),
                    self.t(if s.busy() {
                        "Bu ekrandan ayrılmak işlemi durdurur."
                    } else if s.linked {
                        "YouTube bağlı   ·   Orijinal MP4"
                    } else {
                        "Bağlamak için Google’da izin ver."
                    }),
                    14,
                    500,
                    SUB,
                    0,
                );
                self.button(
                    Area(650, 578, 120, 42),
                    Social(Return),
                    self.t("Vazgeç"),
                    false,
                );
                self.button(
                    Area(781, 578, 212, 42),
                    Social(if s.linked { Publish } else { GoogleLink }),
                    if s.busy() {
                        s.loading.as_str()
                    } else if !s.linked {
                        self.t("YouTube’u bağla")
                    } else if share {
                        self.t("Yükle ve paylaş")
                    } else {
                        self.t("YouTube’a yükle")
                    },
                    true,
                );
                return;
            }
            self.text(
                Area(272, 462, 716, 29),
                self.t("Studio’da Liste dışı veya Herkese açık seç ve yerleştirmeye izin ver."),
                14,
                500,
                INK,
                0,
            );
            self.text(
                Area(272, 492, 715, 29),
                self.t("Tüm üyeler bağlantıyı görebilir. Liste dışı videoyu bağlantıyı alan herkes izleyebilir."),
                14,
                400,
                SUB,
                0,
            );
            self.text(
                Area(272, 522, 715, 29),
                self.t(if s.draft.is_some() {
                    "Eleme zamanları seçtiğin yerel klipten alınır. Aynı videonun bağlantısını kullan."
                } else {
                    "Yalnızca paylaşma hakkın olan videoları ekle."
                }),
                14,
                400,
                SUB,
                0,
            );
            self.button(
                Area(666, 578, 120, 42),
                Social(Return),
                self.t("Vazgeç"),
                false,
            );
            self.button(
                Area(797, 578, 196, 42),
                Social(Publish),
                if s.busy() {
                    s.loading.as_str()
                } else {
                    self.t("Rewin’de paylaş")
                },
                true,
            );
            return;
        }
        let detail = matches!(s.tab, Tab::Thread(_) | Tab::User(_));
        if detail {
            self.button(
                Area(240, 140, 101, 36),
                Social(Return),
                self.t("‹  Geri"),
                false,
            );
        } else {
            for (x, w, t, label) in [
                (240, 88, Tab::All, "Keşfet"),
                (337, 145, Tab::Following, "Takip ettiklerim"),
                (492, 94, Tab::Mine, "Profilim"),
            ] {
                let a = Area(x, 140, w, 36);
                let hot = self.hit(a, Social(Browse(t)));
                if hot || t == s.tab {
                    self.block(a, 18, if t == s.tab { AMBER } else { FIELD });
                }
                self.text(
                    a,
                    self.t(label),
                    14,
                    600,
                    if t == s.tab { ACCENT } else { INK },
                    DT_CENTER,
                );
            }
        }
        if matches!(s.tab, Tab::Mine | Tab::User(_)) {
            let p = &b.profile;
            let (x, w) = if detail { (356, 396) } else { (600, 160) };
            self.text(
                Area(x, 130, w, 27),
                &format!("@{}", p.name),
                15,
                600,
                INK,
                0,
            );
            self.text(
                Area(x, 154, w + 10, 28),
                &crate::i18n::followers(self.lang, p.followers as u64, p.following as u64),
                13,
                500,
                SUB,
                0,
            );
            if p.id == b.me.id {
                self.button(
                    Area(768, 140, 124, 36),
                    Social(if s.linked { GoogleUnlink } else { GoogleLink }),
                    self.t(if s.linked {
                        "Bağlantıyı kes"
                    } else {
                        "YouTube bağla"
                    }),
                    false,
                );
            } else {
                self.button(
                    Area(768, 140, 124, 36),
                    Social(Follow(p.id)),
                    self.t(if p.followed {
                        "Takibi bırak"
                    } else {
                        "Takip et"
                    }),
                    !p.followed,
                );
            }
        } else if !detail {
            self.button(
                Area(742, 140, 151, 36),
                Social(Link),
                self.t("+ YouTube linki"),
                false,
            );
            self.button(
                Area(903, 140, 121, 36),
                Nav(super::Page::Library),
                self.t("+  Klip seç"),
                true,
            );
        } else {
            self.text(Area(357, 140, 350, 36), self.t("Yorumlar"), 17, 600, INK, 0);
        }
        if s.page > 0 || b.more {
            let dx = if detail || s.tab == Tab::Mine {
                0
            } else {
                -285
            };
            self.text(
                Area(943 + dx, 140, 40, 36),
                &(s.page + 1).to_string(),
                14,
                600,
                SUB,
                DT_CENTER,
            );
            if s.page > 0 {
                self.button(
                    Area(903 + dx, 140, 38, 36),
                    Social(Act::Page(-1)),
                    "‹",
                    false,
                );
            }
            if b.more {
                self.button(
                    Area(985 + dx, 140, 38, 36),
                    Social(Act::Page(1)),
                    "›",
                    false,
                );
            }
        }
        if let Tab::Thread(_) = s.tab {
            if let Some(post) = b.posts.first() {
                self.panel(Area(240, 191, 785, 125), 10, PANEL, EDGE);
                self.cover(Area(248, 198, 198, 111), post, &s.images[0]);
                self.text(Area(465, 200, 545, 30), &post.title, 17, 600, INK, 0);
                self.link(Area(465, 233, 395, 30), post.user, &post.name);
                self.reactions(463, 267, post);
                if post.user == b.me.id {
                    self.button(
                        Area(846, 260, 162, 37),
                        Social(Delete(post.id)),
                        self.t("Paylaşımı kaldır"),
                        false,
                    );
                }
                if b.comments.is_empty() {
                    self.text(
                        Area(240, 400, 785, 60),
                        self.t("İlk yorumu sen yaz."),
                        17,
                        500,
                        SUB,
                        DT_CENTER,
                    );
                }
                for (i, c) in b.comments.iter().enumerate() {
                    let y = 325 + 54 * i as i32;
                    self.link(Area(242, y, 710, 22), c.user, &c.name);
                    self.text(Area(243, y + 21, 728, 26), &c.text, 14, 400, INK, 0);
                    if c.user == b.me.id || post.user == b.me.id {
                        let r = Area(983, y + 5, 40, 35);
                        let hot = self.hit(r, Social(Remove(c.id)));
                        self.icon(r, "\u{e74d}", 14, if hot { RED } else { SUB });
                    }
                }
                self.block(Area(240, 607, 650, 47), 9, FIELD);
                self.button(
                    Area(901, 607, 123, 47),
                    Social(Act::Comment),
                    self.t("Yorum yap"),
                    true,
                );
            }
            return;
        }
        if b.posts.is_empty() {
            self.panel(Area(240, 197, 784, 450), 16, PANEL, EDGE);
            self.icon(Area(240, 275, 784, 55), "\u{e8b2}", 39, ACCENT);
            let following = s.tab == Tab::Following;
            let (title, hint) = if s.busy() {
                ("Akış yükleniyor…", "")
            } else if following {
                (
                    "Takip akışın boş",
                    "Keşfet’te bir oyuncunun adına tıklayıp onu takip edebilirsin.",
                )
            } else if matches!(s.tab, Tab::User(_)) {
                ("Henüz paylaşım yok", "")
            } else {
                (
                    "İlk klibini paylaş",
                    "Kütüphanede Paylaş’a tıkla veya bir YouTube bağlantısı ekle.",
                )
            };
            self.text(
                Area(240, 341, 784, 45),
                self.t(title),
                23,
                700,
                INK,
                DT_CENTER,
            );
            self.text(
                Area(240, 389, 784, 41),
                self.t(hint),
                15,
                400,
                SUB,
                DT_CENTER,
            );
            if !s.busy() {
                self.button(
                    Area(448, 460, 175, 44),
                    if following {
                        Social(Browse(Tab::All))
                    } else {
                        Nav(super::Page::Library)
                    },
                    self.t(if following { "Keşfet" } else { "Kütüphanem" }),
                    true,
                );
                self.button(
                    Area(640, 460, 175, 44),
                    Social(Act::Refresh),
                    self.t("Akışı yenile"),
                    false,
                );
            }
        }
        for (i, (post, pixels)) in b.posts.iter().zip(&s.images).take(4).enumerate() {
            let x = 240 + (i % 2) as i32 * 400;
            let y = 193 + (i / 2) as i32 * 242;
            self.panel(Area(x, y, 385, 231), 10, PANEL, EDGE);
            self.cover(Area(x + 5, y + 5, 375, 153), post, pixels);
            let a = Area(x + 13, y + 161, 357, 30);
            let hot = self.hit(a, Social(Browse(Tab::Thread(post.id))));
            self.text(a, &post.title, 16, 600, if hot { ACCENT } else { INK }, 0);
            self.link(Area(x + 13, y + 191, 220, 32), post.user, &post.name);
            self.reactions(x + 245, y + 190, post);
        }
    }
    fn link(&mut self, a: Area, id: i64, name: &str) {
        let hot = self.hit(a, Social(Act::Browse(Tab::User(id))));
        self.text(
            a,
            &format!("@{name}"),
            14,
            600,
            if hot { INK } else { ACCENT },
            0,
        );
    }
}
