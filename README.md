# Pro MAX

Discord ve erişim sorunu yaşanan siteler için Windows uygulaması. [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) ve [WinDivert](https://github.com/basil00/WinDivert) üzerine kurulu, komut satırı gerektirmeyen tek bir panel.

## İndirme

<a href="https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/ProMAX-Setup.exe"><img src="docs/btn-setup.svg" width="260" height="62" alt="ProMAX-Setup.exe indir"></a>&nbsp;&nbsp;<a href="https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/GoodbyeDPI-ProMAX.zip"><img src="docs/btn-zip.svg" width="214" height="62" alt="Taşınabilir ZIP indir"></a>

Windows 10/11 (x64), yönetici izni gerekir. [Sürümler](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest) · [SHA-256](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/SHA256SUMS.txt)

> `WinDivert64.sys` imzalıdır. EXE dosyaları henüz imzasız olduğu için açarken SmartScreen uyarısı çıkabilir. Dosyayı `SHA-256` bağlantısıyla kontrol edebilirsiniz.

## Arayüz

| Ana Panel | Oyun veya site ekle |
| :---: | :---: |
| <img src="docs/panel.png" width="320" alt="Ana Panel"> | <img src="docs/siteler.png" width="320" alt="Oyun veya site ekle"> |
| ISS profili, başlat/durdur, DNS seçimi, Oyun Modu ve başlangıç ayarları tek ekranda. | Roblox, Twitch, Kick, Discord, Wattpad ve Pastebin için tek tık ekleme. İstersen kendi adresini test edip ekleyebilirsin. |

| Sorun giderme | Temalar ve kış efekti |
| :---: | :---: |
| <img src="docs/sorun-giderme.png" width="320" alt="Sorun giderme"> | <img src="docs/temalar.png" width="220" alt="Tema menüsü"> |
| Koruma, internet gecikmesi, DNS, Discord ve servis durumunu kontrol eder. Tek tıkla açılır, yeniden test edilir ya da rapor alınır. | 7 farklı tema ve ayrıca açılıp kapatılabilen **Kış efekti**. |

| Hesap ve kayıt | Kurulum ve güncelleme |
| :---: | :---: |
| <img src="docs/hesap.png" width="280" alt="Kayıt ekranı"> | <img src="docs/kurulum.png" width="320" alt="Kurulum sihirbazı"> |
| Her cihazda tek hesap. Giriş, kayıt ve kurtarma koduyla şifre sıfırlama buradan yapılır. Koşullar ve gizlilik notu **Oku** altında. | Klasör, kısayol ve açılış ayarları. Kurulu sürümü kendi bulur, güncelleme ve kaldırma tek ekrandan biter. |

## Kaynaktan Derleme

```powershell
git clone https://github.com/iamflyingfish/GoodbyeDPIproMaX.git
cd GoodbyeDPIproMaX
powershell -ExecutionPolicy Bypass -File compile_promax.ps1
powershell -ExecutionPolicy Bypass -File compile_setup.ps1
```

## Lisans

[MIT](LICENSE) · [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) (ValdikSS, Apache 2.0) · [WinDivert](https://github.com/basil00/WinDivert) (basil00, LGPLv3/GPLv2)

## Not

Bu uygulama geliştirilirken kod yazımı, hata ayıklama ve arayüz tarafında yapay zeka araçlarından yoğun şekilde yararlanıldı.
