# UMTLAUNCHER

Minecraft Java Edition için Türkçe arayüzlü, taşınabilir Windows başlatıcısı. Hesabını ve oyun sürümünü ana ekrandan seçebilir, oyun klasörüne ve ayarlara aynı panelden ulaşabilirsin.

**[Windows için indir · x64 ve ARM64](https://github.com/umutlab/UMTLAUNCHER/releases/download/v1.170.2/UMTLAUNCHER-1.170.2-Windows.zip)** · [Çeviriler dahil kaynak kodu](https://github.com/umutlab/UMTLAUNCHER/releases/download/v1.170.2/UMTLAUNCHER-1.170.2-Source.zip) · [Sürüm notları](https://github.com/umutlab/UMTLAUNCHER/releases/tag/v1.170.2)

![UMTLAUNCHER ana ekranında hesap ve sürüm seçimi, otomatik başlatma seçenekleri ve Oyuna Gir düğmesi](docs/umtlauncher.png)

*Türkçe ana panelin örnek verilerle oluşturulan önizlemesi.*

## İlk çalıştırma

1. Windows ZIP dosyasının tamamını yazma iznin olan boş bir klasöre çıkar.
2. Klasördeki `UMTLAUNCHER.exe` dosyasını çalıştır. Başlatıcının kullandığı Java 21 pakete dahildir.
3. Hesabını ve Minecraft sürümünü seçip **Oyuna Gir** düğmesine bas. İlk indirme için internet bağlantısı gerekir.

Taşınabilir sürüm oyun verilerini `game` klasöründe tutar. Güncellemeler elle yapılır. Yeni bir sürüme geçerken dünyalarını ve ayarlarını yedekle.

## Kaynaktan derleme

JDK 21 ve internet bağlantısı gerekir. Git ile indirirken dil dosyalarını da al.

```powershell
git clone --recurse-submodules https://github.com/umutlab/UMTLAUNCHER.git
cd UMTLAUNCHER
.\gradlew.bat test :packages:portable:zipPortableBuild
```

Release sayfasındaki `UMTLAUNCHER-1.170.2-Source.zip` dil dosyalarını içerir. Bu arşivi kullandıysan proje klasöründen doğrudan Gradle komutunu çalıştırabilirsin. Varsayılan çıktı `packages/portable/build/update/develop/portable.zip` dosyasıdır.

Arayüz Java Swing ve FlatLaf kullanır. Windows paketi, [C++ başlatıcısının](packages/portable/baseResources/src/Launch4LL.cpp) depodaki hazır `LL.exe` dosyasını `UMTLAUNCHER.exe` adıyla içerir.

## Kaynak ve lisans

UMTLAUNCHER, Legacy Launcher kaynak kodundan uyarlanmıştır. [Özgün lisans](LICENSE.txt), [üçüncü taraf bildirimleri](launcher/src/main/resources/LICENSE.txt) ve [çeviri projesi](https://github.com/LegacyLauncher/translations) ilgili hak sahiplerinin koşullarını açıklar. Kaynak kodun görünür olması sınırsız kullanım veya dağıtım izni vermez.

Bu bağımsız proje Mojang veya Microsoft tarafından geliştirilmemiştir ve onaylanmamıştır.
