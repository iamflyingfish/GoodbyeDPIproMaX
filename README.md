# Pro MAX

Windows için [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) ve [WinDivert](https://github.com/basil00/WinDivert) üzerine kurulu masaüstü aracı (`v0.6.4`). Türkiye'deki ISS'lerde Discord ve erişim sorunu yaşanan siteler için hazır profil, DNS ve onarım araçları sunar.

## İndirme

* [ProMAX-Setup.exe](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/ProMAX-Setup.exe) (kurulum, önerilen)
* [GoodbyeDPI-ProMAX.zip](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/GoodbyeDPI-ProMAX.zip) (taşınabilir)
* [Releases](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest) · [SHA256SUMS.txt](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/SHA256SUMS.txt)

Windows 10/11 (x64), yönetici izni gerekir. `WinDivert64.sys` imzalıdır; EXE dosyaları imzasız olduğu için SmartScreen uyarı verebilir.

## Arayüz

| Ana Panel | Oyun veya site ekle |
| :---: | :---: |
| <img src="docs/panel.png" width="320" alt="Ana Panel"> | <img src="docs/siteler.png" width="320" alt="Oyun veya site ekle"> |
| ISS profili (otomatik veya manuel), başlat/durdur, DNS seçimi, Oyun Modu, tepsi ve otomatik başlatma ayarları. | Roblox, Twitch, Kick, Discord, Wattpad ve Pastebin için tek tık seçim, özel alan adı Test/Ekle ve whitelist dosyası. |

| Sorun giderme | Temalar ve kış efekti |
| :---: | :---: |
| <img src="docs/sorun-giderme.png" width="320" alt="Sorun giderme"> | <img src="docs/temalar.png" width="220" alt="Tema menüsü"> |
| Koruma, İnternet gecikmesi, DNS, Discord ve servis kontrolü; tek tık **Aç**, **Yeniden test et** ve **Rapor**. | 7 tema seçeneği ve bağımsız **Kış efekti** açma/kapama anahtarı. |

| Hesap ve kayıt | Kurulum ve güncelleme |
| :---: | :---: |
| <img src="docs/hesap.png" width="280" alt="Kayıt ekranı"> | <img src="docs/kurulum.png" width="320" alt="Kurulum sihirbazı"> |
| Cihaz başına tek hesap, giriş/kayıt ve kurtarma koduyla sıfırlama. **Oku** altında koşullar ve gizlilik notu. | Klasör, kısayol ve açılış seçenekleri. Mevcut kurulumu algılar; güncelleme veya kaldırma tek ekrandan yapılır. |

## Kaynaktan Derleme

```powershell
git clone https://github.com/iamflyingfish/GoodbyeDPIproMaX.git
cd GoodbyeDPIproMaX
powershell -ExecutionPolicy Bypass -File compile_promax.ps1
powershell -ExecutionPolicy Bypass -File compile_setup.ps1
```

## Lisans

[MIT](LICENSE) · Kullanılan bileşenler: [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) (ValdikSS, Apache 2.0), [WinDivert](https://github.com/basil00/WinDivert) (basil00, LGPLv3/GPLv2).
