# Nascore

**.N**et **A**rchitecture **S**caffolding **Core** — Sıfırdan ASP.NET Core tabanlı web projeleri başlatırken tekrarlanan mimari, veri erişimi ve kimlik doğrulama kurulumlarını tek bir etkileşimli CLI deneyimiyle otomatikleştiren geliştirici aracıdır.

---

## 1. Problem Tanımı

Her yeni web projesine başlarken geliştiriciler benzer karar noktalarından (yol ayrımlarından) geçer:

* **Mimari Yaklaşım:** N-Katmanlı Mimari (N-Tier) mi, yoksa Monolitik yapı mı?
* **Veri Erişimi (ORM / Micro-ORM):** Entity Framework Core mu, yoksa Dapper mı?
* **Kimlik Doğrulama (Authentication):** JWT (JSON Web Token) tabanlı mı, yoksa Cookie-Based Authentication mı?
* **Altyapı ve Paketler:** Seçilen yapıya uygun NuGet paketlerinin kurulumu, klasör hiyerarşisinin oluşturulması ve temel konfigürasyonların yazılması.

Bu adımların her projede manuel olarak tekrarlanması hem zaman kaybına yol açar hem de projeler arasında standart dışı kurulumlara neden olur.

---

## 2. Çözüm: Nascore

**Nascore**, `Spectre.Console` tabanlı zengin bir terminal arayüzü sunarak geliştiriciye adım adım mimari tercihlerini sorar; seçilen kombinasyona göre projeyi, katmanları, NuGet paketlerini ve başlangıç kodlarını otomatik olarak hazırlar. Gerektiğinde harici bir **API Key** entegrasyonu ile projeye özel akıllı kod/konfigürasyon üretimi sağlar.

### Temel Özellikler

* **Etkileşimli CLI Deneyimi:** `Spectre.Console` ile çoklu seçim menüleri, tablo özetleri ve canlı kurulum ilerleme göstergeleri.
* **Mimari İskelet Oluşturma:** Monolitik veya N-Katmanlı (Core, DataAccess, Business, Web/API vb.) çözüm (`*.sln`) ve proje (`*.csproj`) yapısının otomatik kurulması.
* **Otomatik Paket Yönetimi:** Seçilen teknolojilere (Dapper, EF Core, JWT, FluentValidation, Serilog vb.) ait NuGet paketlerinin proje oluşturulurken otomatik indirilmesi ve referanslanması.
* **Hazır Entegrasyon Şablonları:** Seçilen Authentication (JWT / Cookie) ve veri erişim yöntemine uygun `Program.cs` / DI (Dependency Injection) kayıtlarının hazır gelmesi.
* **API Key Destekli Akıllı Üretim (Opsiyonel):** Kullanıcının sağladığı API Key yardımıyla başlangıç entity'leri, özel servis taslakları veya projeye özgü yapılandırmaların otomatik oluşturulması.

---

## 3. Örnek CLI Akışı

```bash
# Global tool olarak kurulum
dotnet tool install -g Nascore.CLI

# Yeni bir proje başlatma
nascore new
```

### Adım Adım Kullanıcı Seçimleri

1. **Proje Adı ve Türü:** ASP.NET Core MVC / Web API
2. **Mimari Seçimi:** Monolitik / N-Katmanlı Mimari
3. **Veri Erişimi:** Entity Framework Core / Dapper
4. **Kimlik Doğrulama:** JWT Bearer / Cookie-Based Authentication
5. **Ek Modüller (Çoklu Seçim):**
   * Global Exception Handling
   * Logging (Serilog)
   * Validation (FluentValidation)
   * Docker Desteği
6. **AI / API Key Desteği (İsteğe Bağlı):** API Key girilerek başlangıç modellerinin veya özel şablonların üretilmesi.
7. **Özet & Onay:** Seçimlerin tablo halinde sunulması ve onay sonrası kurulumun başlatılması.

---

## 4. Hedeflenen Klasör Yapısı (Örnek: N-Katmanlı)

```text
MyProject/
├── MyProject.sln
└── src/
    ├── MyProject.Core/          # Entity'ler, arayüzler, DTO'lar
    ├── MyProject.DataAccess/    # EF Core DbContext veya Dapper Repository implementasyonları
    ├── MyProject.Business/      # İş kuralları ve servis katmanı
    └── MyProject.Web/           # MVC veya Web API sunum katmanı
```

---

## 5. Geliştirme Yol Haritası

* **Faz 1 (MVP):** Temel `Spectre.Console` akışı; Mimari (Monolitik / N-Tier), Veri Erişimi (EF Core / Dapper) ve Auth (JWT / Cookie) seçimleriyle çalışan iskelet ve paket kurulumu.
* **Faz 2 (Modüler Altyapı):** Loglama, validasyon, global hata yönetimi ve veritabanı sağlayıcı (SQL Server, PostgreSQL) seçeneklerinin eklenmesi.
* **Faz 3 (API Key Entegrasyonu):** API Key üzerinden projeye özel başlangıç kodlarının ve iş mantığı taslaklarının üretilmesi.
* **Faz 4 (Dağıtım):** Aracın NuGet üzerinde `Nascore.CLI` paketi olarak yayınlanması.