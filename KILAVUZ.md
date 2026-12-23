# Rewin 0.9.0

Windows 11 x64 beta kurulum paketi için [yayın kılavuzuna](release/YAYIN.md) bak. Kurulum, FFmpeg 9.0.2 Essentials sürümünü indirip doğrular. YouTube’a doğrudan yükleme Google test hesaplarıyla sınırlıdır.

Windows için Rust ile yazılmış oyun ve masaüstü kaydedicisi. Rewin açıldığında seçtiğin süre kadar görüntü tutmaya başlar. Kayıtlarını **Kütüphanem** bölümünde görürsün. Bir oyun klibine, masaüstü klibine veya tam kayda tıkladığında video Rewin'in içinde açılır.

## Menü ve kütüphane

- Sol üstteki ok menüyü daraltır. Simgenin üzerine gelerek adını görebilirsin. Üst çubuktaki görüntü ayarlarından çözünürlüğü, kare hızını veya bit hızını değiştirebilirsin. Tam kayıt sürerken bu ayarlar kilitlidir.
- **Video ara** dosya adında arama yapar. Oyun filtresi Rewin’in dosya adına eklediği oyun bilgisini kullanır. Bu bilgi yoksa video **Diğer** altında görünür.
- **En uzun** seçildiğinde süreler arka planda okunur. Fare tekerleği ile kaydırabilir veya sağdaki kaydırma çubuğuna tıklayabilirsin.
- Kartın üzerine gelince sağ üstteki üç nokta görünür. **Paylaş** paylaşım ekranını açar. **Klasörde göster** videoyu Dosya Gezgini’nde seçer.
- Toplulukta sağ üstteki hesap düğmesinden profiline ulaşabilir veya hesabından çıkış yapabilirsin. Pencerenin çarpısı Rewin’i sistem tepsisine gizler. **Rewin’den çık** kayıt işlemlerini bitirip uygulamayı kapatır.

## İnternet topluluğu

Rewin.exe içinde **Topluluk** sekmesine gir. İlk kullanımda 3–22 karakterlik bir kullanıcı adı seç. İngilizce harf, rakam ve alt çizgi kullanabilirsin. En az 10 karakterlik bir parola yazıp **Hesap aç** düğmesine bas. Başka bir bilgisayarda aynı kullanıcı adı ve parolayla **Giriş yap**. Bu sürümde kullanıcı adı sabit ve e-postayla parola kurtarma yok. Parolanı bir parola yöneticisinde sakla.

### YouTube’a doğrudan yükle

YouTube paylaşımı için ek program veya ayar dosyası gerekmez. Rewin, ilk bağlantı sırasında ortak Google istemci kimliğini otomatik alır. Henüz etkinleştirilmediyse aşağıdaki YouTube Studio yöntemiyle paylaşabilirsin.

1. **Topluluk → Profilim → YouTube bağla** yolunu izle. Aynı işlemi klip paylaşım ekranında da yapabilirsin. Tarayıcıda doğru YouTube kanalının bağlı olduğu Google hesabını seç ve yükleme iznini ver. Bu aşamada video gönderilmez.
2. **Kütüphanem → klip → Paylaş → Doğrudan yükle** bölümünde başlığı kontrol et. Açıklama isteğe bağlıdır. Görüntü ve seste özel bilgi olmadığından emin ol.
3. **Liste dışı** ve **Rewin’de de paylaş** seçiliyken **Yükle ve paylaş** düğmesine bas. Rewin orijinal MP4’ü doğrudan YouTube’a gönderir. Görünürlük doğrulanınca video kimliğini, başlığı, süreyi ve varsa eleme işaretlerini Rewin’de paylaşır. Bağlantıyı alan herkes videoyu izleyebilir ve başkasına gönderebilir.
4. Yalnızca YouTube’a yüklemek için Rewin paylaşımını kapat. **Gizli** videolar akışa eklenmez. **Herkese açık** videolar YouTube kanalında da görünür.
5. Aktarım sırasında bu sayfada kal. Küçültmek, gizlemek veya sayfadan ayrılmak yükleme işlemini keser. Devam etmek için aynı dosyayı aynı başlık, açıklama ve görünürlükle tekrar paylaş. YouTube oturumu geçerliyse alınan son bayttan devam edilir. Yükleme bitip akışa ekleme başarısız olmuşsa kayıtlı video kimliği kullanılır. Ayarları değiştirmeden önce Studio’da kopya olup olmadığını kontrol et.

İlk bağlantıda Google yetkilendirme kodu ve her yeni yüklemede yenileme izni Rewin’in Supabase işlevi üzerinden Google’a gönderilir. İşlev bu bilgileri veritabanına yazmaz. Videon doğrudan YouTube’a gönderilir. Yenileme izni ve aktarım bilgileri bilgisayarında Windows DPAPI ile korunur. Bağlantı Rewin hesabına özeldir. Google parolası Rewin’e girilmez. Rewin’den çıkış yapmak YouTube bağlantısını silmez. **Profilim → Bağlantıyı kes** ile yerel izni kaldırabilirsin. Gerekirse [Google bağlantılarında](https://myaccount.google.com/connections) erişimi iptal et. [YouTube Hizmet Şartları](https://www.youtube.com/t/terms) ve [Google Gizlilik Politikası](https://policies.google.com/privacy) geçerlidir.

### Geliştirici için Google kurulumu

- [Google Cloud’da bir proje oluştur](https://console.cloud.google.com/projectcreate) ve [YouTube Data API v3’ü aç](https://console.cloud.google.com/apis/library/youtube.googleapis.com). İlgili projeyi seçtiğini kontrol et.
- [Google Auth Platform](https://console.cloud.google.com/auth/branding) içinde uygulama adını ve iletişim e-postalarını doldur. **Audience → External** seç. Test için **Test users** listesine kendi hesabını ekle. **Data Access** bölümünde yalnızca `https://www.googleapis.com/auth/youtube.upload` iznini ekle.
- [Clients](https://console.cloud.google.com/auth/clients) altında **Create client → Desktop app** seç. Herkese açık **Client ID** ile gizli **Client secret** değerlerini ayrı tut. Uygulama [Google masaüstü OAuth](https://developers.google.com/identity/protocols/oauth2/native-app) akışında PKCE ve geçici bir yerel dönüş adresi kullanır.
- [Testing](https://support.google.com/cloud/answer/15549945?hl=tr) aşamasında en fazla 100 test kullanıcısı ekleyebilirsin. Yükleme izni yedi gün sonra yenilenmelidir. Genel dağıtım öncesi uygulamanın gizlilik politikasını ve doğrulama bilgilerini tamamla, üretime geç ve Google’ın istediği izin doğrulamasını tamamla.
- Rewin projesinde `public.rewin_youtube_config` tablosuna yönetici olarak tek satır ekle. `client_id` sütununa masaüstü istemcisinin herkese açık kimliğini yaz. `singleton` varsayılan olarak doğru gelir. Bu tabloda sır veya oturum bilgisi tutulmaz. Satırın olmaması doğrudan yüklemenin henüz etkinleştirilmediğini gösterir.
- Supabase Edge Functions → Secrets alanında `REWIN_YOUTUBE_SECRET` adına yalnızca bu masaüstü istemcisinin sırrını kaydet. Sırrı kaynak koda veya tabloya yazma. `REWIN_YOUTUBE_CLIENT_ID` ortam değişkenindeki `appId` değerinin tablodaki kimlikle aynı olduğundan emin ol. İşlevi `rewin-youtube-token` adıyla yayımla. İşlev her istekte erişim belirtecini Supabase Auth üzerinden denetler. Yerel testi Node 24 ile `node cloud/youtube.test.mjs` komutuyla çalıştırabilirsin.
- Etkinleştirdikten sonra aynı dağıtım paketiyle hesap bağlantısı, liste dışı yükleme ve yeniden açılışta izin yenilemeyi test et. İstemci kimliğini değiştirirsen önceki izinler eski kimliğe ait olduğundan ilgili kullanıcıların bağlantıyı kesip tekrar bağlanması gerekebilir.

### YouTube Studio ile paylaş

1. **Kütüphanem → klip → Paylaş** yolunu izle. Paylaşmadan önce görüntüyü ve ses kaydını özel bilgiler açısından kontrol et.
2. **Bağlantı yapıştır → YouTube Studio** düğmesi varsayılan tarayıcında yükleme sayfasını açar. **Dosyayı göster** ile orijinal MP4'ü seçili olarak aç ve dosyayı yükleme sayfasına sürükle. Google oturumu ve yükleme YouTube'da gerçekleşir. Rewin Google parolanı istemez.
3. YouTube'da yerleştirmeye izin ver. **Liste dışı** veya **Herkese açık** seç. Liste dışı bağlantıyı alan herkes videoyu izleyebilir ve başkalarına gönderebilir.
4. İşleme tamamlandığında paylaşım bağlantısını kopyala. Rewin'e dönüp **YouTube bağlantısı** alanına yapıştır. Başlığı düzenle veya YouTube başlığını kullanmak için alanı boş bırak. **Rewin’de paylaş** düğmesine bas. Rewin'e eklenen paylaşım tüm üyelere görünür.
5. Eleme işaretleri seçtiğin yerel dosyadan gelir. İşaretlerin doğru yerlere denk gelmesi için aynı videoyu kesmeden yükle. YouTube'daki bir videoyu doğrudan bağlantısıyla eklemek için **Topluluk → Keşfet → + YouTube linki** yolunu kullan. Bu yöntemde yerel eleme işaretleri eklenmez.

Rewin yeni paylaşımlarda MP4'ü yeniden kodlamaz veya bulut deposuna kopyalamaz. Supabase'de YouTube video kimliği, başlık ve varsa süre ile işaretler tutulur. Kapaklar YouTube'dan alınır. Rewin'in eski beş paylaşım ve 48 MB dosya sınırları YouTube bağlantılarına uygulanmaz. YouTube kendi oynatma sürümlerini üretir. Görüntü kalitesi işleme süresine ve seçilen oynatma çözünürlüğüne bağlıdır.

- **Keşfet** bölümünde bir oyuncunun adına tıklayarak profilini görüntüle ve takip et. Kalp simgesi Rewin beğenisini değiştirir. Konuşma balonu Rewin'deki yorumları açar.
- YouTube klipleri Microsoft Edge WebView2 içinde YouTube'un resmi oynatıcısıyla açılır. Video sahibinin yerleştirmeyi kapatması veya izleme kısıtlamaları oynatmayı engelleyebilir. **YouTube’da aç** düğmesiyle tarayıcıya geçebilirsin.
- Paylaşımı kaldırmak için **Profilim** bölümünde klibin yorumlarını açıp **Paylaşımı kaldır** düğmesini kullan. YouTube'daki videoyu silmek veya görünürlüğünü değiştirmek için YouTube Studio'yu kullan. Kütüphanendeki dosya korunur.
- Rewin küçültüldüğünde akış ve oynatıcı kapatılır. Tarayıcıdaki Studio yüklemesi bağımsız çalışır. Rewin penceresi küçültüldüyse paylaşım ekranını yeniden açıp bağlantıyı ekle.
- 0.6 sürümünün mevcut bulut klipleri kendi oynatıcısında açılır. Yeni YouTube paylaşımlarını görmek için 0.7 veya üzeri gerekir. Yerel klip kaydı için üyelik gerekmez.

## İlk klibini al

1. **Rewin.exe** dosyasını aç. **Masaüstü** açıkken seçtiğin ekranın tamamı, imleç ve seçtiğin sesler klip geçmişine girer. Bildirimler ve ekrandaki diğer pencereler de görünür.
2. Sadece oyunları kaydetmek istersen soldaki **Masaüstü** anahtarını kapat. Rewin oyunu algıladığında otomatik başlar. Masaüstünde beklerken ekran kodlayıcısı çalışmaz.
3. **Klip ve kayıt → Klip tuşu** alanına tıkla ve istediğin tuşa veya tuş birleşimine bas. Varsayılan **F8**. Windows ya da başka bir uygulama tuşu kullanıyorsa başka bir tuş seç.
4. **Klip süresi** listesinden süreyi seç. **Özel süre gir** ile 1–300 arasında bir sayı yazıp Enter'a basabilirsin. Esc düzenlemeyi iptal eder.
5. Oyunda klip tuşuna bas. Rewin seçtiğin son saniyeleri MP4 olarak kaydeder. Sol alttaki sayaç henüz dolmadıysa o ana kadar biriken görüntüyü alırsın.

| Komut | İşlev |
| --- | --- |
| F8 veya kendi klip tuşun | Seçilen süreyi kaydet. İlk açılışta 30 saniye. |
| Ctrl + F10 | Tam kaydı başlat veya bitir. Tam kayıt sırasında da klip alabilirsin. |
| Çarpı veya ana ekranda Esc | Sistem tepsisine gizle. Yakalama ve kısayollar çalışmaya devam eder. |
| Eksi | Görev çubuğuna küçült. |
| Rewin'den çık | Tam kaydı tamamla ve programı kapat. |

Gizli pencereyi geri getirmek için saatin yanındaki simgeye tıkla veya Rewin.exe'yi tekrar aç. Tepsi simgesine sağ tıklayarak da klip alabilir, tam kayıt başlatabilir veya uygulamadan çıkabilirsin.

## Klipleri izle ve elemeleri bul

Kütüphanede bir klibe tıkla. **Boşluk** veya videoya tıklama oynatmayı duraklatır ve devam ettirir. Sol ve sağ ok tuşları 5 saniye atlar. Zaman çizelgesine tıklayarak istediğin ana gidebilirsin. **Esc** ile kütüphaneye dönersin.

- **Oyunlar → CS2 eleme klipleri** açıkken yeni CS2 kliplerinde ve tam kayıtlarda eleme anları işaretlenir. Kütüphanedeki küçük resimde eleme sayısını, oynatıcıdaki **Elemeler** listesinde her olayın videodaki zamanını görürsün. Çizelgedeki noktaya veya listedeki zamana tıklayarak o ana git.
- Zamanlar CS2'nin bildirimine dayanır ve görüntüden bir miktar farklı olabilir. Oyun birden fazla elemeyi aynı güncellemede bildirirse Rewin bunları tek işarette sayısıyla gösterir.
- Eski otomatik **CS2 - Eleme** kliplerinde yalnızca son elemenin yaklaşık zamanı gösterilir. **Tahmini** etiketi, kayıt sonundan beş saniye geriye gidilerek hesaplanan bu işareti belirtir.
- Her oyunda videoyu duraklatıp **+ Eleme ekle** ile elle işaret koyabilirsin. Sağdaki çöp kutusu yalnızca ilgili işareti siler.
- Rewin işaretleri videoların yanındaki `.rewin` klasöründe saklar. Videoları taşırken bu klasörü de taşı ve dosya adlarını koru.

## Ses kaynakları

- **Sistem ve oyun sesi** başlangıçta Windows'un varsayılan ses çıkışını izler. Oyun başka bir aygıtta çalıyorsa listeden kullanılan kulaklığı veya hoparlörü seç.
- **İkinci çıkış** ile örneğin ayrı bir çıkışa yönlendirdiğin sesli sohbeti de ekleyebilirsin. Aynı aygıtı iki kez seçme.
- **Mikrofon** başlangıçta kapalıdır. Kendi sesini kaydetmek için mikrofonu listeden seç. Herhangi bir kaynağı dışarıda bırakmak için o satırda **Kapalı** seç.
- Her kaynağın kayıt seviyesini − ve + düğmeleriyle %0–200 arasında değiştirebilirsin. Bu ayarlar Windows ses düzeyini değiştirmez. Kaynaklar tek stereo AAC izinde karıştırılır. Aynı çıkışa yönlendirilmiş uygulamaların sesleri birlikte alınır.

**Sessiz kayıt sorunu** yaşarsan yakalama açıkken ses çal ve ilgili satırdaki seviye göstergesine bak. Çubuklar hareket etmiyorsa Windows ses karıştırıcısında oyunun kullandığı çıkışı kontrol et. Varsayılan aygıt değişiklikleri ve yeniden bağlanan aygıtlar birkaç saniye içinde kontrol edilir. Mikrofon görünmüyorsa Windows'ta masaüstü uygulamalarının mikrofon iznini kontrol et. Yalnızca oyun modunda başka pencereye geçildiğinde ses yakalama da duraklar.

### Mikrofon gürültü engelleme

**Ses kaynakları → Mikrofon → Gürültü engelleme** bölümünde üç mod var. Rewin seçimini saklar. Filtre yalnızca açık ve kayıt seviyesi sıfırdan yüksek olan mikrofonu işler. Oyun ve ikinci ses çıkışı filtreden geçmez.

| Mod | Ne zaman kullanılır? |
| --- | --- |
| Kapalı | Mikrofonu olduğu gibi, varsa stereo kanallarıyla kaydetmek için. |
| Hafif | Fan sesi ve sabit uğultu için düşük işlemci yüküyle çalışan WebRTC filtresi. Varsayılan seçimdir. |
| RNNoise · Yüksek | Konuşmayı arka plan gürültüsünden ayıran yerel model. Sesin kesik gelirse Hafif modunu dene. |

İki filtre de mikrofonu mono işler ve sesi iki kanala eşit dağıtır. Seviye çubuğu filtrelenmiş sesi gösterir. Klip veya tam kayıt sırasında mod değiştirebilirsin. Yeni seçim o andan sonra yakalanan sesi etkiler. Önceden birikmiş klip geçmişi korunur.

## Görüntü ve performans

- **Çözünürlük** seçenekleri doğal, 360p, 480p, 540p, 720p, 900p, 1080p, 1440p ve 2160p. Genişlik, seçilen ekranın en boy oranına göre ayarlanır.
- **Kare hızı** seçenekleri 24, 30, 48, 50, 60, 75, 90, 100, 120, 144, 165, 180 ve 240 FPS. Gerçek hareket ayrıntısı kaynak kare hızına ve donanıma bağlıdır. Yetersiz hızda kare tekrarı olabilir.
- **Video bit hızı** 4–80 Mbps arasında seçilebilir. Başlangıç için doğal çözünürlük ve 60 FPS uygundur. Doğal çözünürlükte FFmpeg, DirectX Desktop Duplication görüntüsünü doğrudan NVENC'e aktarır. Boyut değiştirildiğinde CPU ile ölçekleme yapılır. Yüksek çözünürlük ve yüksek FPS birlikte daha fazla kaynak kullanır.
- Ekran, çözünürlük, kare hızı, bit hızı veya ses aygıtı değiştiğinde klip geçmişi yeniden dolmaya başlar. Önce devam eden tam kaydı bitir. Ses seviyesi, klip süresi ve kısayol değişiklikleri yakalamayı yeniden başlatmaz.
- RAM kullanımını sınırlamak için sıkıştırılmış video birer saniyelik parçalar halinde geçici diskte tutulur. Seçimden eski parçalar kullanımları bittiğinde silinir. 22 Mbps ortalamada bir dakika video yaklaşık 165 MB yer kaplar. Sürekli açıkken aynı hızda saatte yaklaşık 9,9 GB yazma işlemi olur. Gerçek değer sahneye bağlıdır.
- Klibin sonu, tuşu içeren parçanın tamamlanmasına göre belirlenir. Bir miktar gecikme normaldir. Dışa aktarımda görüntü tekrar kodlanmaz.

## Oyunlar

Tanınan oyunlar arasında CS2, Valorant, Fortnite, League of Legends, GTA V ve Forza Horizon 5 var. [Tam listeye](src/games.rs) bakabilirsin. **Oyunlar → Oyun ekle veya çıkar** bölümünde oyunun çalışan .exe dosyasını seç. Aynı adı yeniden seçmek listeden çıkarır.

**Masaüstü kapalı** olduğunda, otomatik yakalama oyun odağı kaybolunca duraklar. Son görüntüler kaydedilebilir. Oyuna geri dönünce yeni geçmiş başlar. Elle başlatılan tam kayıt, uygulama değişse bile sen bitirene kadar devam eder.

**Oyun kapanınca klip al** seçeneği oyun süreci sonlandığında veya başka bir tanınan oyuna geçtiğinde seçilen süreyi saklar. Masaüstü açıkken oyunu uzun süre arka planda tutarsan, masaüstü görüntülerini oyun sonu diye kaydetmemek için arka planda kapanan oyuna klip oluşturulmayabilir.

**CS2 eleme klipleri** isteğe bağlıdır. Ayarı açıp onayla ve CS2'yi yeniden başlat. Steam kitaplığındaki `game/csgo/cfg` klasörüne `gamestate_integration_rewin.cfg` eklenir. Kapatırken sadece Rewin'in kendi değişmemiş dosyası kaldırılır. Yerel bağlantı `127.0.0.1:38942/rewin` üzerinden çalışır. Canlı maçta kendi eleme sayın artınca Rewin klip süresine göre en fazla beş saniye bekler ve seçtiğin süreyi kaydeder. Peş peşe elemeler bekleme süresini yeniler. Diğer oyunlarda eleme algılama yoktur.

## Dosyalar ve derleme

Kaydedilmiş videolar Windows'un Videolar klasöründeki Rewin dizininde tutulur. **Klasörü aç** ile ulaşabilirsin. Çıkış konumunu değiştirmek için Rewin'den tamamen çıkıp `%LOCALAPPDATA%\Rewin\settings.json` içindeki `folder` değerini örneğin `"D:/Klipler"` yap. Yakalama hatalarının ayrıntıları aynı dizindeki `last-error.txt` dosyasına yazılır. Sistem tepsisinde açılış için `Rewin.exe --tray` kullanabilirsin.

Windows 11 x64, H.264 NVENC uyumlu NVIDIA ekran kartı ve FFmpeg gerekir. Kurulum paketini kullanıyorsan FFmpeg otomatik hazırlanır. Taşınabilir sürümde `ddagrab`, `h264_nvenc` ve `hybrid_fragmented` destekli ffmpeg.exe'yi Rewin'in yanına koyabilir veya PATH'e ekleyebilirsin. WinGet Gyan kurulumu da otomatik aranır.

Rust stable MSVC ve Windows SDK ile derlemek için proje klasöründe çalıştır.

```powershell
cargo build --release --locked
Copy-Item -LiteralPath target\release\rewin.exe -Destination .\Rewin.exe
cargo test --release
cargo clippy --release --all-targets -- -D warnings
```

Bulut şeması `cloud/rewin.sql`, kayıt işlevi `cloud/register.ts` içinde. Kendi Supabase projen için [derleme adımlarını](README.md) izle. İstemci yalnızca yayımlanabilir anahtar ve anonim istemci anahtarını içerir. Yönetici anahtarını uygulamaya ekleme. Önceki özel ağ testini çalıştırmak için `cargo build --release --workspace --locked` ile test sunucusunu da derle.

İsteğe bağlı donanım testleri FFprobe kullanır. Gerçek ekran ve sistem sesi geçici dizine kaydedilir. Testler bir CS2 olay simülasyonu, oynatıcı kontrolü ve kısa ses tonu denemesi içerir. Oynatıcı testi için en az 6 saniyelik bir H.264 MP4 dosyası belirt. Geçici videolar test bitince silinir.

```powershell
$env:REWIN_TEST_VIDEO = 'D:\Klipler\test.mp4'
cargo test --release -- --ignored --test-threads=1 --nocapture
```

