# Rewin

Windows için Rust ile geliştirilmiş oyun klibi ve ekran kayıt uygulaması. Son 30 saniyeyi veya seçtiğin süreyi tek tuşla kaydet, kliplerini uygulamada izle ve toplulukla paylaş.

**[Rewin 0.9.0 Beta’yı indir · Windows 11 x64](https://github.com/bugraca121/Rewin-rust/releases/download/v0.9.0-beta/Rewin-0.9.0-Windows-x64-Setup.exe)** · [Sürüm notları ve belgeler](https://github.com/bugraca121/Rewin-rust/releases)

## İlk kullanım

- H.264 NVENC destekli NVIDIA ekran kartı ve uyumlu sürücü gerekir. Kurulum yaklaşık 115 MB boyutundaki FFmpeg paketini internetten indirip doğrular.
- İlk açılışta masaüstü ve sistem sesi için 30 saniyelik tampon başlar. Mikrofon kapalıdır. Yalnızca oyunlarda kayıt için masaüstü yakalamayı kapat.
- **F8** ile klip al. **Ctrl + F10** ile tam kaydı başlat veya durdur. Klip tuşunu ve süreyi ayarlardan değiştirebilirsin.
- Pencereyi kapatınca kayıt sistem tepsisinde devam eder. Tamamen kapatmak için **Rewin’den çık** seçeneğini kullan.

## Beta hakkında

Yerel kayıt için hesap gerekmez. Doğrudan YouTube yüklemesi Google test hesaplarına açıktır. Diğer kullanıcılar YouTube Studio üzerinden yükledikleri videonun bağlantısını Rewin’e ekleyebilir.

Kurulum dosyası dijital olarak imzalanmamıştır. SHA-256 özeti, kullanım kılavuzu ve gizlilik metni sürümün eklerinde bulunur.

## Kaynaktan derleme

Windows 11 x64 üzerinde Rust stable (2024 edition), Visual Studio C++ Build Tools, Windows SDK ve CMake kullan. Depo kökünde PowerShell aç.

```powershell
cargo test --release --workspace --locked
cargo build --release --locked --bin rewin
```

Çıktı `target/release/rewin.exe` dosyasıdır. Kayıt için [FFmpeg](https://www.gyan.dev/ffmpeg/builds/) Essentials içinden `ffmpeg.exe` dosyasını uygulamanın yanına koy. Uygulama içi YouTube oynatımı WebView2 gerektirir. [Kullanım kılavuzu](KILAVUZ.md) · [Kurulum paketi oluşturma](release/YAYIN.md)

## İsteğe bağlı topluluk sunucusu

Kaynaktan derlenen sürüm varsayılan olarak yerel kayıt için çalışır. Resmî beta dağıtımının bağlantı ayarları depoya dahil edilmez. Geliştirici sürümü sosyal oturumları ayrı bir `Rewin/social-dev` dizininde tutar.

1. Kendi Supabase projen için [SQL şemasını](cloud/rewin.sql) inceleyip uygula. [Kayıt işlevini](cloud/register.ts) `rewin-register` adıyla yayımla. Yönetici anahtarını yalnızca sunucuda tut.
2. Derlemeden önce PowerShell ortamında `REWIN_SUPABASE_URL` (sonunda eğik çizgi olmadan HTTPS adresi), `REWIN_SUPABASE_PUBLIC` (publishable key) ve `REWIN_SUPABASE_ANON` (anon JWT) değişkenlerini ayarla. Bu üç değer derlenen dosyaya girer. Gizli anahtar kullanma.
3. YouTube yüklemesi için [Google kurulumunu](KILAVUZ.md#geliştirici-için-google-kurulumu) takip et. [YouTube işlevine](cloud/youtube.ts) sunucu tarafında `REWIN_YOUTUBE_CLIENT_ID` ve `REWIN_YOUTUBE_SECRET` tanımla. İlk değer veritabanındaki istemci kimliğiyle aynı olmalı.
4. Node 24 ile `node cloud/youtube.test.mjs` çalıştır. SQL testleri için `cloud` dizininde `npm install` ve `npm test` kullan.

## Lisans

Rewin’in özgün kodu [0BSD](LICENSE) lisansıyla yayımlanır. Ticari kullanım dahil kopyalayabilir, değiştirebilir ve dağıtabilirsin. Üçüncü taraf kütüphaneler ve FFmpeg kendi lisanslarına tabidir. [Ses bileşenlerinin lisansları](AUDIO-LICENSES.txt)
