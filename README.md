# Pro MAX

Windows için [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) ve [WinDivert](https://github.com/basil00/WinDivert) üzerine kurulu masaüstü uygulaması (`v0.6.4`).

Türkiye'deki ISS'lerde Discord ve erişim sorunu yaşanan siteler için komut satırı gerektirmeden hazır profil, DNS ve bağlantı araçları sunar.

## İndirme

- **Kurulum (önerilen):** [ProMAX-Setup.exe](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/ProMAX-Setup.exe)
- **Taşınabilir paket:** [GoodbyeDPI-ProMAX.zip](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/GoodbyeDPI-ProMAX.zip)
- **Tüm sürümler ve özetler:** [Releases](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest) · [SHA256SUMS.txt](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/SHA256SUMS.txt)

Gereksinim: Windows 10 veya 11 (x64), yönetici izni.

> `WinDivert64.sys` sürücüsü imzalıdır. `ProMAX-Setup.exe` ve `GoodbyeDPI_ProMAX.exe` henüz Authenticode imzalı olmadığı için Windows SmartScreen uyarı gösterebilir. Kurulum dosyasını `SHA256SUMS.txt` ile doğrulayabilirsiniz.

## Özellikler

- Türk Telekom, Superonline, Vodafone, Kablonet, TurkNet, Millenicom, Netspeed ve GıbırNet için hazır profiller
- DNS seçimi ve gecikme ölçümü
- Discord ses/medya bağlantısı ve ağ sıfırlama araçları
- İzinli alan adı listesi (`core/discord_whitelist.txt`)
- Oyun modu, tema seçenekleri ve sistem tepsisi desteği
- Otomatik güncelleme kontrolü

## Güvenlik ve Gizlilik

Ağ paketleri yerel cihazda filtrelenir; trafik herhangi bir üçüncü taraf proxy sunucusundan geçirilmez. Güncelleme kontrolü GitHub üzerinden yapılır.

## Kaynaktan Derleme

```powershell
git clone https://github.com/iamflyingfish/GoodbyeDPIproMaX.git
cd GoodbyeDPIproMaX

# Uygulama (C# / .NET Framework 4.8)
powershell -ExecutionPolicy Bypass -File compile_promax.ps1

# Kurulum sihirbazı (Rust)
powershell -ExecutionPolicy Bypass -File compile_setup.ps1
```

## Lisans

Bu proje [MIT Lisansı](LICENSE) ile dağıtılır.

Kullanılan bileşenler:
- [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) — ValdikSS (Apache 2.0)
- [WinDivert](https://github.com/basil00/WinDivert) — basil00 (LGPLv3 / GPLv2)
