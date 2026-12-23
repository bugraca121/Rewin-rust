# Rewin 0.9.0 Beta

## Dağıtım

Yalnızca `dist` içindeki sürüme ait Setup.exe, KULLANIM.txt, GIZLILIK.txt ve SHA256SUMS.txt dosyalarını dağıt. Kurulum dosyası tek başına çalışır. İlk kurulumda internet bağlantısı ve yaklaşık 115 MB indirme gerekir. Çalışan Rewin’i önce sistem tepsisinden kapat. Kurulum geçerli Windows kullanıcısına özeldir.

## Tekrar derleme

Windows 11 x64 üzerinde Rust MSVC, Visual Studio C++ araçları, Node 24, PowerShell 7.2+ ve Inno Setup 6.7.4 kullan. ISCC.exe PATH içinde veya target/dist-tools/inno altında olmalı.

1. Cargo.toml ve belgelerde sürüm numarasını eşleştir. FFmpeg sürümünü değiştirirken Rewin.iss içindeki adresi, arşiv ve EXE özetlerini, dosya boyutunu ve lisans bilgisini birlikte güncelle.
2. Proje kökünde `./release/build.ps1` çalıştır. Testler veya derleme başarısızsa eski çıktıları yayımlama.
3. `./release/build.ps1 -Smoke -SkipBuild` ile ayrı kurulum testi oluştur. target/dist-tools/CheckSetup.exe dosyasını boş bir test dizinine kur. Bu paket kısayol ve kaldırıcı oluşturmaz. İkinci kurulumda aynı FFmpeg dosyası yeniden kullanılmalı.
4. Dağıtım dosyasını temiz bir Windows hesabında kur. Başlat menüsü, kaldırma, oyun algılama, F8, Ctrl+F10, sistem sesi, mikrofon ve tepsi davranışlarını kontrol et. Kaldırınca kişisel kliplerin korunduğunu doğrula.

## Herkese açmadan önce

- Kod imzalama sertifikası edinildiğinde önce uygulamayı, paketlemeden sonra kurulum dosyasını imzala. Son dosyaların SHA-256 değerlerini yeniden oluştur. Mevcut beta imzasızdır.
- Destek adresini, gizlilik metnini, hesap silme sürecini ve kullanım koşullarını gözden geçir. Uygulama tanıtımı ve gizlilik sayfasını doğrulanmış alan adında erişilebilir hale getir.
- Google test kullanıcısıyla izin verme, liste dışı örnek yükleme, ikinci hesaptan oynatma, bağlantıyı kesme ve içeriği silme akışlarını dene. [Google üretim hazırlığı](https://developers.google.com/identity/protocols/oauth2/production-readiness/sensitive-scope-verification) kapsamında gerekli incelemeleri tamamla. O zamana kadar YouTube Studio ve bağlantı paylaşımını belirt.
- Supabase kayıt kısıtlarını, erişim kurallarını ve kullanım kotalarını kontrol et. Hesap kurtarma ve kötüye kullanım bildirimleri için destek sürecini hazırla. Bu sürümde parola sıfırlama yoktur.
