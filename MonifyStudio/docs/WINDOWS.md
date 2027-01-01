# Monify 0.5.0 Windows x64

## Kurulum

[Monify-Setup-x64.exe](https://github.com/monartd/Monify/releases/download/v0.5.0/Monify-Setup-x64.exe) dosyasını indir. Bu sürüm dijital olarak imzalanmadı. Kurulumu normal kullanıcı hesabında başlat. **Kur** düğmesi dosyaları `%LOCALAPPDATA%\Programs\Monify` altına yazar ve Başlat menüsüne kısayol ekler. İstersen önce **Masaüstü kısayolu ekle** seçeneğini işaretle. Kaldırmak için Windows Ayarlar → Uygulamalar → Yüklü uygulamalar → Monify → Kaldır yolunu kullan. Kurulum ve kaldırma `%APPDATA%\Monify\settings.json` dosyasını ve müzik arşivini korur. Paylaşılan bilgisayarda kaldırmadan önce Monify'den çıkış yap.

Ctrl+K aramayı açar, Ctrl+← ve Ctrl+→ parça değiştirir, Ctrl+↑ ve Ctrl+↓ ses seviyesini değiştirir. Ctrl+Shift+M mini oynatıcıyı, F11 tam ekranı açar. Yerel dosyaları pencereye sürükleyebilirsin. Medya tuşları pencere odaktayken işlenir.

Yerel ses yolu CPAL/WASAPI kullanır. Spotify yayını için Premium ve uyumlu tarayıcı gerekir. İlk çevrimiçi oynatma isteği Monify'nin tarayıcı sekmesini açar. Sekme açık kalmalıdır. Spotify masaüstü uygulamasına ihtiyaç yoktur. Sistem genelinde CoreAudio ekolayzırı ve macOS metin okunuşu Windows'ta yoktur. EQ ve efektler yerel oynatıcıda çalışır.

## Güncelleme

Başlangıçta arka planda [son kararlı GitHub sürümü](https://github.com/monartd/Monify/releases/latest) kontrol edilir. Sürüm etiketi `vX.Y.Z`, kurulum eki tam olarak `Monify-Setup-x64.exe` olmalıdır. Taslak ve ön sürümler atlanır. Çevrimdışı kullanımda veya istek başarısız olduğunda açılış devam eder. **Güncelle** indirmeyi başlatır. Monify API'den aldığı boyut ve SHA-256 özeti doğrulanınca ayarları yazar ve kurulumu başlatır. Kurulum eski işlemin kapanmasını bekler, dosyaları değiştirir ve Monify'yi yeniden açar.

Herkese açık güncellemeler için GitHub hesabı veya erişim anahtarı gerekmez. Dosya özeti kontrolü Authenticode imzası sağlamaz.

## Kaynaktan üretme

Python 3, Rust ve PATH üzerinde x64 MinGW-w64 araçları (GCC, dlltool ve windres) gerekir. LLVM-MinGW ile çapraz derlemede GNU hedefinin kullandığı libgcc ve libgcc_eh de gereklidir. Bu sürümde test edilen derleyici Rust 1.101.0. Derleyici değişirse Rust'ın share/doc/rust/COPYRIGHT-library.html belgesini licenses/Rust-COPYRIGHT.html olarak yenile.

```sh
rustup target add x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
python3 scripts/notices.py
python3 scripts/build-windows.py
```

Paketleme betiği oynatıcıyı ve onu içeren kurucuyu ayrı derler. Çıktı için build/windows klasörünü kullan. Cargo hedef klasöründeki son exe kurucudur. Sürüm öncesinde kurulum, açılış, ayarları koruyan güncelleme, kısayollar ve kaldırma adımlarını temiz bir Windows hesabında denetle. Sessiz sınama seçenekleri kurucu için `--silent` ve isteğe bağlı `--desktop`, kurulu Monify.exe için `--uninstall-silent`.

`cargo test --release --locked -p monify-studio updater::tests` yerel HTTP sunucusu, sürüm sırası, ilerleme ve bütünlük testlerini çalıştırır. Gerçek dosyayı sınamak için MONIFY_TEST_EXE ortam değişkenini kurucu yoluna ayarla. İki sürümlü testte eski sürümün yalnızca test kopyasını `cargo rustc --release --locked --target x86_64-pc-windows-gnu -p monify-studio -- --cfg monify_integration` ile üret. Bu kopyayı ayrı bir test hesabında kurulu eski sürümün Monify.exe dosyası yerine kullan. `python3 scripts/local-release.py build/windows/Monify-Setup-x64.exe 0.5.0` komutu iki istek için 127.0.0.1 üzerinde bekler. Eski uygulamayı aç, **Güncelle** seç, yeniden açılan uygulamanın sürümünü, kısayolları ve ayarları kontrol et. Test sürümünü dağıtma.
