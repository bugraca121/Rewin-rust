use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    #[default]
    Tr,
    En,
    De,
    Ru,
    Ja,
}

impl Lang {
    pub const ALL: [Self; 5] = [Self::Tr, Self::En, Self::De, Self::Ru, Self::Ja];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Tr => "Türkçe",
            Self::En => "English",
            Self::De => "Deutsch",
            Self::Ru => "Русский",
            Self::Ja => "日本語",
        }
    }

    pub const fn ui_font(self) -> &'static str {
        match self {
            Self::Ja => "Yu Gothic UI",
            _ => "Segoe UI",
        }
    }
}

/// Zero-allocation lookup keyed by the original Turkish UI string.
/// Unknown strings (e.g. dynamic game names or backend errors) pass through unchanged.
pub fn t(lang: Lang, key: &str) -> &str {
    if lang == Lang::Tr {
        return key;
    }
    macro_rules! m {
        ($en:expr, $de:expr, $ru:expr, $ja:expr) => {
            match lang {
                Lang::Tr => key,
                Lang::En => $en,
                Lang::De => $de,
                Lang::Ru => $ru,
                Lang::Ja => $ja,
            }
        };
    }
    match key {
        // Sidebar sections & navigation
        "İÇERİK" => m!("CONTENT", "INHALTE", "КОНТЕНТ", "コンテンツ"),
        "AYARLAR" => m!("SETTINGS", "EINSTELLUNGEN", "НАСТРОЙКИ", "設定"),
        "HIZLI AYARLAR" => m!(
            "QUICK SETTINGS",
            "SCHNELLZUGRIFF",
            "БЫСТРЫЕ",
            "クイック設定"
        ),
        "Kütüphanem" => m!("Library", "Bibliothek", "Библиотека", "ライブラリ"),
        "Topluluk" => m!("Community", "Community", "Сообщество", "コミュニティ"),
        "Klip ve kayıt" => m!(
            "Clips & capture",
            "Clips & Aufnahme",
            "Клипы и запись",
            "クリップと録画"
        ),
        "Ses kaynakları" => m!(
            "Audio sources",
            "Audioquellen",
            "Источники звука",
            "オーディオ"
        ),
        "Oyunlar" => m!("Games", "Spiele", "Игры", "ゲーム"),
        "Yakalama modu" => m!(
            "Capture mode",
            "Aufnahmemodus",
            "Режим захвата",
            "キャプチャモード"
        ),
        "Oyun ve masaüstü" => m!(
            "Game & desktop",
            "Spiel & Desktop",
            "Игра и рабочий стол",
            "ゲームとデスクトップ"
        ),
        "Yalnızca oyunlar" => m!("Games only", "Nur Spiele", "Только игры", "ゲームのみ"),
        "Tampon hazır" => m!(
            "Buffer ready",
            "Puffer bereit",
            "Буфер готов",
            "バッファ準備完了"
        ),
        "Tampon doluyor" => m!(
            "Buffering",
            "Puffer lädt",
            "Буферизация",
            "バッファリング中"
        ),
        "Klasörü aç" => m!(
            "Open folder",
            "Ordner öffnen",
            "Открыть папку",
            "フォルダを開く"
        ),
        "Rewin’den çık" | "Rewin'den çık" => m!(
            "Quit Rewin",
            "Rewin beenden",
            "Выйти из Rewin",
            "Rewinを終了"
        ),

        // App status titles
        "Oyun" => m!("Game", "Spiel", "Игра", "ゲーム"),
        "Masaüstü" => m!("Desktop", "Desktop", "Рабочий стол", "デスクトップ"),
        "Yakalama hatası" => m!(
            "Capture error",
            "Aufnahmefehler",
            "Ошибка захвата",
            "キャプチャエラー"
        ),
        "Oyun arka planda" => m!(
            "Game in background",
            "Spiel im Hintergrund",
            "Игра в фоне",
            "ゲームはバックグラウンド"
        ),
        "Oyun bekleniyor" => m!(
            "Waiting for game",
            "Warte auf Spiel",
            "Ожидание игры",
            "ゲーム待機中"
        ),
        "Kayıtta" => m!("Recording", "Aufnahme", "Идёт запись", "録画中"),
        "Tampon açık" => m!(
            "Buffer active",
            "Puffer aktiv",
            "Буфер активен",
            "バッファ有効"
        ),

        // Top bar
        "Doğal" => m!("Native", "Nativ", "Родное", "ネイティブ"),
        "Doğal çözünürlük" => m!(
            "Native resolution",
            "Native Auflösung",
            "Родное разрешение",
            "ネイティブ解像度"
        ),
        "Düşük GPU" => m!("Low GPU", "Niedrige GPU", "Низкая GPU", "低GPU"),
        "Tam kayıt" => m!("Record", "Aufnehmen", "Запись", "録画"),
        "Kaydı bitir" => m!(
            "Stop recording",
            "Aufnahme stoppen",
            "Остановить запись",
            "録画を停止"
        ),
        "Klip al" => m!("Save clip", "Clip speichern", "Сохранить клип", "クリップ"),
        "Klip" => m!("Clip", "Clip", "Клип", "クリップ"),
        "Düşük GPU Modu'na geç" => m!(
            "Switch to Low-GPU Mode",
            "Zu Niedrig-GPU-Modus wechseln",
            "Перейти в режим низкой GPU",
            "低GPUモードに切替"
        ),
        "Standart moda geç" => m!(
            "Switch to Standard mode",
            "Zu Standardmodus wechseln",
            "Перейти в стандартный режим",
            "標準モードに切替"
        ),

        // Library
        "Tümü" => m!("All", "Alle", "Все", "すべて"),
        "Klipler" => m!("Clips", "Clips", "Клипы", "クリップ"),
        "Tam kayıtlar" => m!("Recordings", "Aufnahmen", "Записи", "フル録画"),
        "Video ara" => m!("Search clips", "Videos suchen", "Поиск видео", "動画を検索"),
        "Tüm oyunlar" => m!("All games", "Alle Spiele", "Все игры", "すべてのゲーム"),
        "Diğer" => m!("Other", "Sonstige", "Другие", "その他"),
        "En yeni" => m!("Newest", "Neueste", "Новые", "新しい順"),
        "En büyük" => m!("Largest", "Größte", "Крупные", "サイズ順"),
        "En uzun" => m!("Longest", "Längste", "Длинные", "長さ順"),
        "Süreler okunuyor…" => m!(
            "Reading durations…",
            "Dauern werden gelesen…",
            "Чтение длительности…",
            "再生時間を取得中…"
        ),
        "Bu bilgisayarda" => m!("On this PC", "Auf diesem PC", "На этом ПК", "このPC内"),
        "Burada henüz video yok" => m!(
            "No videos here yet",
            "Hier gibt es noch keine Videos",
            "Здесь пока нет видео",
            "まだ動画がありません"
        ),
        "Aramayı veya oyun filtresini değiştir." => m!(
            "Try changing the search or game filter.",
            "Suche oder Spielfilter anpassen.",
            "Измените поиск или фильтр игр.",
            "検索やゲームフィルタを変更してください。"
        ),
        "Tam kayıt düğmesiyle ilk videonu kaydet." => m!(
            "Use the Record button to capture your first video.",
            "Nutze die Aufnahmetaste für dein erstes Video.",
            "Нажмите «Запись», чтобы сохранить первое видео.",
            "録画ボタンで最初の動画を録画できます。"
        ),
        "Tahmini" => m!("Estimated", "Geschätzt", "Оценка", "推定"),
        "Paylaş" => m!("Share", "Teilen", "Поделиться", "共有"),
        "Klasörde göster" => m!(
            "Show in folder",
            "Im Ordner anzeigen",
            "Показать в папке",
            "フォルダで表示"
        ),

        // Player
        "−5 sn" => m!("−5s", "−5 s", "−5 с", "−5秒"),
        "+5 sn" => m!("+5s", "+5 s", "+5 с", "+5秒"),
        "Eski otomatik klipte son eleme zamanı tahminidir. İşareti silip doğru anda ekleyebilirsin." =>
        {
            m!(
                "Legacy auto clips estimate the last kill. Delete and re-add it at the exact moment.",
                "Ältere Auto-Clips schätzen den letzten Kill. Lösche und setze die Marke neu.",
                "В старых авто-клипах время фрага оценочное. Удалите и поставьте метку заново.",
                "旧自動クリップのキル時刻は推定です。削除して正確な位置に追加できます。"
            )
        }
        "Boşluk   Oynat / duraklat         ←  →   5 saniye atla         Esc   Kütüphaneye dön" =>
        {
            m!(
                "Space   Play / pause         ←  →   Skip 5s         Esc   Back to library",
                "Leertaste   Start / Pause         ←  →   5 s springen         Esc   Zurück",
                "Пробел   Пуск / пауза         ←  →   ±5 с         Esc   В библиотеку",
                "Space   再生/一時停止         ←  →   5秒スキップ         Esc   ライブラリへ戻る"
            )
        }
        "Elemeler" => m!("Eliminations", "Eliminierungen", "Фраги", "キル"),
        "Eleme işareti yok" => m!(
            "No kill markers",
            "Keine Marken",
            "Нет меток",
            "キルマーカーなし"
        ),
        "Bu klipte paylaşılmış" => m!(
            "No markers were shared",
            "Keine Marken für diesen",
            "В этом клипе нет",
            "このクリップには"
        ),
        "bir işaret yok." => m!(
            "with this clip.",
            "Clip geteilt.",
            "общих меток.",
            "共有マーカーがありません。"
        ),
        "Videoyu duraklatıp" => m!(
            "Pause the video to",
            "Video pausieren, um",
            "Поставьте на паузу,",
            "動画を一時停止して"
        ),
        "işaret ekleyebilirsin." => m!(
            "add a marker.",
            "eine Marke zu setzen.",
            "чтобы добавить метку.",
            "マーカーを追加できます。"
        ),
        "Elle" => m!("Manual", "Manuell", "Вручную", "手動"),
        "Topluluğa dön" => m!(
            "Back to feed",
            "Zurück zur Community",
            "К сообществу",
            "コミュニティへ戻る"
        ),

        // Capture page
        "Oyunlarda yakalama otomatik başlar. Görüntü kaynağı seçilen ekranın tamamıdır." =>
        {
            m!(
                "Capture starts automatically in games and records the entire selected display.",
                "Die Aufnahme startet automatisch im Spiel und erfasst den gewählten Bildschirm.",
                "Захват запускается автоматически в играх и пишет выбранный экран целиком.",
                "ゲーム中は自動でキャプチャを開始し、選択した画面全体を記録します。"
            )
        }
        "Performans profili" => m!(
            "Performance profile",
            "Leistungsprofil",
            "Профиль производительности",
            "パフォーマンス"
        ),
        "Eski/düşük GPU için H.264 + NV12 ve hafif kuyruk ayarları." => m!(
            "H.264 + NV12 and lighter queues for older or low-VRAM GPUs.",
            "H.264 + NV12 und leichtere Warteschlangen für schwache GPUs.",
            "H.264 + NV12 и лёгкие очереди для старых и слабых GPU.",
            "低VRAM/旧GPU向けのH.264 + NV12と軽量キュー設定。"
        ),
        "Mevcut varsayılan kalite ve manuel çözünürlük/FPS ayarları." => m!(
            "Default quality with manual resolution, FPS, and bitrate controls.",
            "Standardqualität mit manueller Auflösung, FPS und Bitrate.",
            "Стандартное качество с ручной настройкой разрешения, FPS и битрейта.",
            "解像度・FPS・ビットレートを手動設定する標準品質。"
        ),
        "Standart" => m!("Standard", "Standard", "Стандарт", "標準"),
        "Klip tuşu" => m!(
            "Clip hotkey",
            "Clip-Hotkey",
            "Клавиша клипа",
            "クリップキー"
        ),
        "Tuşa ya da tuş kombinasyonuna basarak değiştir." => m!(
            "Click and press any key or shortcut to change.",
            "Klicken und Taste oder Kombination drücken.",
            "Нажмите и выберите клавишу или сочетание.",
            "クリックしてキーまたは組み合わせを押してください。"
        ),
        "Bir tuşa bas…   Esc iptal" => m!(
            "Press a key…   Esc cancels",
            "Taste drücken…   Esc bricht ab",
            "Нажмите клавишу…   Esc — отмена",
            "キーを押してください…   Escで中止"
        ),
        "Klip süresi" => m!(
            "Clip duration",
            "Clip-Länge",
            "Длительность клипа",
            "クリップ長"
        ),
        "Elle ve otomatik kaydedilen klipler için 1–300 saniye." => m!(
            "1–300 seconds for manual and automatic clips.",
            "1–300 Sekunden für manuelle und automatische Clips.",
            "1–300 секунд для ручных и автоклипов.",
            "手動・自動クリップの長さ (1〜300秒)。"
        ),
        "Özel süre gir…" => m!(
            "Custom duration…",
            "Eigene Länge…",
            "Своя длина…",
            "カスタム長さ…"
        ),
        "Ekran" => m!("Display", "Bildschirm", "Экран", "ディスプレイ"),
        "Oyununu oynadığın monitörü seç." => m!(
            "Choose the monitor where you play games.",
            "Wähle den Monitor, auf dem du spielst.",
            "Выберите монитор для игр.",
            "ゲームを表示するモニターを選択してください。"
        ),
        "Kalite hedefi" => m!(
            "Quality target",
            "Qualitätsziel",
            "Профиль качества",
            "品質プリセット"
        ),
        "Donanım kodlayıcı yükünü sınırlayan hazır profiller." => m!(
            "Preset targets designed to limit encoder and VRAM load.",
            "Feste Profile für geringere Encoder- und VRAM-Last.",
            "Пресеты для снижения нагрузки на кодировщик и VRAM.",
            "エンコーダとVRAMの負荷を抑えるプリセット。"
        ),
        "Kodlayıcı ve ses" => m!(
            "Encoder & audio",
            "Encoder & Audio",
            "Кодировщик и звук",
            "エンコーダと音声"
        ),
        "Otomatik fallback: NVENC → AMF → QSV → x264 · ~112 kbps AAC." => m!(
            "Auto fallback: NVENC → AMF → QSV → x264 · ~112 kbps AAC.",
            "Auto-Fallback: NVENC → AMF → QSV → x264 · ~112 kbps AAC.",
            "Резерв: NVENC → AMF → QSV → x264 · ~112 кбит/с AAC.",
            "自動フォールバック: NVENC → AMF → QSV → x264 · ~112 kbps AAC"
        ),
        "Otomatik" => m!("Auto", "Auto", "Авто", "自動"),
        "Çözünürlük" => m!("Resolution", "Auflösung", "Разрешение", "解像度"),
        "Doğal çözünürlük en az işlemci gücünü kullanır." => m!(
            "Native resolution uses the lowest CPU overhead.",
            "Native Auflösung benötigt am wenigsten CPU-Leistung.",
            "Родное разрешение меньше всего нагружает CPU.",
            "ネイティブ解像度が最もCPU負荷が低くなります。"
        ),
        "Kare hızı" => m!("Frame rate", "Bildrate", "Частота кадров", "フレームレート"),
        "Yüksek FPS daha fazla GPU gücü gerektirir." => m!(
            "Higher FPS requires more GPU resources.",
            "Höhere FPS brauchen mehr GPU-Leistung.",
            "Более высокий FPS требует больше ресурсов GPU.",
            "高FPSはより多くのGPU性能を必要とします。"
        ),
        "Video bit hızı" => m!(
            "Video bitrate",
            "Videobitrate",
            "Битрейт видео",
            "ビットレート"
        ),
        "Daha yüksek değer, daha fazla ayrıntı ve daha büyük dosya." => m!(
            "Higher values keep more detail and produce larger files.",
            "Höhere Werte liefern mehr Details und größere Dateien.",
            "Выше значение — больше деталей и крупнее файл.",
            "高いほど高画質になり、ファイルサイズが大きくなります。"
        ),
        "Aç" => m!("Enable", "Aktivieren", "Включить", "有効化"),
        "Kapat" => m!("Dismiss", "Schließen", "Скрыть", "閉じる"),
        "Profil veya görüntü ayarını değiştirdiğinde klip geçmişi yeniden dolmaya başlar." =>
        {
            m!(
                "Changing profile or video settings restarts the replay buffer.",
                "Profil- oder Videoänderungen starten den Puffer neu.",
                "Смена профиля или видео перезапускает буфер повторов.",
                "プロファイルや映像設定を変更するとバッファは再開始されます。"
            )
        }

        // Audio page
        "Çıkışları ve mikrofonu ayrı seç. Açık kaynaklar videoda tek stereo ses izinde birleşir." =>
        {
            m!(
                "Pick outputs and mic separately. Enabled sources mix into one stereo track.",
                "Ausgänge und Mikrofon getrennt wählen. Alle werden zu einer Stereospur gemischt.",
                "Выберите выходы и микрофон отдельно. Они сводятся в одну стереодорожку.",
                "出力とマイクを個別に選択。有効な音源は1つのステレオトラックに統合されます。"
            )
        }
        "Sistem ve oyun sesi" => m!(
            "System & game audio",
            "System- & Spielsound",
            "Системный звук и игры",
            "システムとゲーム音声"
        ),
        "İkinci çıkış" => m!(
            "Second output",
            "Zweiter Ausgang",
            "Второй выход",
            "第2出力"
        ),
        "Mikrofon" => m!("Microphone", "Mikrofon", "Микрофон", "マイク"),
        "Gürültü engelleme" => m!(
            "Noise suppression",
            "Rauschunterdrückung",
            "Шумоподавление",
            "ノイズ抑制"
        ),
        "Kapalı" => m!("Off", "Aus", "Выкл", "オフ"),
        "Hafif" => m!("Light", "Leicht", "Лёгкое", "軽量"),
        "RNNoise · Yüksek" => m!(
            "RNNoise · High",
            "RNNoise · Hoch",
            "RNNoise · Выс.",
            "RNNoise · 高"
        ),
        "Windows varsayılanı" => m!(
            "Windows default",
            "Windows-Standard",
            "По умолчанию",
            "Windows 既定"
        ),
        "Bilgisayarın çaldığı sesleri kaydet." => m!(
            "Record audio playing on your computer.",
            "Auf dem PC wiedergegebenen Ton aufnehmen.",
            "Записывать звук с компьютера.",
            "PCで再生中の音声を録音します。"
        ),
        "Örneğin sesli sohbet başka bir aygıttaysa onu seç." => m!(
            "For example, select a separate device used for voice chat.",
            "Wähle z. B. ein eigenes Gerät für Sprachchat.",
            "Например, выберите отдельное устройство для голосового чата.",
            "例: ボイスチャット用の別デバイスを選択できます。"
        ),
        "Sesini de eklemek için bir mikrofon seç." => m!(
            "Select a microphone to include your voice.",
            "Wähle ein Mikrofon, um deine Stimme aufzunehmen.",
            "Выберите микрофон для записи голоса.",
            "自分の声を録音するにはマイクを選択してください。"
        ),
        "Yakalama başlayınca seviye burada görünür." => m!(
            "Level meter activates once capture starts.",
            "Der Pegel erscheint, sobald die Aufnahme läuft.",
            "Индикатор уровня появится при запуске захвата.",
            "キャプチャ開始後にレベルが表示されます。"
        ),
        "Gürültü engelleme yalnızca mikrofon açıkken çalışır. Oyun ve sohbet seslerini etkilemez." =>
        {
            m!(
                "Noise suppression applies only to the microphone, never game or chat audio.",
                "Rauschunterdrückung gilt nur für das Mikrofon, nicht für Spiel oder Chat.",
                "Шумоподавление действует только на микрофон, не на игру или чат.",
                "ノイズ抑制はマイクのみに適用され、ゲーム音や通話音には影響しません。"
            )
        }
        "Mikrofon sesi filtrelenmeden kaydedilir." => m!(
            "Microphone audio is recorded unfiltered.",
            "Mikrofonton wird ungefiltert aufgenommen.",
            "Звук микрофона записывается без фильтрации.",
            "マイク音声をフィルタなしで録音します。"
        ),
        "Hafif mod düşük işlemci yüküyle fan sesi ve sürekli arka plan gürültüsünü azaltır." =>
        {
            m!(
                "Light mode reduces fans and steady noise with low CPU usage (WebRTC).",
                "Leichter Modus mindert Lüfter- und Dauergeräusche mit wenig CPU (WebRTC).",
                "Лёгкий режим подавляет гул и шум вентиляторов с малой нагрузкой на CPU (WebRTC).",
                "軽量モードは低CPU負荷でファン音や定常ノイズを低減します (WebRTC)。"
            )
        }
        "RNNoise konuşmayı arka plan gürültüsünden ayırır. Hafif moda göre daha fazla işlemci kullanır." =>
        {
            m!(
                "RNNoise isolates speech from background noise (uses more CPU than Light).",
                "RNNoise trennt Sprache vom Hintergrund (mehr CPU als Leicht).",
                "RNNoise отделяет речь от фона (выше нагрузка на CPU, чем у лёгкого).",
                "RNNoiseは背景雑音から音声を分離します (軽量よりCPU負荷高)。"
            )
        }

        // Games page
        "Tanınan oyunlarda klipler otomatik hazırlanır. Yeni bir oyun için çalışan .exe dosyasını ekle." =>
        {
            m!(
                "Recognized games buffer automatically. Add a running .exe for custom games.",
                "Erkannte Spiele werden automatisch erkannt. Füge eine .exe hinzu.",
                "Известные игры определяются сами. Добавьте .exe для своих игр.",
                "対応ゲームを自動検出します。追加のゲームは実行中の .exe を選んでください。"
            )
        }
        "Oyun kapanınca klip al" => m!(
            "Clip on game exit",
            "Clip bei Spielende",
            "Клип при выходе из игры",
            "ゲーム終了時にクリップ"
        ),
        "CS2 eleme klipleri" => m!(
            "CS2 kill clips",
            "CS2-Kill-Clips",
            "Клипы фрагов CS2",
            "CS2 キルクリップ"
        ),
        "Eleme anlarını işaretle ve peş peşe elemeleri tek klipte topla." => m!(
            "Mark live kills and group rapid eliminations into one clip.",
            "Kills live markieren und schnelle Serien in einem Clip bündeln.",
            "Отмечать фраги и объединять серии убийств в один клип.",
            "キル時刻を記録し、連続キルを1つのクリップにまとめます。"
        ),
        "Özel oyunlar" => m!(
            "Custom games",
            "Eigene Spiele",
            "Свои игры",
            "カスタムゲーム"
        ),
        "Listeden çıkarmak için aynı .exe dosyasını tekrar seç." => m!(
            "Pick the same .exe again to remove it from the list.",
            "Dieselbe .exe erneut wählen, um sie zu entfernen.",
            "Выберите тот же .exe ещё раз, чтобы удалить из списка.",
            "同じ .exe を再度選択するとリストから削除されます。"
        ),
        "Oyun ekle veya çıkar" => m!(
            "Add or remove game",
            "Spiel hinzufügen/entfernen",
            "Добавить / убрать игру",
            "ゲームの追加・削除"
        ),
        "Eklediğin oyunlar" => m!(
            "Added games",
            "Hinzugefügte Spiele",
            "Добавленные игры",
            "追加済みゲーム"
        ),
        "Özel oyun yok. CS2, Fortnite, Valorant ve diğer tanınan oyunlar hazır." => m!(
            "No custom games. CS2, Fortnite, Valorant, and 44 more are built in.",
            "Keine eigenen Spiele. CS2, Fortnite, Valorant u. v. m. sind integriert.",
            "Своих игр нет. CS2, Fortnite, Valorant и ещё 44 игры уже встроены.",
            "カスタムゲームはありません。CS2・Fortnite・Valorantなど47作品を内蔵しています。"
        ),

        // Tooltips & footer
        "Menüyü genişlet" => m!(
            "Expand menu",
            "Menü ausklappen",
            "Развернуть меню",
            "メニューを展開"
        ),
        "Menüyü daralt" => m!(
            "Collapse menu",
            "Menü einklappen",
            "Свернуть меню",
            "メニューを折畳む"
        ),
        "Sistem tepsisine gizle" => m!(
            "Hide to system tray",
            "In Infobereich minimieren",
            "Свернуть в трей",
            "トレイに格納"
        ),
        "Görev çubuğuna küçült" => {
            m!("Minimize to taskbar", "Minimieren", "Свернуть", "最小化")
        }
        "Rewin’den çık ve kaydı durdur" => m!(
            "Quit Rewin and stop capture",
            "Rewin beenden und stoppen",
            "Закрыть Rewin и запись",
            "Rewinを終了して録画停止"
        ),
        "Kayıt klasörünü aç" => m!(
            "Open recordings folder",
            "Aufnahmeordner öffnen",
            "Открыть папку записей",
            "録画フォルダを開く"
        ),
        "Küçültünce topluluk kapanır. Klip kaydı devam eder." => m!(
            "Community closes when minimized; clipping continues.",
            "Community schließt beim Minimieren; Clips laufen weiter.",
            "Сообщество закрывается при сворачивании; запись идёт.",
            "最小化するとコミュニティは閉じますが録画は続きます。"
        ),
        "Eski kliplerde eleme, bitişten 5 sn önce kabul edilir." => m!(
            "Legacy clips estimate the kill 5s before the end.",
            "Ältere Clips schätzen den Kill 5 s vor dem Ende.",
            "В старых клипах фраг ставится за 5 с до конца.",
            "旧クリップでは終了5秒前を推定キル時刻とします。"
        ),
        "Kapağı yeniden yükle" => m!(
            "Reload thumbnail",
            "Vorschau neu laden",
            "Обновить обложку",
            "サムネイルを再読込"
        ),
        "Ses aygıtını kontrol et" => m!(
            "Check audio device",
            "Audiogerät prüfen",
            "Проверьте аудио",
            "音声デバイスを確認"
        ),
        "Sessiz kayıt" => m!("No audio", "Ohne Ton", "Без звука", "無音録画"),
        "Önceki" => m!("Prev", "Zurück", "Назад", "前へ"),
        "Sonraki" => m!("Next", "Weiter", "Далее", "次へ"),
        "Rewin'i aç" => m!("Open Rewin", "Rewin öffnen", "Открыть Rewin", "Rewinを開く"),

        // Community & YouTube UI
        "‹   Topluluk" => m!(
            "‹   Community",
            "‹   Community",
            "‹   Сообщество",
            "‹   コミュニティ"
        ),
        "YouTube’da aç" => m!(
            "Open on YouTube",
            "Auf YouTube öffnen",
            "Открыть на YouTube",
            "YouTubeで開く"
        ),
        "Giriş yap" => m!("Sign in", "Anmelden", "Войти", "ログイン"),
        "Profilim" => m!("My profile", "Mein Profil", "Мой профиль", "プロフィール"),
        "Çıkış yap" => m!("Sign out", "Abmelden", "Выйти", "ログアウト"),
        "Rewin'e katıl" => m!(
            "Join Rewin",
            "Bei Rewin anmelden",
            "Войти в Rewin",
            "Rewinに参加"
        ),
        "Kliplerini paylaş, oyuncuları takip et ve her bilgisayardan hesabına eriş." => m!(
            "Share clips, follow players, and access your account from any PC.",
            "Teile Clips, folge Spielern und greife von jedem PC auf dein Konto zu.",
            "Делитесь клипами, подписывайтесь на игроков и заходите с любого ПК.",
            "クリップを共有し、プレイヤーをフォローしてどのPCからもアクセスできます。"
        ),
        "Kullanıcı adı    ·    3–22 karakter, İngilizce harf, rakam veya alt çizgi" => m!(
            "Username    ·    3–22 chars (a–z, 0–9, _)",
            "Benutzername    ·    3–22 Zeichen (a–z, 0–9, _)",
            "Имя    ·    3–22 символа (a–z, 0–9, _)",
            "ユーザー名    ·    3〜22文字 (小文字英数字・_)"
        ),
        "Parola    ·    En az 10 karakter" => m!(
            "Password    ·    At least 10 characters",
            "Passwort    ·    Mindestens 10 Zeichen",
            "Пароль    ·    Минимум 10 символов",
            "パスワード    ·    10文字以上"
        ),
        "Kullanıcı adın herkese görünür. Parola sıfırlama henüz yok. Parolanı güvenle sakla." =>
        {
            m!(
                "Your username is public. Password reset isn't available yet — save it safely.",
                "Dein Name ist öffentlich. Passwort-Reset fehlt noch — sicher speichern.",
                "Имя видно всем. Сброса пароля пока нет — сохраните его надёжно.",
                "ユーザー名は公開されます。パスワードリセットは未対応のため安全に保管してください。"
            )
        }
        "Hesap aç" => m!(
            "Create account",
            "Konto erstellen",
            "Создать аккаунт",
            "アカウント作成"
        ),
        "YouTube klibi paylaş" => m!(
            "Share YouTube clip",
            "YouTube-Clip teilen",
            "Поделиться клипом YouTube",
            "YouTubeクリップを共有"
        ),
        "Doğrudan yükle" => m!(
            "Direct upload",
            "Direkt hochladen",
            "Прямая загрузка",
            "直接アップロード"
        ),
        "Bağlantı yapıştır" => m!(
            "Paste link",
            "Link einfügen",
            "Вставить ссылку",
            "リンクを貼付"
        ),
        "Dosyayı göster" => m!("Show file", "Datei zeigen", "Показать файл", "ファイル表示"),
        "YouTube bağını kes" => m!(
            "Disconnect YouTube",
            "YouTube trennen",
            "Отключить YouTube",
            "YouTube連携解除"
        ),
        "Daha önce yüklediğin bir videoyu veya Shorts bağlantısını paylaş." => m!(
            "Share a YouTube video or Shorts link you already uploaded.",
            "Teile ein bereits hochgeladenes YouTube-Video oder Shorts.",
            "Поделитесь ссылкой на уже загруженное видео или Shorts.",
            "アップロード済みのYouTube動画やShortsのリンクを共有します。"
        ),
        "Video başlığı" => m!(
            "Video title",
            "Videotitel",
            "Название видео",
            "動画タイトル"
        ),
        "Rewin başlığı   ·   Boş bırakırsan YouTube başlığı kullanılır" => m!(
            "Rewin title   ·   Leave blank to use the YouTube title",
            "Rewin-Titel   ·   Leer lassen für YouTube-Titel",
            "Название в Rewin   ·   Пусто = название YouTube",
            "Rewinタイトル   ·   空欄ならYouTubeのタイトルを使用"
        ),
        "YouTube açıklaması   ·   İsteğe bağlı" => m!(
            "YouTube description   ·   Optional",
            "YouTube-Beschreibung   ·   Optional",
            "Описание YouTube   ·   Необязательно",
            "YouTube説明文   ·   任意"
        ),
        "YouTube bağlantısı" => m!(
            "YouTube link",
            "YouTube-Link",
            "Ссылка YouTube",
            "YouTubeリンク"
        ),
        "Liste dışı" => m!("Unlisted", "Nicht gelistet", "По ссылке", "限定公開"),
        "Herkese açık" => m!("Public", "Öffentlich", "Открытый", "公開"),
        "Gizli" => m!("Private", "Privat", "Приватный", "非公開"),
        "✓   Rewin’de de paylaş" => m!(
            "✓   Also share on Rewin",
            "✓   Auch auf Rewin teilen",
            "✓   Также в Rewin",
            "✓   Rewinにも共有"
        ),
        "Yalnızca YouTube’a yükle" => m!(
            "YouTube only",
            "Nur YouTube",
            "Только YouTube",
            "YouTubeのみ"
        ),
        "Liste dışı videoyu bağlantıyı alan herkes izleyebilir." => m!(
            "Anyone with an Unlisted link can watch the video.",
            "Jeder mit dem Link kann nicht gelistete Videos ansehen.",
            "Видео по ссылке может смотреть любой, у кого есть ссылка.",
            "限定公開動画はリンクを知っている全員が視聴できます。"
        ),
        "Gizli video yalnızca YouTube’a yüklenir." => m!(
            "Private videos are uploaded to YouTube only.",
            "Private Videos werden nur auf YouTube hochgeladen.",
            "Приватные видео загружаются только на YouTube.",
            "非公開動画はYouTubeのみにアップロードされます。"
        ),
        "Video YouTube kanalında herkese açık olur." => m!(
            "This video will be public on your YouTube channel.",
            "Dieses Video ist öffentlich auf deinem Kanal sichtbar.",
            "Видео станет открытым на вашем канале YouTube.",
            "この動画はYouTubeチャンネルに公開されます。"
        ),
        "Rewin’de tüm üyeler videoyu, başlığı ve varsa eleme zamanlarını görür." => m!(
            "All Rewin members will see the video, title, and any kill markers.",
            "Alle Rewin-Mitglieder sehen Video, Titel und Kill-Marken.",
            "Все участники Rewin увидят видео, название и метки фрагов.",
            "全Rewinメンバーが動画・タイトル・キルマーカーを閲覧できます。"
        ),
        "Rewin akışında paylaşım yapılmaz." => m!(
            "Not posted to the Rewin feed.",
            "Wird nicht im Rewin-Feed gepostet.",
            "Не публикуется в ленте Rewin.",
            "Rewinフィードには投稿されません。"
        ),
        "Bu ekrandan ayrılmak işlemi durdurur." => m!(
            "Leaving this screen stops the upload.",
            "Verlassen dieser Seite stoppt den Upload.",
            "Выход с экрана прервёт загрузку.",
            "この画面を離れるとアップロードが中断されます。"
        ),
        "YouTube bağlı   ·   Orijinal MP4" => m!(
            "YouTube linked   ·   Original MP4",
            "YouTube verbunden   ·   Original-MP4",
            "YouTube подключён   ·   Исходный MP4",
            "YouTube連携済   ·   元のMP4"
        ),
        "Bağlamak için Google’da izin ver." => m!(
            "Authorize in Google to connect.",
            "Bei Google autorisieren, um zu verbinden.",
            "Разрешите доступ в Google.",
            "Googleで許可して連携してください。"
        ),
        "Vazgeç" => m!("Cancel", "Abbrechen", "Отмена", "キャンセル"),
        "YouTube’u bağla" | "YouTube bağla" => m!(
            "Connect YouTube",
            "YouTube verbinden",
            "Подключить YouTube",
            "YouTube連携"
        ),
        "Yükle ve paylaş" => m!(
            "Upload & share",
            "Hochladen & teilen",
            "Загрузить и поделиться",
            "送信して共有"
        ),
        "YouTube’a yükle" => m!(
            "Upload to YouTube",
            "Auf YouTube hochladen",
            "Загрузить на YouTube",
            "YouTubeに送信"
        ),
        "Studio’da Liste dışı veya Herkese açık seç ve yerleştirmeye izin ver." => m!(
            "Choose Unlisted or Public in Studio and allow embedding.",
            "Wähle in Studio Nicht gelistet oder Öffentlich und erlaube Einbetten.",
            "В Studio выберите «По ссылке» или «Открытый» и разрешите встраивание.",
            "Studioで限定公開または公開を選び、埋め込みを許可してください。"
        ),
        "Tüm üyeler bağlantıyı görebilir. Liste dışı videoyu bağlantıyı alan herkes izleyebilir." =>
        {
            m!(
                "All members can see the link. Anyone with an Unlisted link can watch it.",
                "Alle Mitglieder sehen den Link. Jeder mit Link kann ihn ansehen.",
                "Все участники видят ссылку. По ней видео доступно любому.",
                "全メンバーがリンクを閲覧でき、限定公開動画はリンク保持者全員が視聴できます。"
            )
        }
        "Eleme zamanları seçtiğin yerel klipten alınır. Aynı videonun bağlantısını kullan." =>
        {
            m!(
                "Markers come from your local clip — paste the matching video link.",
                "Marken stammen vom lokalen Clip — nutze den passenden Videolink.",
                "Метки берутся из локального клипа — вставьте ссылку на это же видео.",
                "マーカーはローカルクリップから取得されます。同じ動画のリンクを使用してください。"
            )
        }
        "Yalnızca paylaşma hakkın olan videoları ekle." => m!(
            "Only add videos you have permission to share.",
            "Füge nur Videos hinzu, die du teilen darfst.",
            "Добавляйте только видео, которыми имеете право делиться.",
            "共有権限のある動画のみ追加してください。"
        ),
        "Rewin’de paylaş" => m!(
            "Share on Rewin",
            "Auf Rewin teilen",
            "Опубликовать в Rewin",
            "Rewinで共有"
        ),
        "‹  Geri" => m!("‹  Back", "‹  Zurück", "‹  Назад", "‹  戻る"),
        "Keşfet" => m!("Explore", "Entdecken", "Обзор", "見つける"),
        "Takip ettiklerim" => m!("Following", "Folge ich", "Подписки", "フォロー中"),
        "Bağlantıyı kes" => m!("Disconnect", "Trennen", "Отключить", "連携解除"),
        "Takibi bırak" => m!("Unfollow", "Entfolgen", "Отписаться", "フォロー解除"),
        "Takip et" => m!("Follow", "Folgen", "Подписаться", "フォロー"),
        "+ YouTube linki" => m!(
            "+ YouTube link",
            "+ YouTube-Link",
            "+ Ссылка YouTube",
            "+ YouTubeリンク"
        ),
        "+  Klip seç" => m!(
            "+  Pick clip",
            "+  Clip wählen",
            "+  Выбрать клип",
            "+  クリップ選択"
        ),
        "Yorumlar" => m!("Comments", "Kommentare", "Комментарии", "コメント"),
        "Paylaşımı kaldır" => m!(
            "Remove post",
            "Beitrag entfernen",
            "Удалить пост",
            "投稿を削除"
        ),
        "İlk yorumu sen yaz." => m!(
            "Be the first to comment.",
            "Schreibe den ersten Kommentar.",
            "Оставьте первый комментарий.",
            "最初のコメントを書いてみましょう。"
        ),
        "Yorum yap" => m!("Post", "Senden", "Отправить", "投稿"),
        "Akış yükleniyor…" => m!(
            "Loading feed…",
            "Feed wird geladen…",
            "Загрузка ленты…",
            "フィード読込中…"
        ),
        "Takip akışın boş" => m!(
            "Your following feed is empty",
            "Dein Feed ist leer",
            "Лента подписок пуста",
            "フォロー中の投稿がありません"
        ),
        "Keşfet’te bir oyuncunun adına tıklayıp onu takip edebilirsin." => m!(
            "Click a player's name in Explore to follow them.",
            "Klicke unter Entdecken auf einen Namen, um zu folgen.",
            "Нажмите на имя игрока в «Обзоре», чтобы подписаться.",
            "「見つける」でプレイヤー名をクリックするとフォローできます。"
        ),
        "Henüz paylaşım yok" => m!(
            "No posts yet",
            "Noch keine Beiträge",
            "Пока нет публикаций",
            "まだ投稿がありません"
        ),
        "İlk klibini paylaş" => m!(
            "Share your first clip",
            "Teile deinen ersten Clip",
            "Поделитесь первым клипом",
            "最初のクリップを共有"
        ),
        "Kütüphanede Paylaş’a tıkla veya bir YouTube bağlantısı ekle." => m!(
            "Click Share in Library or paste a YouTube link.",
            "Klicke in der Bibliothek auf Teilen oder füge einen Link ein.",
            "Нажмите «Поделиться» в библиотеке или добавьте ссылку YouTube.",
            "ライブラリで共有を押すか、YouTubeリンクを追加してください。"
        ),
        "Akışı yenile" => m!("Refresh feed", "Aktualisieren", "Обновить", "更新"),

        // Dialogs, errors & notifications
        "Kayıt tamamlanıyor…" => m!(
            "Finalizing recording…",
            "Aufnahme wird beendet…",
            "Завершение записи…",
            "録画を終了しています…"
        ),
        "Tam ekran kaydı başladı" => m!(
            "Full recording started",
            "Aufnahme gestartet",
            "Начата полная запись",
            "フル録画を開始しました"
        ),
        "Klip hazırlanıyor…" => m!(
            "Saving clip…",
            "Clip wird erstellt…",
            "Сохранение клипа…",
            "クリップを保存中…"
        ),
        "Diske yazılamıyor. Tam kayıt durdu." => m!(
            "Cannot write to disk. Recording stopped.",
            "Schreibfehler. Aufnahme gestoppt.",
            "Ошибка записи на диск. Запись остановлена.",
            "ディスクに書き込めません。録画を停止しました。"
        ),
        "Bir oyun aç veya masaüstü kaydını etkinleştir." => m!(
            "Open a game or enable desktop capture.",
            "Spiel öffnen oder Desktop-Aufnahme aktivieren.",
            "Откройте игру или включите захват экрана.",
            "ゲームを開くかデスクトップ録画を有効にしてください。"
        ),
        "Henüz görüntü yok" => m!(
            "No video buffered yet",
            "Noch kein Video im Puffer",
            "Буфер пока пуст",
            "まだ映像がありません"
        ),
        "Kaydetme sürüyor. Biraz bekle." => m!(
            "Save in progress. Please wait.",
            "Speichern läuft. Kurz warten.",
            "Идёт сохранение. Подождите.",
            "保存中です。しばらくお待ちください。"
        ),
        "Değişikliğin uygulanması için CS2'yi yeniden aç." => m!(
            "Restart CS2 to apply the change.",
            "CS2 neu starten, um die Änderung anzuwenden.",
            "Перезапустите CS2 для применения.",
            "変更を反映するにはCS2を再起動してください。"
        ),
        "CS2 bağlantı noktası 38942 kullanılıyor." => m!(
            "CS2 port 38942 is already in use.",
            "CS2-Port 38942 ist bereits belegt.",
            "Порт CS2 38942 уже занят.",
            "CS2ポート38942は使用中です。"
        ),
        "Tekrarlayan kare gecikmesi/hatası görüldü. İstersen Düşük GPU Modu'nu dene." => {
            m!(
                "Repeated capture stalls detected. Try Low-GPU Mode.",
                "Wiederholte Hänger erkannt. Niedrig-GPU-Modus testen.",
                "Частые сбои захвата. Попробуйте режим низкой GPU.",
                "キャプチャ遅延が続いています。低GPUモードをお試しください。"
            )
        }
        "Önce tam kaydı bitir." => m!(
            "Stop the active recording first.",
            "Zuerst die Aufnahme beenden.",
            "Сначала остановите запись.",
            "先に録画を停止してください。"
        ),
        "Görüntü ve ses aygıtlarını değiştirmek için tam kaydı bitir." => m!(
            "Stop recording before changing video/audio devices.",
            "Aufnahme beenden, um Geräte zu ändern.",
            "Остановите запись перед сменой устройств.",
            "映像・音声デバイスを変更するには録画を停止してください。"
        ),
        "Görüntü ayarlarını değiştirmek için tam kaydı bitir." => m!(
            "Stop recording before changing video settings.",
            "Aufnahme beenden, um Video zu ändern.",
            "Остановите запись перед сменой видео.",
            "映像設定を変更するには録画を停止してください。"
        ),
        "Profili değiştirmek için önce tam kaydı bitir." => m!(
            "Stop recording before changing the profile.",
            "Aufnahme beenden, um das Profil zu wechseln.",
            "Остановите запись перед сменой профиля.",
            "プロファイルを変更するには録画を停止してください。"
        ),
        "Bu çıkış zaten seçili." => m!(
            "That output device is already selected.",
            "Dieser Ausgang ist bereits gewählt.",
            "Этот выход уже выбран.",
            "その出力デバイスは既に選択されています。"
        ),
        "Bu kısayol kullanımda. Başka bir tuş seç." => m!(
            "That hotkey is in use. Pick another key.",
            "Hotkey bereits belegt. Andere Taste wählen.",
            "Клавиша занята. Выберите другую.",
            "そのキーは使用中です。別のキーを選んでください。"
        ),
        "Ctrl + F10 tam kayda ayrıldı. Farklı bir tuş seç." => m!(
            "Ctrl+F10 is reserved for full recording.",
            "Strg+F10 ist für die Aufnahme reserviert.",
            "Ctrl+F10 занята для полной записи.",
            "Ctrl+F10はフル録画用に予約されています。"
        ),
        "1 ile 300 arasında bir süre gir." => m!(
            "Enter a duration between 1 and 300 seconds.",
            "Gib einen Wert zwischen 1 und 300 s ein.",
            "Введите длительность от 1 до 300 с.",
            "1〜300秒の間で入力してください。"
        ),
        "Paylaşım ve yorumları Rewin'den kaldırılsın mı? YouTube'daki video ve bilgisayarındaki klip korunur." =>
        {
            m!(
                "Remove this post and its comments from Rewin? The YouTube video and local clip will remain.",
                "Beitrag und Kommentare aus Rewin entfernen? YouTube-Video und lokaler Clip bleiben erhalten.",
                "Удалить пост и комментарии из Rewin? Видео на YouTube и локальный клип сохранятся.",
                "投稿とコメントをRewinから削除しますか？YouTube動画とローカルクリップは保持されます。"
            )
        }
        "Rewin'in CS2 bağlantı dosyası kaldırılsın mı?" => m!(
            "Remove Rewin's CS2 integration config file?",
            "Rewins CS2-Integrationsdatei entfernen?",
            "Удалить файл интеграции Rewin для CS2?",
            "RewinのCS2連携ファイルを削除しますか？"
        ),
        "CS2 ayar klasörüne gamestate_integration_rewin.cfg eklensin mi?\n\nCS2 maç istatistiklerini bu bilgisayardaki Rewin'e iletir. Otomatik klipler için oyun algılama açık olmalı." =>
        {
            m!(
                "Add gamestate_integration_rewin.cfg to your CS2 config folder?\n\nCS2 sends match events locally to Rewin. Keep game detection enabled for auto clips.",
                "gamestate_integration_rewin.cfg in den CS2-Ordner schreiben?\n\nCS2 sendet Matchdaten lokal an Rewin. Spielerkennung muss aktiv sein.",
                "Добавить gamestate_integration_rewin.cfg в папку настроек CS2?\n\nCS2 передаёт события матча локально в Rewin.",
                "CS2設定フォルダに gamestate_integration_rewin.cfg を追加しますか？\n\nCS2の試合情報がローカルでRewinに送信されます。"
            )
        }
        "Rewin • Topluluk" => m!(
            "Rewin • Community",
            "Rewin • Community",
            "Rewin • Сообщество",
            "Rewin • コミュニティ"
        ),
        "Rewin • CS2" => m!("Rewin • CS2", "Rewin • CS2", "Rewin • CS2", "Rewin • CS2"),
        _ => key,
    }
}

pub fn seconds(lang: Lang, n: usize) -> String {
    match lang {
        Lang::Tr => format!("{n} saniye"),
        Lang::En => format!("{n} seconds"),
        Lang::De => format!("{n} Sekunden"),
        Lang::Ru => format!("{n} сек"),
        Lang::Ja => format!("{n}秒"),
    }
}

pub fn sec_short(lang: Lang, n: usize) -> String {
    match lang {
        Lang::Tr => format!("{n} sn"),
        Lang::En => format!("{n} s"),
        Lang::De => format!("{n} s"),
        Lang::Ru => format!("{n} с"),
        Lang::Ja => format!("{n}秒"),
    }
}

pub fn buffer_progress(lang: Lang, cur: usize, goal: usize) -> String {
    match lang {
        Lang::Tr => format!("{cur}/{goal} sn"),
        Lang::En => format!("{cur}/{goal} s"),
        Lang::De => format!("{cur}/{goal} s"),
        Lang::Ru => format!("{cur}/{goal} с"),
        Lang::Ja => format!("{cur}/{goal}秒"),
    }
}

pub fn last_seconds(lang: Lang, n: usize) -> String {
    match lang {
        Lang::Tr => format!("Son {n} sn"),
        Lang::En => format!("Last {n}s"),
        Lang::De => format!("Letzte {n} s"),
        Lang::Ru => format!("Посл. {n} с"),
        Lang::Ja => format!("直近 {n}秒"),
    }
}

pub fn monitor(lang: Lang, n: u32) -> String {
    match lang {
        Lang::Tr => format!("Ekran {n}"),
        Lang::En => format!("Display {n}"),
        Lang::De => format!("Monitor {n}"),
        Lang::Ru => format!("Экран {n}"),
        Lang::Ja => format!("画面 {n}"),
    }
}

pub fn stop_record(lang: Lang, secs: u64) -> String {
    let (m, s) = (secs / 60, secs % 60);
    match lang {
        Lang::Tr => format!("Bitir {m}:{s:02}"),
        Lang::En => format!("Stop {m}:{s:02}"),
        Lang::De => format!("Stopp {m}:{s:02}"),
        Lang::Ru => format!("Стоп {m}:{s:02}"),
        Lang::Ja => format!("停止 {m}:{s:02}"),
    }
}

pub fn video_count(lang: Lang, total: usize) -> String {
    match lang {
        Lang::Tr => format!("{total} video"),
        Lang::En => format!("{total} videos"),
        Lang::De => format!("{total} Videos"),
        Lang::Ru => format!("{total} видео"),
        Lang::Ja => format!("{total} 本"),
    }
}

pub fn press_for_clip(lang: Lang, seconds: usize, key: &str) -> String {
    match lang {
        Lang::Tr => format!("Son {seconds} saniyeyi kaydetmek için {key} tuşuna bas."),
        Lang::En => format!("Press {key} to save the last {seconds} seconds."),
        Lang::De => format!("Drücke {key}, um die letzten {seconds} Sekunden zu speichern."),
        Lang::Ru => format!("Нажмите {key}, чтобы сохранить последние {seconds} с."),
        Lang::Ja => format!("{key} を押すと直近 {seconds}秒を保存します。"),
    }
}

pub fn exit_clip_desc(lang: Lang, seconds: usize) -> String {
    match lang {
        Lang::Tr => format!("Oyun bittiğinde son {seconds} saniyeyi sakla."),
        Lang::En => format!("Save the last {seconds} seconds when a game exits."),
        Lang::De => format!("Letzte {seconds} Sekunden beim Beenden speichern."),
        Lang::Ru => format!("Сохранять последние {seconds} с при выходе из игры."),
        Lang::Ja => format!("ゲーム終了時に直近 {seconds}秒を保存します。"),
    }
}

pub fn audio_count(lang: Lang, n: usize) -> String {
    if n == 0 {
        return t(lang, "Sessiz kayıt").into();
    }
    match lang {
        Lang::Tr => format!("{n} ses kaynağı"),
        Lang::En => {
            if n == 1 {
                "1 audio source".into()
            } else {
                format!("{n} audio sources")
            }
        }
        Lang::De => {
            if n == 1 {
                "1 Audioquelle".into()
            } else {
                format!("{n} Audioquellen")
            }
        }
        Lang::Ru => format!("Аудио: {n}"),
        Lang::Ja => format!("音声 {n}件"),
    }
}

pub fn footer_hotkey_hint(lang: Lang, clip: &str, rec: &str) -> String {
    match lang {
        Lang::Tr => format!("{clip}   Klip     ·     {rec}   Tam kayıt"),
        Lang::En => format!("{clip}   Clip     ·     {rec}   Record"),
        Lang::De => format!("{clip}   Clip     ·     {rec}   Aufnahme"),
        Lang::Ru => format!("{clip}   Клип     ·     {rec}   Запись"),
        Lang::Ja => format!("{clip}   クリップ     ·     {rec}   録画"),
    }
}

pub fn custom_duration_input(lang: Lang, val: &str) -> String {
    match lang {
        Lang::Tr => format!("{val}▏ sn   ·   Enter ile kaydet"),
        Lang::En => format!("{val}▏ s   ·   Enter to save"),
        Lang::De => format!("{val}▏ s   ·   Enter zum Speichern"),
        Lang::Ru => format!("{val}▏ с   ·   Enter — сохранить"),
        Lang::Ja => format!("{val}▏ 秒   ·   Enterで保存"),
    }
}

pub fn kill_badge(lang: Lang, count: u64) -> String {
    match lang {
        Lang::Tr => format!("{count} eleme"),
        Lang::En => {
            if count == 1 {
                "1 kill".into()
            } else {
                format!("{count} kills")
            }
        }
        Lang::De => {
            if count == 1 {
                "1 Kill".into()
            } else {
                format!("{count} Kills")
            }
        }
        Lang::Ru => format!("{count} фраг."),
        Lang::Ja => format!("{count} キル"),
    }
}

pub fn mark_title(lang: Lang, index: usize, count: u32) -> String {
    if count == 1 {
        match lang {
            Lang::Tr => format!("Eleme {}", index + 1),
            Lang::En => format!("Kill {}", index + 1),
            Lang::De => format!("Kill {}", index + 1),
            Lang::Ru => format!("Фраг {}", index + 1),
            Lang::Ja => format!("キル {}", index + 1),
        }
    } else {
        kill_badge(lang, u64::from(count))
    }
}

pub fn add_mark(lang: Lang, clock: &str) -> String {
    match lang {
        Lang::Tr => format!("+  Eleme ekle   ·   {clock}"),
        Lang::En => format!("+  Add kill   ·   {clock}"),
        Lang::De => format!("+  Kill setzen   ·   {clock}"),
        Lang::Ru => format!("+  Метка   ·   {clock}"),
        Lang::Ja => format!("+  キル追加   ·   {clock}"),
    }
}

pub fn followers(lang: Lang, followers: u64, following: u64) -> String {
    match lang {
        Lang::Tr => format!("{followers} takipçi · {following} takip"),
        Lang::En => format!("{followers} followers · {following} following"),
        Lang::De => format!("{followers} Follower · {following} gefolgt"),
        Lang::Ru => format!("{followers} подп. · {following} след."),
        Lang::Ja => format!("フォロワー {followers} · フォロー {following}"),
    }
}

pub fn low_vram_hint(lang: Lang, vram_mb: u64) -> String {
    let gb = vram_mb as f64 / 1024.0;
    match lang {
        Lang::Tr => {
            format!("Düşük VRAM ({gb:.1} GB) algılandı. İstersen Düşük GPU Modu'nu deneyebilirsin.")
        }
        Lang::En => format!("Low VRAM ({gb:.1} GB) detected. You can try Low-GPU Mode."),
        Lang::De => format!("Wenig VRAM ({gb:.1} GB) erkannt. Niedrig-GPU-Modus verfügbar."),
        Lang::Ru => format!("Мало VRAM ({gb:.1} ГБ). Можно включить режим низкой GPU."),
        Lang::Ja => format!("低VRAM ({gb:.1} GB) を検出。低GPUモードを試せます。"),
    }
}

pub fn encoder_mode(lang: Lang, enc: &str, low: bool) -> String {
    if low {
        format!("{enc} ({})", t(lang, "Düşük GPU"))
    } else {
        enc.to_owned()
    }
}

pub fn saved(lang: Lang, name: &str) -> String {
    match lang {
        Lang::Tr => format!("Kaydedildi  •  {name}"),
        Lang::En => format!("Saved  •  {name}"),
        Lang::De => format!("Gespeichert  •  {name}"),
        Lang::Ru => format!("Сохранено  •  {name}"),
        Lang::Ja => format!("保存しました  •  {name}"),
    }
}

pub fn save_error(lang: Lang, err: &str) -> String {
    match lang {
        Lang::Tr => format!("Kayıt hatası  •  {err}"),
        Lang::En => format!("Save error  •  {err}"),
        Lang::De => format!("Speicherfehler  •  {err}"),
        Lang::Ru => format!("Ошибка сохранения  •  {err}"),
        Lang::Ja => format!("保存エラー  •  {err}"),
    }
}

pub fn new_hotkey(lang: Lang, key: &str) -> String {
    match lang {
        Lang::Tr => format!("Yeni klip tuşu   {key}"),
        Lang::En => format!("New clip hotkey   {key}"),
        Lang::De => format!("Neuer Clip-Hotkey   {key}"),
        Lang::Ru => format!("Новая клавиша   {key}"),
        Lang::Ja => format!("新しいクリップキー   {key}"),
    }
}

pub fn game_list_change(lang: Lang, name: &str, added: bool) -> String {
    match (lang, added) {
        (Lang::Tr, true) => format!("{name} oyun listesine eklendi"),
        (Lang::Tr, false) => format!("{name} listeden çıkarıldı"),
        (Lang::En, true) => format!("{name} added to games list"),
        (Lang::En, false) => format!("{name} removed from games list"),
        (Lang::De, true) => format!("{name} zur Spieleliste hinzugefügt"),
        (Lang::De, false) => format!("{name} aus der Spieleliste entfernt"),
        (Lang::Ru, true) => format!("{name} добавлена в список игр"),
        (Lang::Ru, false) => format!("{name} удалена из списка игр"),
        (Lang::Ja, true) => format!("{name} をゲーム一覧に追加しました"),
        (Lang::Ja, false) => format!("{name} をゲーム一覧から削除しました"),
    }
}

pub fn hotkey_in_use(lang: Lang, key: &str) -> String {
    match lang {
        Lang::Tr => format!("{key} kullanımda. Yeni bir klip tuşu seç."),
        Lang::En => format!("{key} is in use. Pick another clip hotkey."),
        Lang::De => format!("{key} ist belegt. Wähle einen anderen Hotkey."),
        Lang::Ru => format!("{key} занята. Выберите другую клавишу."),
        Lang::Ja => format!("{key} は使用中です。別のキーを選択してください。"),
    }
}

pub fn resolution_label(lang: Lang, height: u32, full: bool) -> String {
    if height == 0 {
        t(
            lang,
            if full {
                "Doğal çözünürlük"
            } else {
                "Doğal"
            },
        )
        .into()
    } else {
        format!("{height}p")
    }
}

pub fn quality_menu_items(lang: Lang, res: &str, fps: u32, rate: u32) -> Vec<String> {
    vec![
        format!("{}    ·    {res}", t(lang, "Çözünürlük")),
        format!("{}    ·    {fps} FPS", t(lang, "Kare hızı")),
        format!("{}    ·    {rate} Mbps", t(lang, "Video bit hızı")),
        t(lang, "Düşük GPU Modu'na geç").into(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_languages_translate_core_labels() {
        for key in [
            "Kütüphanem",
            "Topluluk",
            "Klip ve kayıt",
            "Ses kaynakları",
            "Oyunlar",
            "Performans profili",
            "Düşük GPU",
            "Klip al",
            "Tam kayıt",
            "Rewin’den çık",
            "Gürültü engelleme",
            "Oyun kapanınca klip al",
            "Giriş yap",
            "YouTube klibi paylaş",
        ] {
            for lang in Lang::ALL {
                let val = t(lang, key);
                assert!(!val.is_empty(), "empty translation for {lang:?} / {key}");
                if lang != Lang::Tr && key != "Standart" {
                    assert_ne!(val, key, "untranslated key for {lang:?} / {key}");
                }
            }
        }
        assert_eq!(Lang::Ja.ui_font(), "Yu Gothic UI");
        assert_eq!(Lang::En.ui_font(), "Segoe UI");
        assert_eq!(Lang::Ru.ui_font(), "Segoe UI");
    }
}
