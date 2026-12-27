# UMTLAUNCHER

Minecraft Java Edition için Türkçe arayüzlü, Rust ile yazılmış Windows başlatıcısı. Sodium ve diğer performans modlarını seçtiğin sürüme göre kendisi indirir.

| Windows x64 | Boyut | Hangisini seçmeliyim? |
| --- | ---: | --- |
| **[Setup indir](https://github.com/umutlab/umtlauncher/releases/latest/download/UMTLAUNCHER-Setup.exe)** | 6 MB | Kurulum sihirbazı, Başlat menüsü ve isteğe bağlı masaüstü kısayolu |
| **[Portable indir](https://github.com/umutlab/umtlauncher/releases/latest/download/UMTLAUNCHER-Portable.exe)** | 9 MB | Kurulum gerektirmez, tek dosyadır |

[Sürüm notları ve SHA-256 değerleri](https://github.com/umutlab/umtlauncher/releases/latest)

![UMTLAUNCHER ana ekranı: hesap ve sürüm seçimi, Oyuna Gir düğmesi](docs/umtlauncher.png)

## Özellikler

- Microsoft hesabı ve çevrimdışı oyuncu adı
- Mojang sürümleri ile kurulu Fabric, Forge ve OptiFine profilleri
- **Performans modu:** Fabric üzerinde Sodium, Lithium, FerriteCore, ImmediatelyFast ve EntityCulling. Modlar [Modrinth](https://modrinth.com)'ten indirilir, özetleri doğrulanır ve kendi `mods` klasörüne karışmaz.
- Deneysel seçenek: oyunun bazı matematik işlemlerini Rust koduna taşıyan [Oxidizium](https://modrinth.com/mod/oxidizium)
- Gereken Java sürümünü Mojang'dan kendisi indirir

Minecraft'ın kendisi ve modları Java ile çalışır. Rust ile yazılan kısım başlatıcıdır; FPS artışı performans modlarından gelir.

### Ölçümler

Ryzen 5 5500 ve RTX 3050, Minecraft 26.4.1, 16 chunk görüş mesafesi, aynı dünyada dönen kamera:

| | Ortalama FPS | Menüye kadar geçen süre |
| --- | ---: | ---: |
| Modsuz | 720–749 | 10,6–11,0 sn |
| Performans modu | 1006–1279 | 14,2–15,4 sn |

Performans modu FPS'i artırır, açılışı ise yaklaşık 4 saniye uzatır. Sonuçlar bilgisayara ve dünyaya göre değişir.

## Kullanım

**Setup** varsayılan olarak `%LOCALAPPDATA%\Programs\UMTLAUNCHER` klasörüne kurulur. Kaldırma işlemi oyun verilerini korur.

**Portable** dosyasını yazma iznin olan bir klasöre koy. Verilerini yanındaki `UMTLAUNCHER-Data` klasöründe tutar; taşırken ikisini birlikte kopyala.

Minecraft dosyalarını ilk kez indirmek ve çevrimiçi oturum açmak için internet gerekir.

Komut satırından da başlatabilirsin:

```powershell
.\UMTLAUNCHER.exe --play 26.4.1 --name Oyuncu
```

### 1.170 (Java) sürümünden geçiş

Setup eski sürümün üzerine kurulur. Dünyalar, kaynak paketleri ve kurulu oyun sürümleri kalır, çevrimdışı oyuncu adları içe aktarılır. Microsoft hesabına yeniden giriş yapman gerekir.

2.0 ile kaldırılanlar: Ely.by hesapları, Türkçe dışındaki diller, çökme çözümleyicisi, özel Java yolu, oyun klasörü, pencere boyutu ve ekran kartı seçimi, ARM64 için ayrı derleme.

## Kaynaktan derleme

[Rust](https://rustup.rs) (MSVC) gerekir. Setup için ayrıca Inno Setup 6 kullanılır.

```powershell
git clone https://github.com/umutlab/umtlauncher.git
cd umtlauncher
cargo test
cargo build --release
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" setup.iss
```

Portable dosyası `target\release\UMTLAUNCHER.exe`, Setup ise `build\UMTLAUNCHER-Setup.exe` konumundadır.

## Lisans

2.0 kaynak kodu sıfırdan yazıldı ve henüz bir açık kaynak lisansı seçilmedi. Kullanılan Rust paketlerinin bildirimleri [THIRD-PARTY.txt](THIRD-PARTY.txt) dosyasındadır. Performans modları pakete dahil değildir; her biri kendi lisansıyla Modrinth'ten indirilir.

Bu bağımsız proje Mojang veya Microsoft tarafından geliştirilmemiştir ve onaylanmamıştır.
