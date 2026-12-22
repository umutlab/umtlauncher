# UMTLAUNCHER

Minecraft Java Edition için Türkçe arayüzlü Windows başlatıcısı. Hesabını ve oyun sürümünü ana ekrandan seçebilir, oyun klasörüne ve ayarlara aynı panelden ulaşabilirsin.

| Windows x64 ve ARM64 | Boyut | Hangi sürümü seçmeliyim? |
| --- | ---: | --- |
| **[Setup indir](https://github.com/umutlab/umtlauncher/releases/latest/download/UMTLAUNCHER-Setup.exe)** | 113 MiB | Java 21 dahil kurulum sihirbazı, Başlat menüsü ve isteğe bağlı masaüstü kısayolu |
| **[Portable indir](https://github.com/umutlab/umtlauncher/releases/latest/download/UMTLAUNCHER-Portable.exe)** | 381 KiB | Kurulum gerektirmez. İlk açılışta yaklaşık 159 MiB indirir. |

[Sürüm notları ve SHA-256 değerleri](https://github.com/umutlab/umtlauncher/releases/latest)

![UMTLAUNCHER ana ekranında hesap ve sürüm seçimi, otomatik başlatma seçenekleri ve Oyuna Gir düğmesi](docs/umtlauncher.png)

*Türkçe ana panelin örnek verilerle oluşturulan önizlemesi.*

## İlk çalıştırma

**Setup** için `UMTLAUNCHER-Setup.exe` dosyasını çalıştır ve sihirbazı izle. Başlatıcı varsayılan olarak `%LOCALAPPDATA%\Programs\UMTLAUNCHER` klasörüne kurulur. Windows Ayarları içindeki Yüklü uygulamalar bölümünden kaldırabilirsin. Kaldırma işlemi oyun verilerini ve ayarlarını korur.

**Portable** için `UMTLAUNCHER-Portable.exe` dosyasını yazma iznin olan bir klasöre koy. İlk açılışta paket indirilir ve SHA-256 ile doğrulanır. Sonraki açılışlarda EXE yanındaki `UMTLAUNCHER-Data` klasörünü kullanır. Taşırken EXE ile bu klasörü birlikte kopyala. .NET Framework 4.8 önerilir.

Her iki sürümde de hesabını ve Minecraft sürümünü seçip **Oyuna Gir** düğmesine bas. Minecraft dosyalarını ilk kez indirmek ve çevrimiçi oturum açmak için internet gerekir.

**Güncelleme** için yeni Setup dosyasını aynı klasöre kur veya yeni Portable EXE dosyasını eskisinin üzerine koy. Program dosyaları yenilenir; `game` klasörü, ayarlar ve indirilen Java sürümleri korunur. Güncellemeden önce başlatıcıyı kapat.

**1.170.2 ilk sürümünden geçiş** sırasında dünyalar otomatik taşınmaz. Eski `%LOCALAPPDATA%\umtlauncher\1.170.2\game` klasörünü yedekle. Yeni oyun klasörü Setup için kurulum dizinindeki `game`, Portable için `UMTLAUNCHER-Data\game` dizinidir.

## Kaynaktan derleme

JDK 21 ve internet bağlantısı gerekir. Windows'ta Setup için Inno Setup 6, Portable için .NET Framework derleyicisi kullanılır. Git ile indirirken dil dosyalarını da al.

```powershell
git clone --recurse-submodules https://github.com/umutlab/umtlauncher.git
cd umtlauncher
.\gradlew.bat test :packages:portable:zipPortableBuild :packages:installer:prepareInstaller
.\packages\windows\build.ps1
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" "/O$PWD\build\release" ".\packages\installer\build\innosetup\develop\main.iss"
```

Gradle taşınabilir paketi `packages/portable/build/update/develop/portable.zip` konumunda üretir. Kurulum sihirbazı ve [C# indirme aracı](packages/windows/Launcher.cs) için çıktı klasörü `build/release` dizinidir.

Portable EXE, [runtime dalındaki sabit sürümü](https://github.com/umutlab/umtlauncher/tree/727fc4cae186cd281b5a3ec50a82a3a6f2a8d534) indirir. Kendi paketin için ZIP'i sırasıyla 40 MiB'lık parçalara ayırıp `windows.0`, `windows.1` şeklinde yayımla. Derlemeden önce Launcher.cs içindeki BaseUrl, Size, Digest ve PayloadVersion değerlerini güncelle.

Arayüz Java Swing ve FlatLaf kullanır. Windows paketi, [C++ başlatıcısının](packages/portable/baseResources/src/Launch4LL.cpp) depodaki hazır `LL.exe` dosyasını `UMTLAUNCHER.exe` adıyla içerir.

## Kaynak ve lisans

UMTLAUNCHER, Legacy Launcher kaynak kodundan uyarlanmıştır. [Özgün lisans](LICENSE.txt), [üçüncü taraf bildirimleri](launcher/src/main/resources/LICENSE.txt) ve [çeviri projesi](https://github.com/LegacyLauncher/translations) ilgili hak sahiplerinin koşullarını açıklar. Kaynak kodun görünür olması sınırsız kullanım veya dağıtım izni vermez.

Bu bağımsız proje Mojang veya Microsoft tarafından geliştirilmemiştir ve onaylanmamıştır.
