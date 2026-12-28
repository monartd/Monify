# Monify Studio 0.3.1

Apple Silicon Mac için Türkçe müzik uygulaması. Monify Studio, önceki Monify.app ile yan yana çalışır. İki uygulamanın ayarları ve oturumları ayrıdır.

## Yeni seçenekler

- Ayarlarda **Dil / Language** ile temel arayüz dilini değiştir. Bazı gelişmiş ayarlar ve açıklamalar Türkçe kalır. Yerleşim satır ve kart aralıklarını, widget boyutu genel yakınlaştırmayı değiştirir. Yazı tipi satırına basarak beş seçenek arasında geçiş yap.
- Profilin yanındaki simge **Arkadaş etkinliği** panelini açar. Eklediğin adlar [ListenBrainz](https://listenbrainz.readthedocs.io/en/latest/users/api/core.html) hizmetine yalnızca açık dinlemeleri sorgulamak için gönderilir. Spotify arkadaş listesi aktarılmaz. Panel açıkken beş dakikada bir yenilenir. Düşük veride elle yenile. Bu mod küçük kapak ister ve liste sayfalamayı elle yapar. Spotify yayın hızını değiştirmez.
- Yerel dosyalarda **Ton** ve **Tempo** birbirinden bağımsızdır. RMS dengeleme, çalan sesin ortalama seviyesine göre kademeli ayar yapar. Doğrusal ve kübik örnekleme çıkışa uyarlama yöntemleridir. Ses çıkışı ve örnekleme sonraki dosyada değişir. EQ’da üç kişisel profil kaydedebilir, kazancı −18 ile +6 dB arasında ayarlayabilirsin.
- **L** tuşu yerel ses dosyasının yanındaki aynı adlı LRC veya TXT dosyasını açar. Kelime ve dolgu vurgusu satır süresinden tahmin edilir. Doğu Asya dillerinde okunuşlar macOS ile cihazda üretilir ve hatalı olabilir. **⌘⇧M** mini oynatıcıyı açar ve kapatır. Medya tuşları ön planda macOS’un ilettiği olaylara bağlıdır.
- Önbellek ayarı bellekteki kapakları kapsar. Proxy seçimi yeniden açılışta katalog ve kapak isteklerine uygulanır. Spotify akış kalitesi, çevrimdışı indirme ve Canvas bu sürümde kontrol edilemez.

## İlk bağlantı

1. **Spotify ile giriş yap** düğmesine bas. Açılan Spotify sayfasında hesabını seç ve Monify’a vermek istediğin izinleri kontrol et. Parolanı yalnızca Spotify’ın kendi sayfasına gir.
2. Monify, onay için dört dakika bekler. **Tarayıcıda aç** düğmesi aynı isteği yeniden açar. **İptal** veya Esc beklemeyi bitirir.
3. Spotify hesabının bağlandığını gördüğünde sekmeyi kapatabilirsin. Sonraki açılışlarda Monify, macOS Anahtar Zinciri’ndeki yenileme anahtarını kullanır. [İzin süresi dolarsa veya erişimi kaldırırsan](https://developer.spotify.com/personal/documentation/web-api/concepts/refresh-tokens) tekrar giriş gerekir.

Spotify’ın [masaüstü uygulamalarına sunduğu giriş yöntemi](https://developer.spotify.com/personal/documentation/web-api/concepts/authorization) PKCE’dir. Monify, spotify.com/pair cihaz kodu üretmez. Bağlantı ekranındaki sayaç onay için kalan süreyi gösterir.

**Geliştirici ayarı.** Spotify Developer Dashboard’da bu uygulamanın dönüş adresi tam olarak `http://127.0.0.1:43851/callback` olmalı. Önceden tanımlandıysa değiştirmeye gerek yok. Spotify “Invalid redirect URI” gösterirse uygulama sahibi bu adresi [dönüş adresleri](https://developer.spotify.com/documentation/web-api/concepts/redirect_uri) arasına eklemeli. Uygulamanın kimliği `src/spotify.rs` içindeki CLIENT_ID alanında bulunur. İstemci sırrı kullanılmaz.

## Arama ve oynatma

- **Ara** ya da ⌘K ile şarkı, albüm, sanatçı, çalma listesi, podcast veya sesli kitap ara. Spotify bağlantısı ya da URI de yapıştırabilirsin. **Tümü** ilk eşleşmeleri gösterir. **Şarkılar** gibi bir sekmede aşağı kaydırdıkça yeni sayfalar gelir. [Spotify araması](https://developer.spotify.com/documentation/web-api/reference/search) her içerik türü için sayfa başına en fazla 10 ve sorgu başına en fazla 1.000 sonuç sağlar. Hesap bölgesi, yayın hakları ve uygulama izinleri sonuçları etkiler. **Profiller**, arama sonuçlarındaki ve kitaplıktaki çalma listesi sahipleri arasında eşleşme arar. Tam kimlik için @kullanıcı veya Spotify profil bağlantısı gir. Doğrudan kimlik kısayolu hesabın varlığını doğrulamaz. Tüm profilleri Spotify’da aramak için **Spotify’da herkesi ara** düğmesine bas.
- Bir parçaya tıkladığında sıra, o parçadan başlayıp yüklenen en fazla 100 uygun parçayla oluşturulur. Spotify’ın erişim kısıtı bildirdiği parçalar soluk görünür. Kitaplık, son dinlenenler ve arama, çalar hazır olmadan da açılabilir. [Çalma listelerinin içeriğine erişim](https://developer.spotify.com/personal/documentation/web-api/reference/get-playlists-items) hesabın izinlerine bağlıdır.
- Bu Mac’te Spotify kuruluysa ilk parça seçiminde masaüstü uygulaması arka planda açılır. İki uygulamada aynı Spotify hesabını kullan. Monify cihaz adıyla eşleşen tek bir bilgisayar bulursa parçayı Spotify Connect ile orada başlatır. Eşleşme bulunamazsa **Oynatma cihazı** ekranından doğru bilgisayarı seç. **Monify · Web oynatıcı** seçeneğiyle dahili oynatıcıya geçebilirsin. İnternet ve Premium gerektiren [Spotify Web Playback SDK](https://developer.spotify.com/documentation/web-playback-sdk) uygulamanın içindeki WebKit görünümünde yüklenir. Spotify, gömülü WKWebView desteğini ayrıca garanti etmiyor. Çalar hazır olmazsa **Ayarlar → Oynatma cihazı → Başlat** ile yeniden başlatabilir veya kullanılabilir bir Spotify Connect cihazı seçebilirsin.
- **Yerel dosyalar** ile hesapsız dinle. Pencereye sürükleyerek ya da **Dosya ekle** düğmesiyle dosya ekleyebilirsin. **FX Studio** yerel ses için 6 veya 12 bantlı EQ, otomatik kazanç, sınırlayıcı, canlı spektrum, 7 efekt ve 12 profil sunar. Bir noktayı sürükleyerek ayarla veya çift tıklayarak sıfırla. Spotify yayını bu ses işlemcisinden geçmez.
- **Temalar** sayfasında Liquid Glass ve düz görünüm, Monify paleti ve 11 ek renk paleti var. **Kitaplığın** başlığından kenar çubuğunu daraltabilirsin.

## Veri ve gizlilik

- Bağlantı sırasında yalnızca bu Mac’te, 127.0.0.1 üzerinde geçici bir onay sunucusu çalışır. Geri dönüş adresini ve tek kullanımlık durum bilgisini doğrular. Yetki kodu [PKCE](https://developer.spotify.com/documentation/web-api/tutorials/code-pkce-flow) ile değiştirilir. Giriş tamamlandığında sunucu kapanır.
- Spotify erişim anahtarı yalnızca bellekte kalır. WebKit, erişim anahtarını uygulamanın yerel mesaj kanalı üzerinden alır. SDK, sdk.scdn.co üzerinden yüklenir. WebKit’in web verileri geçicidir. Katalog ve oynatma komutları api.spotify.com’a, kapak istekleri Spotify’ın görsel sunucularına gider.
- Kalp düğmesi Spotify içeriklerinde hesabındaki kitaplığı, yerel dosyalarda Mac’teki favorileri değiştirir. Erişim kapsamları `src/spotify.rs` içinde SCOPES ile tanımlıdır.
- **Ayarlar → Çıkış yap** uygulamadaki oturumu sonlandırır ve yenileme anahtarını Anahtar Zinciri’nden siler. İzni Spotify tarafında kaldırmak için [hesap izinleri](https://www.spotify.com/account/apps/) sayfasını kullanabilirsin.
- `~/Library/Application Support/Monify Studio/settings.json` dosyasında yerel dosya yolları, yerel favoriler, ses ve görünüm tercihleri saklanır. Hesap anahtarları, Spotify kataloğu, arama sorguları ve Spotify sesleri bu dosyaya yazılmaz. Ayrı bir analitik hizmeti yoktur.

## Derleme ve sınama

Rust, güncel Xcode komut satırı araçları ve Metal destekli bir Mac gerekir. Derleme betiği paketi kullanıcının derleme önbelleğindeki ayrı bir klasöre yazar. Varsayılan imza yerel kullanım içindir.

```sh
./scripts/build-mac.sh
cargo fmt --package monify-studio --check
cargo clippy --locked --release -p monify-studio --no-deps --all-targets -- -D warnings
cargo test --release --locked -p monify-studio -- --include-ignored --test-threads=1
cargo test --release --locked -p rust-glass --lib -- --include-ignored --test-threads=1
cargo test --release --locked -p rustify-audio --lib
node --test scripts/player-test.mjs
./scripts/sdk-smoke.sh
./scripts/decoder-tests.sh
target/release/monify-studio --preview
```

Uygulama testleri varsayılan çıkışa sessizlik gönderir ve Anahtar Zinciri’nde ayrı bir geçici kayıt oluşturup siler. Yerel giriş sunucusunun testinde örnek yanıtlar kullanılır. Node testi WebKit mesajlarını çevrimdışı sınar. SDK testi internetten gerçek oynatıcıyı yükler ve kimlik bilgisi göndermeden ilk anahtar isteğinde durur. Hesap onayı ve gerçek yayın ayrı doğrulama gerektirir. Ses çözücü testleri FFmpeg ve Python 3 ister. FFmpeg yolu FFMPEG değişkeniyle seçilebilir. `--preview`, örnek verilerle `docs/previews` klasöründe ekran görüntüleri üretir.

## Kaynaklar ve sınırlar

[İnceleme](docs/RUSTIFY-INCELEME.md) ve [Rustify envanteri](docs/rustify-paketler.csv) referans projeye aittir. [Monify bağımlılıkları](docs/monify-paketler.csv), [lisans ifadeleri](docs/monify-lisanslar.tsv) ve [macOS bildirimleri](licenses/Cargo-macOS.txt) bu uygulamaya aittir. scripts/notices.py yüklü Cargo bağımlılıklarından bildirim dosyasını yeniden üretir.

- [Rustify 0.2.1](https://github.com/Davidonchik/rustify/releases/tag/v0.2.1) kaynaklarından vendor/rustify-audio ve themes altındaki CSS dosyaları [MIT](licenses/Rustify-MIT.txt) koşullarıyla eklendi. Harici ses dosyalarına bağlı dört upstream testi ve onlara özel yardımcılar çıkarıldı. Kalan ses işleme kodu bu sürümden geliyor. Symphonia için crates.io sürümü kullanılıyor. Yerel test sinyalleri dağıtımın parçası değil.
- Aynı sürümün vendor/rust-glass kopyası [MIT](licenses/rust-glass-MIT.txt) veya [Apache-2.0](licenses/rust-glass-Apache.txt) lisanslı. Yazı tipleri sistemden gelir. Monify simgesi bu bilgisayardaki önceki Monify paketinden alındı.
- Arayüz ve uygulama mantığı Monify Studio'ya ait. Spotify AB ile resmî bir ilişkisi yoktur. Spotify içerik koruma bileşenleri, bağımsız Spotify ses çözümü, çevrimdışı Spotify indirmeleri, DJ, Canvas, şarkı sözü kaynakları, Discord, 39 dil ve diğer işletim sistemi sürümleri bu pakete dahil değil. Herhangi bir mağaza veya dağıtım için onay alınmadı. [Spotify platform politikası](https://developer.spotify.com/policy) ayrıca geçerlidir.
