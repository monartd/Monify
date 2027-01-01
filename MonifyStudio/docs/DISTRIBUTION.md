# Windows dağıtım incelemesi

## Durum

Monify 0.5.0 için herkese açık kararlı sürüm dağıtımı seçildi. Aşağıdaki konular hâlâ açık. Sürüm etiketi, üçüncü taraf izinlerinin doğrulandığı anlamına gelmez.

- Spotify Web Playback SDK çalışırken dışarıdan yüklenir. [Spotify Geliştirici Politikası, bölüm III.11](https://developer.spotify.com/policy) temel deneyimi taklit eden istemciler için önceden yazılı izin şartı getirir. Monify için bu izni veya istisnayı belgeleyen bir dosya bulunmadı. Aynı politikanın yayın, görseller, adlandırma ve marka bölümleri de incelenmeli.
- `assets/MonifyMark@2x.png`, bundan üretilen Windows simgesi ve `assets/Monify.icns` için ayrı dağıtım belgesi yok. Önizleme ekranlarındaki üçüncü taraf resimlerinin yeniden yayımlama hakkı da doğrulanamadı. Taslaklar ve önizlemeler Windows kurucusunda bulunmaz.
- macOS bağımlılığı [dispatch 0.2.0](https://crates.io/crates/dispatch/0.2.0) Steven Sheldon ve MIT beyanını içeriyor. Paket ve [kaynak ağacında](https://github.com/SSheldon/rust-dispatch/tree/82d6c7a5b75dc0c71c3f46f87bb6c16a476f7748) özgün bir lisans veya telif bildirimi bulunamadı. Atıf ve [standart MIT koşulları](https://opensource.org/license/mit) kayda alındı. Bu paket Windows hedefine bağlı değildir.
- Paket için Authenticode imzası sağlanmadı. Gerçek Windows donanımı üzerinde test, ses aygıtı ve oturum doğrulaması yapılmalı.

## Kapsam

[Özel lisans](../LICENSE) yalnızca özgün Monify çalışmalarına uygulanır. [Bağımlılık envanteri](monify-paketler.csv) kilitli çalışma alanındaki 501 dış paket ile üç yerel paketi kapsar. [SPDX listesi](monify-lisanslar.tsv) platformlara özel ve geliştirme bağımlılıklarını da içerir. [Bildirim dosyası](../THIRD_PARTY_LICENSES) Windows x64 ve macOS arm64 hedeflerinin normal ve derleme bağımlılıklarını içerir. İki hedef arasında ortak paketler vardır.

| Bileşen | Lisans ve işlem |
| --- | --- |
| rustify-audio ve CSS temaları | Rustify MIT atfı eklendi. |
| rust-glass ve çizimle üretilen arayüz simgeleri | MIT veya Apache 2.0. İki bildirim de korundu. |
| Inter | Windows için değiştirilmemiş yazı tipi ve [SIL OFL 1.1](../licenses/Inter-OFL.txt) metni. Diğer aileler sistemden seçilir. |
| Symphonia | 12 MPL 2.0 paketi. Değiştirilmemiş kaynak arşivleri sürümleriyle bildirime eklendi. [Mozilla dağıtım açıklaması](https://www.mozilla.org/en-US/MPL/2.0/FAQ/) |
| self_cell | Apache 2.0 seçeneği kullanıldı. |
| Rust, LLVM-MinGW ve GCC çalışma zamanı | Standart kitaplık bildirimleri, MinGW ve LLVM lisansları ile GCC çalışma zamanı istisnası eklendi. Bağlayıcı bileşenlerinin nihai dağıtım değerlendirmesi ayrı tutulmalı. |
| Müzik ve ses | Paketlenmiş şarkı, kayıt veya örnek dosyası yok. Test sinyali uygulama içinde üretilir. |

## Tekrarlanabilir kontrol

`cargo metadata --format-version 1 --locked` çıktısını proje dışında bir JSON dosyasına kaydet. `python3 scripts/inventory.py <dosya> monify` ile envanteri, `python3 scripts/notices.py` ile bildirimleri güncelle. Sonraki sürümlerde eksik metinleri, hakları belirsiz dosyaları ve test uyarılarını yeniden incele. Bir güncellemenin gerçek sürüm ekinde [GitHub dosya özeti](https://docs.github.com/en/rest/releases/assets) bulunmalıdır.

## Temizlik ve doğrulama

Değişikliklerden önce proje dışındaki tam yedeğin gizli dosyaları dahil 8.609 girdisi dosya özetleri ve bağlantı hedefleriyle karşılaştırıldı. Temizlikte eski Cargo `target` dizini, `build/preview` altındaki 18 üretilmiş PNG, iki `.DS_Store` ve şu dört eski paket proje dışına alındı. Geçici kopyalar yedekle birebir karşılaştırıldıktan sonra kaldırıldı.

- `MonifyStudio-0.1.0-arm64.zip`
- `MonifyStudio-0.1.0-source.zip`
- `MonifyStudio-0.2.0-macOS-arm64.zip`
- `MonifyStudio-0.2.0-source.zip`

`build/branding` altındaki taslaklar ve belgelerdeki görseller korundu. Kullanılmadığı kesinleşmeyen kod veya bağımlılık silinmedi. Temizlik sonrasında macOS derlemesi başarılı oldu. İlk kontrolde 87 uygulama testi ve 18 tarayıcı testi geçti.

### Kurulum ve güncelleme denemesi

Windows x64 dosyaları Apple Silicon üzerinde Wine 11.23 ile ayrı bir kullanıcı dizininde çalıştırıldı. Kurulum ve kaldırma sessiz kipte sınandı. Etkileşimli kurulum ekranları ve gerçek bir Windows masaüstünde fare, klavye, ekran ölçekleme ve ses aygıtları henüz doğrulanmadı.

1. 0.4.99 test kopyası masaüstü kısayolu kapalı ve açık olarak iki ayrı denemede kuruldu. Test kopyası yerel sunucuyu kullandı ve bildirim eylemi otomatik tetiklendi.
2. Yerel sunucu sürüm sorgusuna ve kurucu indirmesine HTTP 200 döndürdü. Sürüm 0.5.0 oldu. Yeniden açılan sürecin dosyası, kurulan lisanslar ve kayıt defteri sürümü doğrulandı. Misafir modu, tema 4, %37 ses ve 120 FPS korundu.
3. Başlat menüsü ve isteğe bağlı masaüstü kısayolu kontrol edildi. Test işlemi kapatıldıktan sonra kaldırma çalıştırıldı. Uygulama, kısayollar ve kaldırma kaydı silindi. Ayar dosyası kaldı.
4. Dağıtım adayında yerel test sunucusu adresi bulunmadığı ve GitHub sürüm adresi bulunduğu doğrulandı. Bozuk indirme reddedildi. GitHub üzerinden uygulama içinden canlı kurulum ve gerçek Spotify oturumu sınanmadı.

Wine'ın MoltenVK katmanı `VK_ERROR_FEATURE_NOT_PRESENT` uyarıları verdi. Metal üzerinde `buffer robustness` ve `disabling primitive restart` desteklenmedi. Uygulama yeniden açıldı. Windows sürücüsüyle ayrıca doğrulama gerekiyor.

Kurucu SHA-256 değeri `8be819b30dc80efe1e47373a894b5cd3e9484cbdc4eb6a2d96738c1ceee70eba`. Her iki dosya için özetler `build/windows/SHA256SUMS.txt` içinde.

### Son test sonuçları

| Sınama | Geçti | Başarısız | Atlandı |
| --- | ---: | ---: | ---: |
| x64 Windows uygulama testleri, Wine | 83 | 0 | 4 |
| macOS uygulama testleri | 89 | 0 | 5 |
| rustify-audio | 64 | 0 | 2 |
| rust-glass | 98 | 0 | 3 |
| Node tarayıcı oynatıcısı | 18 | 0 | 0 |

Kurucu penceresi Wine üzerinden açıldı ve kapatıldı. Kurulum düğmeleri elle denenmedi. Windows testlerinin ilk turundaki iki macOS varsayımı düzeltildi. Oturum açılışında gömülü oynatıcı beklenmesi macOS'a özgüdür. Windows tarafında tarayıcı yayını için sistem EQ düğmesinin pasif kalması ve yerel ses için düğmenin EQ'yu açıp kapatması sınandı. Kütüphanelerin test kodundaki iki derleyici uyarısı giderildi. Son derlemelerde derleyici uyarısı görülmedi. Atlanan testler canlı hesap, Anahtar Zinciri, fiziksel ses çıkışı, özel ses dosyaları, grafik donanımı ve performans denemeleri gerektiriyor. İki platformun test kümeleri ortak testler içerir.
