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

* **Üst çubuk:** Sürüm bilgisi, tema menüsü, koruma durumu (`Aktif` / `Kapalı`) ve gecikme değeri.
* **Bağlantı Profili:** Kullanılan ISS profilini otomatik seçer. İsterseniz listeden Türk Telekom, Superonline, Vodafone, Kablonet, TurkNet, Millenicom, Netspeed veya GıbırNet seçebilirsiniz.
* **Discord Korumasını Başlat / Durdur:** Korumayı tek tıkla açıp kapatır.
* **Oyun veya site ekle / Sorun giderme / Ağ ve Discord'u onar / İnterneti optimize et:** İzin listesi, durum kontrolü, DNS ve Discord önbellek temizliği ve hız araçları.
* **DNS:** Cloudflare, Quad9, Google, AdGuard veya OpenDNS seçer, otomatik modda uygun olanı kullanır.
* **Oyun Modu:** Oyun sırasında arka plan kontrollerini, bildirimleri ve kış efektini durdurur.
* **Alt seçenekler:** Kapatıldığında sistem tepsisine küçültme ve Windows ile otomatik başlatma.

### Oyun veya Site Ekle

![Oyun veya Site Ekle](docs/siteler.png)

* Üstte **Roblox**, **Twitch**, **Kick**, **Discord**, **Wattpad** ve **Pastebin** için tek tık ekleme/çıkarma kartları bulunur.
* Metin kutusundan istediğiniz alan adını **Test** edip **Ekle** butonuyla listeye dahil edebilirsiniz.
* **Dosya** butonu `core/discord_whitelist.txt` dosyasını doğrudan açar.

### Sorun Giderme

![Sorun Giderme](docs/sorun-giderme.png)

* Koruma, İnternet gecikmesi, DNS, Discord ve sürücü servisi durumunu tek ekranda listeler.
* Eksik durumlarda doğrudan **Aç** butonu çıkar; alttan **Yeniden test et** veya **Rapor** alınabilir.

### Temalar ve Kış Efekti

![Tema Menüsü](docs/temalar.png)

* **Varsayılan**, **Yeşil**, **Kırmızı**, **Pembe**, **Mor**, **Siyah** ve **Kış** temaları arasından seçim yapılır.
* **Kış efekti** anahtarıyla paneldeki kar efekti ayrıca açılıp kapatılabilir.

### Hesap ve Kayıt

![Kayıt Ekranı](docs/hesap.png)

* Her cihazda tek hesap açılabilir. Giriş, kayıt ve kurtarma koduyla şifre sıfırlama buradan yapılır.
* **Oku** bağlantısından koşullar ve toplanan sınırlı teknik veriler (kullanıcı adı, parola özeti, SHA-256 cihaz özeti, Windows sürümü, ISS, DNS tercihi ve anonim hata kaydı) görüntülenir.

### Kurulum ve Güncelleme

![Kurulum Sihirbazı](docs/kurulum.png)

* Kurulum klasörünü, kısayolları ve kurulum sonrası otomatik açılmayı ayarlar.
* Mevcut kurulumu otomatik algılar; güncelleme veya kaldırma işlemini tek ekrandan yapar.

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
