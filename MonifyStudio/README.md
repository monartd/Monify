# Monify 0.5.0

Windows x64 ve Apple Silicon Mac için Türkçe müzik uygulaması. Önceki macOS Studio sürümünün ayarları ve kayıtlı oturumu korunur.

## Windows

[Kurulum, güncelleme, kısayollar ve testler](docs/WINDOWS.md) · [Dağıtım incelemesi](docs/DISTRIBUTION.md) · [Özel lisans](LICENSE) · [Üçüncü taraf bildirimleri](THIRD_PARTY_LICENSES)

[Windows x64 kurucusunu indir](https://github.com/monartd/Monify/releases/download/v0.5.0/Monify-Setup-x64.exe). Spotify yayını Monify tarayıcı sekmesini, yerel dosyalar Windows ses çıkışını kullanır. Aşağıdaki WebKit, Anahtar Zinciri ve sistem sesi yönergeleri macOS içindir.

## Sinema ve görünüm

- Bir parça çalarken alt çubuktan **Sinema** düğmesine bas. Dar pencerede aynı yerde genişletme simgesi görünür. Sağ üstteki simge tam ekranı açıp kapatır. **Esc** veya çarpı ile önceki sayfaya dönebilirsin. İlerleme, ses ve çalma sırası korunur.
- **Ayarlar → Görünüm → Temalar** sayfasında 20 renk paleti var. Bir palet seçtiğinde arka plan, paneller, kartlar, metinler, düğmeler ve oynatıcı birlikte değişir.
- **Arka plan** seçimi paletten bağımsızdır. **Tema** paletin zeminini, **Şarkı kapağı** bulanık ve karartılmış kapağı, **Animasyon** hareketli arka planı gösterir. Kapak yoksa tema renkleri kullanılır. **Sabit renk** için dokuz hazır renkten birini seçebilir veya renk seçiciyi kullanabilirsin. Açık tonlar okunabilirlik için koyulaştırılır.
- **Görünüm** bölümünde çerçeve ve düğmelerin köşelerini ayrı ayrı ayarla. Tam ekran ve büyütülmüş pencere kenarlarını macOS yönetir. **Yazı tipi** listesindeki her ad kendi yazı tipiyle görünür. Monify, bu Mac’te kurulu ve Türkçe karakterleri destekleyen 16 aileye kadar seçenek sunar. **Yazı kalınlığı** için İnce, Normal, Orta veya Kalın seçebilirsin.
- Değişiklikler anında uygulanır ve kaydedilir. **Varsayılana dön** düğmesi Temalar sayfasında paleti, görünüm stilini ve arka planı sıfırlar. Görünüm başlığındaki düğme ayrıca köşeleri, yazı tipini, kalınlığı ve diğer görünüm ayarlarını sıfırlar. Hesabın ve dosyaların korunur.

## Akıllı karıştırma

Oynatıcıdaki karıştırma düğmesiyle veya **Ayarlar → Çalma → Karıştırma** satırından Kapalı, Normal ve Akıllı arasında geçiş yapabilirsin. Akıllı modda simge yıldıza dönüşür. Monify çalan şarkıyı korur, son dinlenenleri geriye alır ve mümkün olduğunda peş peşe aynı sanatçıyı veya albümü çalmaz. Beğenilerin, oturumda dinleme sıklığın ve yüklenen en çok dinlenenler listesi sıralamayı etkiler.

Monify, aynı kaynaktaki yüklü parçalar arasından sanatçı, albüm, tür veya tempo benzerliğine göre öneriler ekler. Sırada ve oynatıcıda yıldızlı parçalar öneridir. Uygun parça bulunamazsa yalnızca listen çalar. Akıllı modu kapatınca liste eski sırasına döner. Çalan bir öneri varsa önce o biter. Podcast ve sesli kitap bölümlerine öneri eklenmez.

## Podcast ve sesli kitaplar

Ana sayfadaki **Podcast’ler** ve **Sesli kitaplar** sekmelerinde kitaplığın ve katalog sonuçları ayrı yüklenir. Bir başlık seçip bölümüne tıkla. Bu sekmelerde arama yaptığında ilgili içerik türü seçili kalır. [Spotify kataloğu](https://developer.spotify.com/documentation/web-api/reference/search) hesap ülkesine ve erişim izinlerine bağlıdır. Erişime kapalı bölümler soluk görünür.

## Ses seçenekleri

Ekolayzır ekranında bir profil ve bir efekti birlikte kullanabilirsin. **Efektsiz** seçimi bant ayarlarını korur. Kişisel profiller bölümünde bu ikiliyi kaydedebilirsin.

- Yeni profiller arasında Hip-Hop, Trap, R&B, Pop, Metal, Techno, House, Indie, Piyano, Sinema, Bas azalt ve Yumuşak tiz var.
- Tremolo ses düzeyini, Vibrato perdeyi, Otomatik pan ise stereo konumu değiştirir. Flanger dalgalı bir tını, Kısa yankı tek bir tekrar ekler. Drive, Bit Crusher ve Ring Mod sesin dokusunu değiştirir.

## Çalan sesi ayarlama

- Yerel bir dosya çalarken alt çubuktaki sürgü simgesinden **Ekolayzır** ekranını aç. Bantlar ve efektler anında uygulanır.
- **Devre dışı** düğmesine basarak ekolayzırı etkinleştir. **Etkin** düğmesine tekrar basarak kapat. Sistem çıkışında bu işlem aynı çıkışı kullanan diğer uygulamaların sesini de etkiler. Monify ayrıca onay sormaz. macOS ilk kullanımda sistem sesi izni isteyebilir. Mikrofon kullanılmaz, ses diske yazılmaz veya gönderilmez.
- Grafikteki 40 çubuk sesin frekans dağılımını canlı gösterir. Sürüklenebilen noktalar bant kazançlarını ayarlar. **Yanıt** ek bir çizgi gösterir. **Ses işleniyor** anlık çıkışta fark ölçüldüğünü belirtir, sesin hangi uygulamadan geldiğini belirlemez.
- [Core Audio](https://developer.apple.com/documentation/coreaudio/capturing-system-audio-with-core-audio-taps) ile çalışan bu seçenek macOS 14.2 ve üstünde tek stereo çıkış akışı olan, giriş kanalı bulunmayan aygıtları destekler. Çıkış değişirse, başlangıçta 8 saniye ses gelmezse veya 1 dakika sessizlik olursa durur. Yerel dosyaya geçildiğinde yerel işlemci devralır.
- Uzak Connect cihazlarına uygulanamaz. [Spotify SDK](https://developer.spotify.com/documentation/web-playback-sdk/reference) Monify’ın yerel işlemcisine ses örneği vermez. Korumalı sesler veya Monify’ın kendi işlemindeki sesler Mac çıkış moduna ulaşmayabilir. Bu durumda **Etkin** düğmesine basarak ekolayzırı kapat.

## Spotify listesi kaydetme

Listede **Kaydet** düğmesine bas. Önceki bir sürümden kalan oturumda **İzinleri yenile** görürsen bu düğmeye basıp Spotify onayını tamamla. Monify listeyi tekrar açar. Kaydetmek için **Kaydet** düğmesine bas. [Spotify kitaplık izinleri](https://developer.spotify.com/documentation/web-api/reference/save-library-items) liste eklemek ve kaldırmak için `playlist-modify-public`, sanatçı takibi için `user-follow-read` ve `user-follow-modify` gerektirir. Gerekirse **Ayarlar → Oynatma cihazı → İzinleri yenile** yolunu kullanabilirsin.

## Bu Mac’te oynatma

Bir şarkıya tıkladığında Monify kendi oynatıcısını kullanır. Spotify masaüstü uygulamasını aramaz, açmaz veya otomatik seçmez. Spotify’dan tam parça dinlemek için internet ve [Premium](https://developer.spotify.com/documentation/web-playback-sdk/howtos/web-app-player) gerekir.

- İlk girişten sonra kayıtlı oturum otomatik yenilenir. Eski bir oturumla oynatma izni hatası alırsan **Ayarlar → Oynatma cihazı → İzinleri yenile** ile Spotify’ın istediği izinleri bir kez onaylayabilirsin. Bu sürüm [oynatıcı için belgelenen](https://developer.spotify.com/documentation/web-playback-sdk/howtos/web-app-player) `user-read-email` iznini de ister. Monify e-posta adresini kaydetmez. Geçici ağ hatasında **Tekrar dene** kayıtlı oturumu kullanır.
- WebKit tıklama isterse **Sesi etkinleştir** düğmesine bas. Bağlantı kesilirse **Ayarlar → Oynatma cihazı → Bu Mac · Monify → Yeniden dene** ile çaları tekrar başlatabilirsin. Başlamayan bir parçayı yeniden denemek için bekleyen seçimi korur. Oynatma ekranı SDK’dan gelen zaman bilgisini kullanır.
- Spotify [desteklenen tarayıcılar](https://developer.spotify.com/documentation/web-playback-sdk) arasında gömülü WKWebView’u ayrıca belirtmiyor. Gömülü oynatıcı bu Mac’te çalışmazsa **Monify · Tarayıcı oynatıcısı → Tarayıcıda aç** seçeneğini kullan. Monify geçerli oturumla bu Mac’te geçici bir sayfa açar. Kontroller uygulamada kalır. Dinlerken bu sekmeyi açık tut. Sekmeyi kapatmak veya başka bir oynatıcı seçmek bağlantıyı sonlandırır. Bu seçenek kendiliğinden açılmaz.
- Başka bir cihazı kullanmak için **Spotify Connect** listesinden elle seç. Monify bir sonraki açılışta kendi oynatıcısıyla başlar.

## Akıcılık ve hareket

**Ayarlar → Görünüm → FPS sınırı** bölümünden 30, 60, 120, 165, 180 veya 200 FPS seçebilirsin. Varsayılan üst sınır 200 FPS. Seçim anında uygulanır ve sonraki açılış için kaydedilir. Gerçek hız ekranın yenileme hızına ve bilgisayarın çizim süresine bağlıdır. Sabit bir ekranda uygulama sürekli kare üretmez.

**Hafif cam paneller** varsayılan olarak açıktır. Büyük panellerde arka planı yeniden bulanıklaştırma yükünü azaltır. Tam cam efektine dönmek için bu seçeneği kapat.

Ana sayfa, kitaplık ve arkadaş panelinde fare tekerleğinin her adımı birkaç kareye yayılır. Trackpad hareketlerinde macOS’un doğal yavaşlaması korunur. Çubuğu sürüklediğinde içerik doğrudan işaretçiyi takip eder. **Hareketi azalt** açıkken kaydırma geçişleri de kapanır.

**Arka plan → Animasyon** seçiliyken arka plan kapaktaki renklerin dağılımını izler. Hareketin hızı varsa yerel dosyadaki BPM veya tür etiketinden gelir. Diğer durumlarda parça ve albüm adlarındaki tarz ipuçları ve kapak tonları kullanılır. Kapak yoksa normal temanın renkleri kullanılır. Ses işlemcisi çalışırken bas, orta ve tiz seviyeleri de hareketi etkiler. Parçayı duraklatınca hareket durur. Kapakların, oynatma ve beğeni düğmelerinin, ayar anahtarlarının ve seçimlerin hareketini **Hareketi azalt** ile kapatabilirsin.

## Diğer seçenekler

- Ayarlarda **Dil / Language** ile temel arayüz dilini değiştir. Bazı gelişmiş ayarlar ve açıklamalar Türkçe kalır. Yerleşim satır ve kart aralıklarını, widget boyutu genel yakınlaştırmayı değiştirir.
- Profilin yanındaki simge **Arkadaş etkinliği** panelini açar. Eklediğin adlar [ListenBrainz](https://listenbrainz.readthedocs.io/en/latest/users/api/core.html) hizmetine yalnızca açık dinlemeleri sorgulamak için gönderilir. Spotify arkadaş listesi aktarılmaz. Panel açıkken beş dakikada bir yenilenir. Düşük veride elle yenile. Bu mod küçük kapak ister ve liste sayfalamayı elle yapar. Spotify yayın hızını değiştirmez.
- Yerel dosyalarda **Ton** ve **Tempo** birbirinden bağımsızdır. RMS dengeleme, çalan sesin ortalama seviyesine göre kademeli ayar yapar. Doğrusal ve kübik örnekleme çıkışa uyarlama yöntemleridir. Ses çıkışı ve örnekleme sonraki dosyada değişir. EQ’da üç kişisel profil kaydedebilir, kazancı −18 ile +6 dB arasında ayarlayabilirsin.
- **L** tuşu yerel ses dosyasının yanındaki aynı adlı LRC veya TXT dosyasını açar. Kelime ve dolgu vurgusu satır süresinden tahmin edilir. Doğu Asya dillerinde okunuşlar macOS ile cihazda üretilir ve hatalı olabilir. **⌘⇧M** mini oynatıcıyı açar ve kapatır. Medya tuşları ön planda macOS’un ilettiği olaylara bağlıdır.
- Önbellek ayarı bellekteki kapakları kapsar. Proxy seçimi yeniden açılışta katalog ve kapak isteklerine uygulanır. Spotify akış kalitesi, çevrimdışı indirme ve Canvas bu sürümde kontrol edilemez.

## İlk bağlantı

1. **Spotify ile giriş yap** düğmesine bas. Açılan Spotify sayfasında hesabını seç ve Monify’a vermek istediğin izinleri kontrol et. Parolanı yalnızca Spotify’ın kendi sayfasına gir.
2. Monify, onay için dört dakika bekler. **Tarayıcıda aç** düğmesi aynı isteği yeniden açar. **İptal** veya Esc beklemeyi bitirir.
3. Spotify hesabının bağlandığını gördüğünde sekmeyi kapatabilirsin. Sonraki açılışlarda Monify, macOS Anahtar Zinciri’ndeki yenileme anahtarını kullanır. [İzin süresi dolarsa veya erişimi kaldırırsan](https://developer.spotify.com/personal/documentation/web-api/concepts/refresh-tokens) tekrar giriş gerekir.

Spotify’ın [masaüstü uygulamalarına sunduğu giriş yöntemi](https://developer.spotify.com/personal/documentation/web-api/concepts/authorization) PKCE’dir. Spotify’ın [televizyonlar için anlattığı PIN akışı](https://support.spotify.com/tr-tr/article/spotify-on-tv/) herkese açık uygulama yetkilendirme yöntemleri arasında yer almıyor. Monify spotify.com/pair kodu üretmez. Bağlantı ekranındaki sayaç onay için kalan süreyi gösterir.

**Geliştirici ayarı.** Spotify Developer Dashboard’da bu uygulamanın dönüş adresi tam olarak `http://127.0.0.1:43851/callback` olmalı. Önceden tanımlandıysa değiştirmeye gerek yok. Spotify “Invalid redirect URI” gösterirse uygulama sahibi bu adresi [dönüş adresleri](https://developer.spotify.com/documentation/web-api/concepts/redirect_uri) arasına eklemeli. Uygulamanın kimliği `src/spotify.rs` içindeki CLIENT_ID alanında bulunur. İstemci sırrı kullanılmaz.

## Arama ve oynatma

- **Ara** ya da ⌘K ile şarkı, albüm, sanatçı, çalma listesi, podcast veya sesli kitap ara. Spotify bağlantısı ya da URI de yapıştırabilirsin. **Tümü** ilk eşleşmeleri gösterir. **Şarkılar** gibi bir sekmede aşağı kaydırdıkça yeni sayfalar gelir. [Spotify araması](https://developer.spotify.com/documentation/web-api/reference/search) her içerik türü için sayfa başına en fazla 10 ve sorgu başına en fazla 1.000 sonuç sağlar. Hesap bölgesi, yayın hakları ve uygulama izinleri sonuçları etkiler.
- **Ara → Profiller** ad, `@kimlik` ve profil bağlantılarını Monify içinde gösterir. Profil araması tarayıcı ya da Spotify uygulaması açmaz. [Arama API’si](https://developer.spotify.com/documentation/web-api/reference/search) kullanıcı adlarını doğrudan aramadığı için sonuçlar mevcut oturumdaki profiller, kimlik sorgusu ve erişilebilen çalma listesi sahipleriyle sınırlıdır. Ad araması ilk beş sayfaya kadar liste tarar. Düşük veri modunda bir sayfa taranır.
- Bir karta tıkladığında profil ve erişilebilen listeler açılır. Fotoğraf yoksa baş harfler gösterilir. Profil listelerine erişim kısıtlıysa önceki katalog aramalarından bilinen listeler ayrı bir başlıkta gösterilir. Dizin oturum kapatıldığında temizlenir.
- **Ayarlar → Çalma → Parça geçişi** için Kapalı, 1, 3 veya 6 saniye seçebilirsin. Varsayılan 3 saniyedir. Otomatik geçiş açıkken uyumlu yerel dosyalarda sonraki parça önceden hazırlanır ve iki parça aynı ses çıkışında çapraz geçişle çalınır. Kısa parçalarda süre kısalır. Monify’ın gömülü ve tarayıcıdaki Spotify oynatıcıları sırada yeni bir parça olduğunda ses seviyesini önce azaltır, sonra yükseltir. Spotify içerikleri üst üste çalınmaz. Ağ yükleme süresi ile harici Connect aygıtlarındaki geçişler Monify’ın denetimi dışındadır.
- Bir parçaya tıkladığında sıra, o parçadan başlayıp yüklenen en fazla 100 uygun parçayla oluşturulur. Spotify’ın erişim kısıtı bildirdiği parçalar soluk görünür. Kitaplık, son dinlenenler ve arama, çalar hazır olmadan da açılabilir. [Çalma listelerinin içeriğine erişim](https://developer.spotify.com/personal/documentation/web-api/reference/get-playlists-items) hesabın izinlerine bağlıdır.
- **Yerel dosyalar** ile hesapsız dinle. Pencereye sürükleyerek ya da **Dosya ekle** düğmesiyle dosya ekleyebilirsin. **FX Studio** yerel ses için 6 veya 12 bantlı EQ, otomatik kazanç, sınırlayıcı, canlı spektrum, 15 efekt ve 24 profil sunar. Bir noktayı sürükleyerek ayarla veya çift tıklayarak sıfırla. **Dosya çal** bir yerel dosyayı seçip EQ ile çalar ve mevcut sıranın yerini alır. Spotify çalıyorsa önce duraklama onayı beklenir. Spotify parçası çalarken **Kopyayla sürdür**, başlık, sanatçı ve süreyle eşleşen tek bir içe aktarılmış dosya bulursa onu kullanır. Aksi halde aynı parçanın dosyasını seçebilirsin. En fazla üç saniye süre farkı kabul edilir. Monify duraklama onayından sonra aynı konumdan yerel dosyayla devam eder. Çalar boşken **Test sesi** ile altı saniyelik aralıklı bir sinyal dinleyebilirsin. **Etkin / Devre dışı** ile etkisini karşılaştır. Sayfadan çıkmak testi durdurur. [Spotify oynatıcısı](https://developer.spotify.com/documentation/web-playback-sdk/reference) yayını bu ses işlemcisine iletmez.
- **Temalar** sayfasında Liquid Glass ve düz görünüm, Monify paleti ve 19 ek renk paleti var. **Kitaplığın** başlığından kenar çubuğunu daraltabilirsin.

## Veri ve gizlilik

- Bağlantı sırasında yalnızca bu Mac’te, 127.0.0.1 üzerinde geçici bir onay sunucusu çalışır. Geri dönüş adresini ve tek kullanımlık durum bilgisini doğrular. Yetki kodu [PKCE](https://developer.spotify.com/documentation/web-api/tutorials/code-pkce-flow) ile değiştirilir. Giriş tamamlandığında sunucu kapanır.
- Spotify erişim anahtarı yalnızca bellekte kalır. WebKit, erişim anahtarını uygulamanın yerel mesaj kanalı üzerinden alır. SDK, sdk.scdn.co üzerinden yüklenir. WebKit’in web verileri geçicidir. Katalog ve oynatma komutları api.spotify.com’a, kapak istekleri Spotify’ın görsel sunucularına gider.
- İsteğe bağlı tarayıcı oynatıcısı yalnızca 127.0.0.1 üzerinde rastgele bir bağlantı noktası kullanır. Açılış bağlantısındaki tek kullanımlık bilgi sayfa açıldığında adres çubuğundan kaldırılır. Yalnızca bu sekmeye verilen geçici yetkiyle SDK kısa süreli erişim anahtarı isteyebilir. Spotify anahtarları URL’ye eklenmez. Yenileme anahtarı tarayıcıya verilmez. Bu seçenekte güvendiğin bir tarayıcı ve profil kullan.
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
./scripts/sdk-smoke.sh --local
./scripts/sdk-smoke.sh
./scripts/decoder-tests.sh
target/release/monify-studio --preview
```

Uygulama testleri varsayılan çıkışa sessizlik gönderir ve Anahtar Zinciri’nde ayrı bir geçici kayıt oluşturup siler. Yerel giriş sunucusunun testinde örnek yanıtlar kullanılır. Node testi WebKit mesajlarını çevrimdışı sınar. WebKit testi `--local` ile ağ kullanmadan sessiz bir WAV dosyasını başlatır ve duraklatır. SDK testi internetten gerçek oynatıcıyı yükler ve kimlik bilgisi göndermeden ilk anahtar isteğinde durur. Hesap onayı ve gerçek yayın ayrı doğrulama gerektirir. Ses çözücü testleri FFmpeg ve Python 3 ister. FFmpeg yolu FFMPEG değişkeniyle seçilebilir. `--preview`, örnek verilerle `docs/previews` klasöründe ekran görüntüleri üretir.

## Kaynaklar ve sınırlar

[İnceleme](docs/RUSTIFY-INCELEME.md) ve [Rustify envanteri](docs/rustify-paketler.csv) referans projeye aittir. [Monify bağımlılıkları](docs/monify-paketler.csv), [lisans ifadeleri](docs/monify-lisanslar.tsv) ve [macOS bildirimleri](licenses/Cargo-macOS.txt) bu uygulamaya aittir. scripts/notices.py yüklü Cargo bağımlılıklarından bildirim dosyasını yeniden üretir.

- [Rustify 0.2.1](https://github.com/Davidonchik/rustify/releases/tag/v0.2.1) kaynaklarından vendor/rustify-audio ve themes altındaki CSS dosyaları [MIT](licenses/Rustify-MIT.txt) koşullarıyla eklendi. Harici ses dosyalarına bağlı dört upstream testi ve onlara özel yardımcılar çıkarıldı. Kalan ses işleme kodu bu sürümden geliyor. Symphonia için crates.io sürümü kullanılıyor. Yerel test sinyalleri dağıtımın parçası değil.
- Aynı sürümün vendor/rust-glass kopyası [MIT](licenses/rust-glass-MIT.txt) veya [Apache-2.0](licenses/rust-glass-Apache.txt) lisanslı. Windows paketinde Inter (SIL OFL 1.1) bulunur. Diğer yazı tipleri sistemden gelir. Monify simgesinde siyah plak üzerinde beş neon kırmızı ekolayzer çubuğu bulunur.
- Arayüz ve uygulama mantığı Monify’a ait. Spotify AB ile resmî bir ilişkisi yoktur. Spotify içerik koruma bileşenleri, bağımsız Spotify ses çözümü, çevrimdışı Spotify indirmeleri, DJ, Canvas, şarkı sözü kaynakları, Discord, 39 dil ve diğer işletim sistemi sürümleri bu pakete dahil değil. Herhangi bir mağaza veya dağıtım için onay alınmadı. [Spotify platform politikası](https://developer.spotify.com/policy) ayrıca geçerlidir.
