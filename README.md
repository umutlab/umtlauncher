# UMTLAUNCHER

Minecraft Java Edition için Türkçe arayüzlü Windows başlatıcısı. Hesabını ve oyun sürümünü ana ekrandan seçebilir, oyun klasörüne ve ayarlara aynı panelden ulaşabilirsin.

**[UMTLAUNCHER.exe indir · Windows x64 ve ARM64](https://github.com/umutlab/umtlauncher/releases/latest/download/UMTLAUNCHER.exe)** · [Sürüm notları](https://github.com/umutlab/umtlauncher/releases/latest)

![UMTLAUNCHER ana ekranında hesap ve sürüm seçimi, otomatik başlatma seçenekleri ve Oyuna Gir düğmesi](docs/umtlauncher.png)

*Türkçe ana panelin örnek verilerle oluşturulan önizlemesi.*

## İlk çalıştırma

1. **UMTLAUNCHER.exe** dosyasını indir ve çalıştır. Windows'ta .NET Framework 4.8 önerilir.
2. İlk açılışta Java 21 ve başlatıcı dosyaları indirilir (yaklaşık 154 MiB). İndirilen paketin SHA-256 değeri doğrulandıktan sonra kurulum tamamlanır.
3. Hesabını ve Minecraft sürümünü seçip **Oyuna Gir** düğmesine bas. Sonraki açılışlarda aynı EXE yerel kurulumu kullanır.

Kurulum klasörü `%LOCALAPPDATA%\umtlauncher\1.170.2`, oyun klasörü ise bunun içindeki `game` dizinidir. Önceki taşınabilir sürümdeki dünyalar otomatik taşınmaz. Yeni sürüme geçerken dünyalarını ve ayarlarını yedekle.

## Kaynaktan derleme

JDK 21 ve internet bağlantısı gerekir. Git ile indirirken dil dosyalarını da al.

```powershell
git clone --recurse-submodules https://github.com/umutlab/umtlauncher.git
cd umtlauncher
.\gradlew.bat test :packages:portable:zipPortableBuild
.\packages\windows\build.ps1
```

Gradle taşınabilir paketi `packages/portable/build/update/develop/portable.zip` konumunda üretir. PowerShell betiği ise [C# indirme aracını](packages/windows/Launcher.cs) Windows'taki .NET Framework derleyicisiyle `build/release/UMTLAUNCHER.exe` olarak derler.

EXE, [runtime dalındaki sabit sürümü](https://github.com/umutlab/umtlauncher/tree/bcb257da5bc4c39e4d60e11fc26d7bd157587f84) indirir. Kendi paketin için ZIP'i sırasıyla 40 MiB'lık parçalara ayırıp `windows.0`, `windows.1` şeklinde yayımla. Derlemeden önce Launcher.cs içindeki BaseUrl, Size ve Digest değerlerini güncelle.

Arayüz Java Swing ve FlatLaf kullanır. Windows paketi, [C++ başlatıcısının](packages/portable/baseResources/src/Launch4LL.cpp) depodaki hazır `LL.exe` dosyasını `UMTLAUNCHER.exe` adıyla içerir.

## Kaynak ve lisans

UMTLAUNCHER, Legacy Launcher kaynak kodundan uyarlanmıştır. [Özgün lisans](LICENSE.txt), [üçüncü taraf bildirimleri](launcher/src/main/resources/LICENSE.txt) ve [çeviri projesi](https://github.com/LegacyLauncher/translations) ilgili hak sahiplerinin koşullarını açıklar. Kaynak kodun görünür olması sınırsız kullanım veya dağıtım izni vermez.

Bu bağımsız proje Mojang veya Microsoft tarafından geliştirilmemiştir ve onaylanmamıştır.
