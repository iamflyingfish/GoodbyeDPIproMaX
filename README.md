# Pro MAX

Windows için [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI) ve [WinDivert](https://github.com/basil00/WinDivert) üzerine kurulu masaüstü uygulaması (`v0.6.4`).

Türkiye'deki ISS'lerde Discord ve erişim sorunu yaşanan siteler için komut satırı gerektirmeden hazır profil, DNS ve bağlantı araçları sunar.

## İndirme

* **Kurulum (önerilen):** [ProMAX-Setup.exe](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/ProMAX-Setup.exe)
* **Taşınabilir paket:** [GoodbyeDPI-ProMAX.zip](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/GoodbyeDPI-ProMAX.zip)
* **Sürümler ve özetler:** [Releases](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest) · [SHA256SUMS.txt](https://github.com/iamflyingfish/GoodbyeDPIproMaX/releases/latest/download/SHA256SUMS.txt)

Gereksinim: Windows 10 veya 11 (x64), yönetici izni.

> `WinDivert64.sys` imzalıdır. EXE dosyaları henüz imzasız olduğu için SmartScreen uyarı verebilir. Dosyayı `SHA256SUMS.txt` ile doğrulayabilirsiniz.

## Arayüz

### Ana Panel

![Ana Panel](docs/panel.png)

* **Üst çubuk:** Sürüm bilgisini, tema menüsünü (kış efekti dahil), koruma durumunu (`Aktif` / `Kapalı`) ve anlık gecikme değerini gösterir.
* **Bağlantı Profili:** Kullanılan ISS profilini otomatik algılar. İsterseniz listeden Türk Telekom, Superonline, Vodafone, Kablonet, TurkNet, Millenicom, Netspeed veya GıbırNet seçebilirsiniz.
* **Discord Korumasını Başlat / Durdur:** Korumayı tek tıkla açıp kapatır.
* **Oyun veya site ekle:** İzinli alan adları listesini (`core/discord_whitelist.txt`) düzenler.
* **Sorun giderme:** Sürücü, servis ve bağlantı sorunlarını kontrol eder.
* **Ağ ve Discord'u onar:** DNS ve Discord önbelleğini temizleyip ağ ayarlarını tazeler.
* **İnterneti optimize et:** Hız testi ve bağlantı iyileştirme araçlarını açar.
* **DNS:** Cloudflare, Quad9, Google, AdGuard ve OpenDNS arasında seçim yapar veya en hızlı olanı otomatik belirler.
* **Oyun Modu:** Oyun sırasında arka plan kontrollerini, bildirimleri ve kış efektini duraklatır.
* **Alt seçenekler:** Kapatıldığında sistem tepsisine küçültme ve Windows ile otomatik başlatma ayarları.

### Kurulum ve Güncelleme

![Kurulum Sihirbazı](docs/kurulum.png)

* **Klasör / Seç:** Programın kurulacağı konumu belirler.
* **Kısayol ve açılış kutuları:** Masaüstü, Başlat Menüsü kısayollarını ve kurulum sonrası otomatik açılmayı ayarlar.
* **Kaldır / Güncelle:** Mevcut kurulumu tespit eder. Güncelleme yapabilir veya uygulama, kısayollar, sürücü ve güvenlik duvarı kuralıyla birlikte kaldırabilir.

### Hesap ve Giriş

![Giriş Ekranı](docs/hesap.png)

* Bilgisayar başına tek hesapla giriş, kayıt ve kurtarma koduyla şifre sıfırlama ekranıdır.
* Kullanıcı oturumu ve aktif hesap bilgisi ana panelin sol alt köşesinde görünür.

### Kullanım Koşulları ve KVKK

![Kullanım Koşulları ve KVKK](docs/kvkk.png)

* Kayıt sırasında toplanan sınırlı teknik verileri (kullanıcı adı, parola özeti, SHA-256 HWID, Windows sürümü, ISS, DNS tercihi ve anonim hata/ping kaydı) açıklar.
* E-posta, kimlik bilgisi veya ham seri numarası toplanmaz. Ağ paketleri yerel cihazda filtrelenir.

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
* [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI), ValdikSS (Apache 2.0)
* [WinDivert](https://github.com/basil00/WinDivert), basil00 (LGPLv3 / GPLv2)
