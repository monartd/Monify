# Rustify 0.2.1 nasıl çalışıyor?

Ekrandaki [0.2.1 sürümünü](https://github.com/Davidonchik/rustify/releases/tag/v0.2.1) [3f24331 kaynak ağacına](https://github.com/Davidonchik/rustify/tree/3f2433101d6c3bcb96c4fde5061cabfc70c89ca7) sabitledim. [Proje açıklamasına](https://github.com/Davidonchik/rustify/blob/v0.2.1/README.md) göre Rustify doğrudan müzik çalabilen, Spotify ile çalışan bağımsız bir masaüstü istemcisi. İkinci bir müzik aboneliğinden ya da bütün şarkıları ücretsiz sunan aracı bir katalogdan yararlandığını gösteren bir bulguya rastlamadım. Spotify Connect özelliği istenirse cihazlar arasında kumanda ve dinleme durumunun paylaşılmasını sağlıyor.

**Önemli ayrım** Bir ses motoru kendisine verilen uygun ses verisini çözüp hoparlöre iletir. Hangi kaydın hangi hesap ve ülkede erişilebilir olduğuna hizmet karar verir. Rustify'ın MIT ses paketini kullanmak tek başına Spotify kayıtlarına erişim sağlamaz.

## İnceleme kapsamı

Git ağacındaki 388 dosya ve 60 klasörün envanterini çıkardım. İnceleme için seçtiğim 168 metin dosyasının Git nesne kimliklerini sürümle karşılaştırdım. Altı ana paketin ve iki yerel bağımlılığın manifestlerini ve kilit dosyasını inceledim. Çalışan Rustify uygulamasının trafiğini kaydetmedim. Korumalı içerik bileşenlerinin işleyişini incelemedim. Site listesi belgelerde ve incelenen metinlerde gözlenen kullanımı gösteriyor. Bir alan adının listede olması her açılışta bir ağ isteği yapıldığı anlamına gelmez.

[Bağımlılık tablosunda](rustify-paketler.csv) paket adı, sabitlenmiş sürüm, beyan edilen lisans, doğrudan kullanan paket, kaynak, depo ve açıklama var. [Lisans dökümü](rustify-lisanslar.tsv) bunları lisans ifadesine göre gruplar. Cargo metadata yalnızca manifestler ve kilit dosyasıyla, upstream derleme betikleri çalıştırılmadan alındı. Diğer platformlar, derleme araçları ve testler de dahil. Bir uygulamanın Mac ikilisine bağlanan kütüphanelerin birebir listesi olarak okunmamalı.

## Altı paket

| Paket | Görev ve tercih nedeni |
|---|---|
| [rustify](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify/Cargo.toml) | Pencere, sayfa, oynatıcı çubuğu, çevrimdışı ekran, medya tuşları, üst menü, tema ve çeviri. Aynı sayfaları iki görünümde kullanıyor. |
| [rustify-core](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify-core/Cargo.toml) | Hesap, oturum, katalog, indirme, dosya önbelleği, yerel dosyalar, sözler ve Discord. Arayüzle servislerin bağımsız gelişmesini sağlıyor. macOS için security-framework, Windows için windows-sys, hassas bellek için zeroize bağımlılıkları var. |
| [rustify-audio](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify-audio/Cargo.toml) | Yerel dosya ve akış çözücüleri, örnek işleme, ses aygıtı, efektler, spektrum, ton değiştirme ve geçişler. Hesap katmanına bağımlı olmadığı için ayrı kullanılabiliyor. |
| [rustify-player](https://github.com/Davidonchik/rustify/tree/v0.2.1/crates/rustify-player/src) | Çalma kararları, parça yükleme, önizleme, A–B tekrarı ve transpozisyon. Hesap katmanı ve ses motoru arasında çalışıyor. |
| [rustify-proto](https://github.com/Davidonchik/rustify/tree/v0.2.1/crates/rustify-proto/src) | İstek ve veri tiplerini ortaklaştırıyor. Serde ile model dönüşümü yapıyor. |
| [rustify-cli](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify-cli/Cargo.toml) | Aynı kitaplıkları terminalden kullanıyor. Masaüstü penceresini çalıştırmadan işlevleri sınamaya yarıyor. |

## Teknoloji seçimleri

Aşağıdaki nedenler kodda gözlenen işlevlere dayalı teknik yorumlardır. Geliştirici adına bir tercih beyanı değildir.

- [rust-glass 0.4.0](https://github.com/Davidonchik/rustify/tree/v0.2.1/vendor/rust-glass) depoya alınmış bir Rust arayüz çatısı. winit 0.30 pencereyi ve olayları, wgpu 30 grafik işlemcisini, WGSL gölgelendiricileri kırılma ve bulanıklığı yönetiyor. Mac'te Metal, Windows'ta DX12, uyumlu sistemlerde Vulkan desteği var. cosmic-text metni şekillendiriyor, zeno vektör ikonları çiziyor, AccessKit erişilebilirlik ağacına, arboard panoya bağlanıyor. Uygulamanın ana görünümü bir tarayıcı sayfası değil.
- [Pencere yerleşiminde](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify/src/spotify.rs) üst çubuk 64, alt oynatıcı 80, sayfa iç boşluğu 24 birim. [Spotify görünümünde](https://github.com/Davidonchik/rustify/blob/v0.2.1/themes/spotify.css) köşe 8, ara 8, kitaplık 320, satır 50. [Cam görünümünde](https://github.com/Davidonchik/rustify/blob/v0.2.1/themes/liquid-glass.css) köşe 20, ara 12, kitaplık 304, satır 48, bulanıklık 28 ve renk katkısı 0,22. [Pace](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify/src/pace.rs) çizim maliyetine göre kalite ve sıklığı ayarlıyor.
- [Tema sistemi](https://github.com/Davidonchik/rustify/tree/v0.2.1/themes) 2 temel görünüm ve 11 renk düzeni içeriyor. CSS benzeri ayarlar sayıya ve renge dönüşüyor. Web sayfası veya uzaktan çalıştırılabilen eklenti değiller. 39 arayüz dili, ham yazı tipi dosyaları ve ikili sözlükler temalardan ayrı.
- [Ses](https://github.com/Davidonchik/rustify/tree/v0.2.1/crates/rustify-audio/src) için CPAL 0.18 aygıt çıkışını, Symphonia yerel biçimleri, lewton Vorbis ve claxon FLAC çözümünü sağlıyor. Linux'a özgü PulseAudio desteği var. Temel EQ bantları 60, 150, 400, 1000, 2400 ve 15000 Hz. Pro modunda 12 bant var. Kazanç aralığı ±6 dB. Yedi aktif efekt su altı, dalgalı su altı, Lo-Fi, telefon, yankı, koro ve reverb. Kapalı seçeneği efekt sayısına dahil değil. Spektrum görünümü FFT kullanıyor. Ses geçişi, perdenin değişmesi ve seviye yönetimi farklı modüller.
- [Kök Cargo manifesti](https://github.com/Davidonchik/rustify/blob/v0.2.1/Cargo.toml) Vorbis 0.5.5 çözücüsünün son kırpma adımını değiştiren yerel bir yama seçiyor. Bu, yüksek tepe seviyelerinde kazanç düzenlemesinden önce kırpılmayı önlüyor. Monify Studio standart crates.io sürümünü kullanıyor. Çok yüksek seviyeli Vorbis örneklerinde birebir eşdeğerlik iddiası yok.
- Tokio görevleri, reqwest HTTP ve isteğe bağlı SOCKS bağlantılarını, tokio-tungstenite sürekli WebSocket bağlantılarını, serde_json ve protobuf veri alışverişini, flate2 sıkıştırmayı, quick-xml XML okumayı, image kapakları ve rust_h264 kısa Canvas videolarını karşılıyor. macOS için objc2, AppKit ve MediaPlayer, Windows için windows, Linux için zbus ve x11rb yerel sistemlerle bağlantı kuruyor.
- [Derleme ve dağıtım](https://github.com/Davidonchik/rustify/tree/v0.2.1/.github/workflows) için Cargo, GitHub Actions, macOS imzalama ve paketleme araçları, Windows kaynak ve yükleyici araçları, Linux paket tarifleri var. [README](https://github.com/Davidonchik/rustify/blob/v0.2.1/README.md) Intel ve Apple Silicon için evrensel macOS dağıtımı, Windows ve Linux yayımları listeliyor. Bu sürümde iPhone için Xcode hedefi bulmadım.

## Hangi aracı hizmet ne yapıyor?

| Hizmet veya alan adı | Rolü ve sınırı |
|---|---|
| [Spotify](https://github.com/Davidonchik/rustify/blob/v0.2.1/README.md#spotify-connect-beta) | Hesap, katalog, çalma listeleri, oynatma ve isteğe bağlı Connect senkronizasyonu. Özel ağ geçidi veya kullanıcının seçebildiği proxy, bir müzik kataloğu sağlamıyor. |
| [open.spotify.com](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify/src/menus.rs) | Paylaşım ve Spotify'a giden içerik bağlantıları. |
| [i.scdn.co](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify/src/media.rs) | Kapak görselleri. |
| [support.spotify.com](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify/src/artist_modal.rs) | Yardım bağlantıları. |
| [LRCLIB](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify-core/src/lyrics.rs) | Spotify sözlerine ek olarak düz veya eşzamanlı şarkı sözü araması. Uygulama kayıt veya müzik indirmek için kullanmıyor. |
| [Discord masaüstü RPC](https://github.com/Davidonchik/rustify/blob/v0.2.1/README.md#discord-rich-presence) | Açılırsa o anda çalan parçayı, zamanı ve görseli Discord'a iletir. Yerel uygulama üzerinden çalışır. |
| [Last.fm ve Wrapped](https://github.com/Davidonchik/rustify/blob/v0.2.1/README.md#privacy) | Proje belgelerinde Spotify dinleme geçmişinin yansıyabildiği hizmetler. Doğrudan bir Last.fm ses entegrasyonu tespit etmedim. |
| [api.github.com ve GitHub Releases](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify/src/updater.rs) | Sürüm kontrolü, dağıtım dosyaları ve özet doğrulaması. |
| [raw.githubusercontent.com ve avatars.githubusercontent.com](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify/src/themes.rs) | Tema galerisi, önizleme ve katkıcı resimleri. İşlenen CSS değerleri ile program yürütme farklı şeyler. |
| [IPADIC ve Unicode Unihan](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify-core/src/readings/data/NOTICE.md) | deb.debian.org ve unicode.org kaynaklı telaffuz verileri. Derlenmiş sözlükler çevrimdışı kullanılıyor. |
| [crates.io, static.crates.io, rustup](https://github.com/Davidonchik/rustify/blob/v0.2.1/Cargo.lock) | Derleyici ve Rust bağımlılıklarının tedariki. |
| [Flathub, AUR, Snap, Nix](https://github.com/Davidonchik/rustify/blob/v0.2.1/LINUX.md) | Linux kurulum veya dağıtım kanalları. |
| [Telegram, Buy Me a Coffee, shields.io](https://github.com/Davidonchik/rustify/blob/v0.2.1/README.md) | Sırasıyla topluluk, destek ve belge rozetleri. Çalma zincirinin parçası değiller. |

XML ad alanları, belge ve test adresleri (örneğin example.invalid), lisans URL'leri ve geliştirme kılavuzları birer çalışma zamanı servisi sayılmadı. Kaynak ağacında görülen her dosyanın tarama durumu [dosya dizininde](rustify-dosyalar.csv) yer alır.

## Lisanslar ve yeniden kullanım

| Kapsam | Koşul ve Monify kararı |
|---|---|
| [Rustify MIT](https://github.com/Davidonchik/rustify/blob/v0.2.1/LICENSE) | Kopyalarda telif ve izin metni korunur. Ses kaynaklarıyla CSS dosyaları alınırken [orijinal bildirim](../licenses/Rustify-MIT.txt) eklendi. |
| [rust-glass](https://github.com/Davidonchik/rustify/blob/v0.2.1/vendor/rust-glass/Cargo.toml) | MIT **veya** Apache-2.0. İki lisans metni de kaynakta korunuyor. |
| [Symphonia](https://github.com/Davidonchik/rustify/blob/v0.2.1/vendor/symphonia-codec-vorbis/Cargo.toml) | MPL-2.0 dosya düzeyinde koşullar getiriyor. Dağıtımda ilgili kaynaklara nasıl erişileceği belirtilmeli. [Mozilla rehberi](https://www.mozilla.org/en-US/MPL/2.0/FAQ/) ve paket tablosundaki kaynak bağlantıları incelenebilir. |
| [Üçüncü taraf bildirimi](https://github.com/Davidonchik/rustify/blob/v0.2.1/README.md#license-and-third-party-resources) | SpotiRip-Lossless kaynaklı PlayPlay verilerine [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/deed.tr) uygulanıyor. Atıf, değişiklikleri belirtme, ticari olmayan kullanım ve uyarlamada aynı koşullarla paylaşma yükümlülükleri var. Bu kapsam tüm projeyi veya Spotify kayıtlarını kapsamaz. Bu kaynaklar Monify'a alınmadı. |
| [Sözlük verileri](https://github.com/Davidonchik/rustify/blob/v0.2.1/crates/rustify-core/src/readings/data/NOTICE.md) | IPADIC 2.7.0-20070801 için NAIST/ICOT telif ve garanti bildirimi, Unihan 16 için Unicode License v3 belirtilmiş. Sözlükleri kopyalamadım. |
| [SpotifyMixUI ve SpotifyMixUITitle](https://github.com/Davidonchik/rustify/tree/v0.2.1/assets/fonts) | Sekiz font dosyası var. Ayrı yeniden dağıtım izni doğrulanmadığı için sistem yazı tipi kullanılıyor. Marka, görseller ve sesler Rustify kod lisansından bağımsız. |
| [Spotify Developer Policy](https://developer.spotify.com/policy) | Akış için Premium, kullanıcı izni, görünür kaynak ve bağımsız değer şartlarını belirtiyor. Spotify deneyiminin izinsiz aynen çoğaltılmasına ve yayın sesinin değiştirilmesine yönelik kısıtlar var. Monify kendi kimliğini ve ayrı yerel ses stüdyosunu kullanıyor. Genel dağıtım onayı alınmadı. |

Paketlerin SPDX ifadeleri beyan edilen koşulları gösterir. OR bir seçim, AND birlikte uygulanması gereken şartlar anlamına gelir. Bu inceleme marka hakları, ses lisansı veya yayımlama izni vermiyor.

## Claude ve beceriler

[Projedeki beceriler](https://github.com/Davidonchik/rustify/tree/v0.2.1/.agents/skills) arasında projeye özel rustify, Microsoft'un MIT lisanslı rust-guidelines kılavuzu, beceri araması için find-skills ve metin düzenleme için unslop var. [skills-lock.json](https://github.com/Davidonchik/rustify/blob/v0.2.1/skills-lock.json) son iki kaynağı vercel-labs/skills ve cursor/plugins olarak sabitliyor. .claude/skills girdisi de var. Bu dosyalar bir kodlama asistanına rehberlik eder. Kimin hangi modelle ne kadar kod yazdığını veya bütün uygulamayı Claude'un yaptığını ispatlamaz. Çalışırken ses sağlayan bir Claude hizmeti tespit etmedim.
