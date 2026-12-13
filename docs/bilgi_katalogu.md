# Nascore – Web Geliştirme Bilgi Kataloğu

Bu doküman, bir web projesinin **yaşam döngüsündeki tüm aşamaları** ve her aşamadaki **teknoloji seçeneklerini** açıklar. Her giriş şu kalıbı izler:

> **Nedir** · **Ne zaman seç** · **Artı** · **Eksi** · **Nascore durumu** (★ çok yaygın / ◇ yaygın / ○ niş)

Bu içerik Nascore'da üç yerde kullanılır: (1) sihirbazda her seçeneğin altındaki kısa açıklama, (2) `nascore explain <seçenek>` komutu, (3) kataloğun dokümantasyon sitesi. Kataloğun her manifestinde `summary`, `whenToUse`, `pros`, `cons` alanları bulunur (bkz. en alttaki şema).

---

## İçindekiler
1. Yazılım Geliştirme Yaşam Döngüsü
2. Proje Türü (Sunum Modeli)
3. Mimari Yaklaşımlar
4. Tasarım Desenleri ve Prensipler
5. Veri Erişimi (ORM / Micro-ORM)
6. Veritabanları
7. Kimlik Doğrulama ve Yetkilendirme
8. API Tasarımı
9. Uygulama Katmanı Kütüphaneleri
10. Çapraz Kesen Konular
11. Mesajlaşma ve Arka Plan İşleri
12. Ön Yüz (Frontend)
13. Test
14. Gözlemlenebilirlik
15. DevOps, Dağıtım ve Bulut
16. Güvenlik
17. Performans ve Ölçekleme
18. Kod Kalitesi ve Proje Hijyeni
19. Hızlı Karar Rehberi
20. Sözlük
21. Katalog Manifest Şeması

---

## 1. Yazılım Geliştirme Yaşam Döngüsü

| Aşama | Ne yapılır | Nascore'un rolü |
|---|---|---|
| 1. Gereksinim analizi | Ne yapılacağı, kullanıcılar, kısıtlar belirlenir | Seçim rehberi: gereksinime göre öneri ("küçük ekip, hızlı prototip → Monolit + EF Core") |
| 2. Mimari tasarım | Katmanlar, teknoloji seçimi, veri modeli | **Ana odak:** mimari + teknoloji seçimi sihirbazı |
| 3. Proje kurulumu | Çözüm, klasörler, paketler, konfigürasyon | **Ana odak:** otomatik iskelet |
| 4. Geliştirme | Kod yazımı, entity/servis/endpoint ekleme | `generate entity/crud`, `add` |
| 5. Test | Birim, entegrasyon, E2E | Test projeleri ve mimari testleri üretimi |
| 6. Derleme / CI | Otomatik build, test, kalite kontrol | CI pipeline şablonları |
| 7. Dağıtım (CD) | Ortama yayınlama | Docker, K8s, bulut şablonları |
| 8. İzleme ve bakım | Log, metrik, hata takibi, güncelleme | Gözlemlenebilirlik şablonları, `upgrade` |

---

## 2. Proje Türü (Sunum Modeli)

Kullanıcıya neyin nasıl sunulduğunu belirler.

### ASP.NET Core MVC ★
- **Nedir:** Model-View-Controller. Sunucu HTML üretir (Razor View). Controller isteği alır, Model hazırlar, View'e verir.
- **Ne zaman:** Klasik web siteleri, admin panelleri, SEO'nun önemli olduğu sunucu taraflı sayfalar.
- **Artı:** Olgun, SEO dostu, tek proje ile hem arayüz hem backend.
- **Eksi:** Çok etkileşimli (SPA benzeri) arayüzler için ek JavaScript gerekir.

### Razor Pages ◇
- **Nedir:** Sayfa tabanlı model. Her sayfa kendi `.cshtml` + `.cshtml.cs` dosyasına sahip; Controller yok.
- **Ne zaman:** Sayfa odaklı basit siteler, formlar, MVC'nin ayrı Controller/View yapısı gereksiz geldiğinde.
- **Artı:** Daha az seremoni, özellik bir arada.
- **Eksi:** Büyük, karmaşık navigasyonlu uygulamalarda MVC kadar esnek olmayabilir.

### Web API (Controller tabanlı) ★
- **Nedir:** HTML yerine JSON döndüren HTTP servisi. `[ApiController]` sınıfları.
- **Ne zaman:** Mobil uygulama, SPA (React/Angular/Vue) veya başka servislere veri sağlayan backend.
- **Artı:** Ayrıntılı kontrol (filtreler, model binding, versiyonlama), geniş ekosistem.
- **Eksi:** Minimal API'ye göre daha fazla kod/seremoni.

### Minimal API ★
- **Nedir:** `app.MapGet("/urun", ...)` gibi tek satırlarla tanımlanan hafif endpoint'ler. Controller yok.
- **Ne zaman:** Mikroservisler, küçük API'ler, yüksek performans ihtiyacı, Vertical Slice mimarisi.
- **Artı:** Az kod, hızlı başlangıç, düşük yük.
- **Eksi:** Büyüdükçe organize etmek disiplin ister (endpoint gruplama, Carter/FastEndpoints ile çözülebilir).

### Blazor ◇
- **Nedir:** C# ile etkileşimli web arayüzü yazma (JavaScript yerine).
  - **Server:** Kod sunucuda çalışır, UI değişiklikleri SignalR bağlantısıyla tarayıcıya iletilir.
  - **WebAssembly (WASM):** Kod tarayıcıda çalışır, sunucu yalnızca API.
  - **Blazor Web App (.NET 8+):** Sayfa/bileşen bazında Server, WASM veya statik render karışımı.
- **Ne zaman:** C# ekibi, SPA benzeri deneyimi JavaScript yazmadan istiyorsa.
- **Artı:** Tek dil (C#), kod paylaşımı.
- **Eksi:** WASM ilk yükleme boyutu; Server modunda sürekli bağlantı ve sunucu bellek kullanımı.

### gRPC ◇
- **Nedir:** Protobuf (ikili) ile hızlı, sözleşme tabanlı servisler arası iletişim protokolü.
- **Ne zaman:** Mikroservisler arası iç iletişim, düşük gecikme, akış (streaming).
- **Artı:** Çok hızlı, güçlü tip sözleşmesi, kod üretimi.
- **Eksi:** Tarayıcıdan doğrudan çağrı zor (gRPC-Web gerekir), insan okunabilir değil.

### SignalR ○
- **Nedir:** WebSocket tabanlı gerçek zamanlı iletişim (sunucu → istemci anlık mesaj).
- **Ne zaman:** Sohbet, canlı bildirim, anlık panolar.
- **Artı:** Otomatik taşıma seçimi (WebSocket/SSE/long polling), grup yönetimi.
- **Eksi:** Çoklu sunucuda ölçekleme için Redis backplane/Azure SignalR gerekir.

### GraphQL ○ (HotChocolate)
- **Nedir:** İstemcinin hangi alanları istediğini sorguyla belirlediği API dili. Tek endpoint.
- **Ne zaman:** Çok farklı istemciler farklı veri şekilleri istiyorsa, over/under-fetching sorunu varsa.
- **Artı:** Esnek sorgu, tek istekte ilişkili veri.
- **Eksi:** Önbellekleme ve güvenlik (sorgu derinliği) karmaşıklığı, öğrenme eğrisi.

### Worker Service ○
- **Nedir:** HTTP olmayan, sürekli çalışan arka plan servisi (Windows Service/systemd/konteyner).
- **Ne zaman:** Kuyruk tüketici, zamanlanmış işler, veri işleme.

---

## 3. Mimari Yaklaşımlar

Mimari, kodun **katmanlara nasıl bölündüğünü ve bağımlılıkların yönünü** belirler. Amaç: iş mantığını teknik detaylardan (veritabanı, web çerçevesi) ayırmak.

### Monolitik (Tek Proje) ★
- **Nedir:** Her şey tek projede, klasörlerle düzenlenir (Controllers, Models, Services, Data).
- **Ne zaman:** Küçük/orta projeler, prototip, tek geliştirici, hızlı teslimat.
- **Artı:** En basit, hızlı başlangıç, dağıtımı kolay.
- **Eksi:** Katman sınırları sadece disiplinle korunur; büyüdükçe karışabilir.
- **Not:** "Monolit", dağıtım birimi tek demektir. İç yapısı düzenli olabilir (modüler monolit).

### N-Tier (Katmanlı Mimari) ★
- **Nedir:** Yatay katmanlar ayrı projeler: **Sunum → İş (Business) → Veri Erişimi (DataAccess)**, ortak `Core/Entities`. Üst katman alt katmana bağımlıdır.
- **Ne zaman:** Türkiye'de ve kurumsal dünyada çok yaygın, orta ölçekli CRUD ağırlıklı projeler.
- **Artı:** Anlaşılması kolay, ekip standardı kurmak kolay.
- **Eksi:** İş katmanı veri erişimine bağımlı olduğundan test ve teknoloji değişimi zorlaşabilir.

### Onion Architecture ★
- **Nedir:** Halka (soğan) yapısı. **Merkezde Domain (Entity + Domain Services)**, dışa doğru Application/Service, en dışta Infrastructure ve UI. **Bağımlılıklar daima içeri doğru**: dış halka iç halkayı bilir, tersi olmaz. Repository arayüzleri Domain'dedir.
- **Ne zaman:** İş kuralları karmaşık, uzun ömürlü, test edilebilirlik önemli projeler.
- **Artı:** Domain bağımsız (EF, web bilmez), kolay test, teknoloji değişimi kolay.
- **Eksi:** Daha fazla proje/arayüz, küçük işler için ağır.

### Clean Architecture ★
- **Nedir:** Onion'a çok benzer. **Domain → Application (use case'ler, arayüzler) → Infrastructure/Presentation**. Bağımlılık kuralı aynı. Fark: Repository arayüzleri ve use case'ler Application'da yer alır, genelde CQRS/MediatR ile birlikte.
- **Ne zaman:** Orta/büyük projeler, ekip projeleri, uzun vadeli bakım.
- **Artı:** Açık use-case yapısı, test edilebilir, çerçeveden bağımsız.
- **Eksi:** Başlangıç maliyeti, "boilerplate".

> **Onion vs Clean (kısaca):** İkisi de "bağımlılıklar içeri". Onion katman halkalarını vurgular (Domain Services ayrı halka). Clean use case (uygulama davranışı) odaklıdır. Pratikte yakın; Nascore farkı klasör/arayüz yerleşimine yansıtır.

### Hexagonal (Ports & Adapters) ◇
- **Nedir:** Uygulama çekirdeği "port" (arayüz) tanımlar; dış dünya (DB, HTTP, kuyruk) "adapter" ile bağlanır. Giriş ve çıkış simetrik.
- **Ne zaman:** Çok sayıda dış sistem entegrasyonu olan servisler.
- **Artı:** Dış bağımlılıkları kolay değiştirme/sahteleme.
- **Eksi:** Kavramsal yük, küçük projelerde gereksiz.

### Vertical Slice ◇
- **Nedir:** Katmanlar yerine **özelliğe göre** düzen: `Features/Siparis/SiparisOlustur` içinde endpoint, komut, handler, validator, hepsi bir arada.
- **Ne zaman:** Özellik odaklı ekipler, CQRS/MediatR, minimal API.
- **Artı:** Bir özellik tek yerde, az dosya gezme, bağımsız evrim.
- **Eksi:** Ortak kod yönetimi disiplin ister; yeni başlayanlar için alışılmadık.

### Modüler Monolit ◇
- **Nedir:** Tek dağıtım, ama **iş alanına göre sıkı sınırlı modüller** (Katalog, Sipariş, Ödeme). Modüller yalnızca "contract" ve event ile konuşur.
- **Ne zaman:** Mikroservisin faydasını istiyor ama operasyon yükünü istemiyorsan.
- **Artı:** Sınırlar net, ileride servise bölmek kolay.
- **Eksi:** Modül sınırlarını korumak için mimari testler gerekir.

### Mikroservis ○
- **Nedir:** Her iş yeteneği ayrı dağıtılan, kendi veritabanına sahip küçük servis.
- **Ne zaman:** Büyük ekipler, bağımsız ölçekleme/dağıtım gerekirse.
- **Artı:** Bağımsız ölçekleme ve dağıtım, teknoloji çeşitliliği.
- **Eksi:** Dağıtık sistem karmaşıklığı (ağ, tutarlılık, izleme), yüksek operasyon maliyeti. **Çoğu proje için başlangıçta uygun değildir.**

### CQRS ◇ (mimari eklentisi)
- **Nedir:** Command (yazma) ve Query (okuma) modellerini ayırma. Okuma için hızlı (Dapper), yazma için zengin domain (EF Core) kullanılabilir.
- **Ne zaman:** Okuma/yazma yükü ve şekli farklıysa.
- **Eksi:** Basit CRUD için gereksiz karmaşıklık.

### Event-Driven / Event Sourcing ○
- **Nedir:** Sistem olaylarla haberleşir; Event Sourcing'de durum yerine olay geçmişi saklanır.
- **Ne zaman:** Denetim izi kritik, karmaşık iş akışları.
- **Eksi:** Yüksek karmaşıklık ve öğrenme eğrisi.

**Hızlı seçim:**

| Durum | Öneri |
|---|---|
| Küçük proje, hızlı sonuç | Monolit |
| Kurumsal CRUD, ekip alışkanlığı | N-Tier |
| Karmaşık iş kuralları, uzun ömür | Onion / Clean |
| Özellik odaklı, az seremoni | Vertical Slice |
| Büyüyecek ama başta tek dağıtım | Modüler Monolit |
| Büyük ekip, bağımsız ölçek | Mikroservis |

---

## 4. Tasarım Desenleri ve Prensipler

- **SOLID:** Tek sorumluluk, Açık/Kapalı, Liskov, Arayüz ayrımı, Bağımlılığın tersine çevrilmesi. İyi tasarımın temel ilkeleri.
- **Dependency Injection (DI):** Bağımlılıkları sınıfa dışarıdan verme. ASP.NET Core'da yerleşik (`AddScoped/Transient/Singleton`).
- **Repository Pattern ★:** Veri erişimini arayüz arkasına gizler (`IProductRepository`). *Artı:* test edilebilirlik, DB değişimi. *Eksi:* EF Core zaten Repository+UoW gibi çalıştığı için gereksiz soyutlama sayılabilir.
  - **Generic Repository:** Tüm entity'ler için tek `IRepository<T>` (az kod, esneklik az).
  - **Specific Repository:** Entity'ye özel arayüz (daha açık, daha çok kod).
- **Unit of Work ◇:** Birden çok işlemi tek transaction'da toplama (`SaveChanges`). EF Core'da DbContext bunu zaten sağlar.
- **Specification Pattern ◇:** Sorgu koşullarını yeniden kullanılabilir nesnelere dönüştürme.
- **CQRS + Mediator ◇:** İstekleri komut/sorgu nesnesi olarak handler'a yönlendirme.
- **Result Pattern ◇:** Hata için exception yerine `Result<T>` döndürme (öngörülebilir akış).
- **Options Pattern ★:** Konfigürasyonu tipli sınıflara bağlama.
- **DDD (Domain-Driven Design) ◇:** İş alanını modelleme: Entity, Value Object, Aggregate, Domain Event, Bounded Context.
- **Factory, Strategy, Decorator, Builder vb. (GoF):** Genel amaçlı nesne yönelimli desenler.
- **Outbox Pattern ○:** Veri değişikliği ve mesaj yayınını aynı transaction'da güvenle yapma.
- **Saga ○:** Dağıtık iş akışlarında uzun süren işlemleri yönetme.
- **Circuit Breaker / Retry (Polly) ◇:** Dış servis hatalarına dayanıklılık.

---

## 5. Veri Erişimi (ORM / Micro-ORM)

**ORM** (Object-Relational Mapper): Veritabanı tablolarını C# sınıflarına eşler; SQL'i sizin yerinize üretir. **Micro-ORM**: SQL'i siz yazarsınız, kütüphane sadece sonuçları nesneye eşler.

### Entity Framework Core ★
- **Nedir:** Microsoft'un resmi ORM'i. LINQ ile sorgu yazarsınız, SQL'i o üretir. **Migration** ile şema yönetimi, **Change Tracking** ile değişiklikleri otomatik izler.
- **Ne zaman:** Çoğu uygulama; hızlı geliştirme, karmaşık ilişkiler, şema evrimi.
- **Artı:** Az kod, tip güvenli LINQ, migration, çok sağlayıcı (SQL Server, PostgreSQL…).
- **Eksi:** Karmaşık sorgularda üretilen SQL optimize olmayabilir, change tracking yükü, N+1 sorgu tuzağı.
- **İpuçları:** Okuma sorgularında `AsNoTracking()`; ilişkili veriler için `Include`; `AsSplitQuery`.

### Dapper ★
- **Nedir:** StackOverflow ekibinin hafif **Micro-ORM**'i. SQL'i kendiniz yazarsınız: `conn.Query<Product>("SELECT * FROM Products WHERE Id=@id", new { id })`. Sonuçları nesneye hızlıca dönüştürür.
- **Ne zaman:** Performans kritik okuma, karmaşık/rapor SQL'leri, mevcut veritabanı, saklı yordam (stored procedure).
- **Artı:** Çok hızlı (ham ADO.NET'e yakın), SQL üzerinde tam kontrol, öğrenmesi kolay, küçük.
- **Eksi:** SQL elle yazılır (hata riski, DB'ye bağlılık), migration/change tracking/ilişki yönetimi yok.

### EF Core + Dapper (Hibrit) ◇
- **Nedir:** Yazma ve şema için EF Core, performans gereken okumalar için Dapper.
- **Ne zaman:** CQRS tarzı projeler; hem verimlilik hem hızlı geliştirme.
- **Eksi:** İki teknoloji bilgisi, iki bağlantı yönetimi.

### ADO.NET (Saf) ○
- **Nedir:** `SqlConnection`, `SqlCommand`, `DataReader`. En düşük seviye.
- **Ne zaman:** Çok özel durumlar, maksimum kontrol. Genelde Dapper tercih edilir.

### Diğerleri ○
- **NHibernate:** Olgun, güçlü, eski ORM (kurumsal eski projelerde).
- **LinqToDB:** LINQ + SQL'e yakın, hızlı.
- **RepoDB:** Hibrit ORM, hızlı toplu işlemler.
- **MongoDB.Driver / Cosmos SDK:** NoSQL erişimi.

### Şema Yönetimi (Migration)
- **EF Core Migrations:** Model değişikliğinden otomatik migration üretir.
- **FluentMigrator / DbUp / Flyway:** Dapper veya SQL-first projeler için sürümlü SQL/kod migration'ları.
- **Code First:** Önce C# modeli, veritabanı ondan üretilir.
- **Database First:** Var olan veritabanından model üretilir (`dotnet ef dbcontext scaffold`).

### Sık Veri Katmanı Özellikleri
- **Soft Delete:** Kaydı silmek yerine `IsDeleted` işaretleme.
- **Audit Alanları:** CreatedAt/CreatedBy/UpdatedAt vb. otomatik doldurma.
- **Global Query Filter:** Her sorguya otomatik koşul (soft delete, tenant).
- **Concurrency Token:** Aynı anda güncelleme çakışmasını yakalama (RowVersion).
- **Multi-tenancy:** Birden çok müşteriyi tek uygulamada ayırma (ortak şema/ayrı şema/ayrı DB).
- **Seeding:** Başlangıç verisi.
- **Caching sorguları, Bulk işlemler** (EFCore.BulkExtensions), **Pagination** (offset vs keyset/cursor).

---

## 6. Veritabanları

### İlişkisel (SQL)
| DB | Özellik | Ne zaman |
|---|---|---|
| **SQL Server** ★ | Microsoft; araç desteği mükemmel, Windows/Linux/Docker | Kurumsal .NET dünyası |
| **PostgreSQL** ★ | Açık kaynak, çok güçlü (JSONB, uzantılar, PostGIS) | Genel amaçlı, modern projeler, maliyet |
| **MySQL / MariaDB** ★ | Yaygın, hosting'de her yerde | Web/CMS, paylaşımlı barındırma |
| **SQLite** ★ | Dosya tabanlı, sunucusuz | Geliştirme, test, küçük/yerel uygulama |
| **Oracle** ◇ | Büyük kurumsal | Mevcut Oracle ortamı |

### NoSQL
| DB | Tür | Ne zaman |
|---|---|---|
| **MongoDB** ◇ | Doküman | Esnek şema, iç içe veri |
| **Redis** ★ | Anahtar-değer (bellek) | Cache, oturum, kuyruk, sayaç |
| **Cosmos DB** ○ | Çok modelli (Azure) | Küresel dağıtım |
| **Elasticsearch** ◇ | Arama motoru | Tam metin arama, log analizi |
| **Cassandra, DynamoDB, Neo4j (graf)** ○ | Çeşitli | Özel ölçek/ilişki ihtiyaçları |

**Seçim ipucu:** Emin değilseniz **PostgreSQL veya SQL Server** (ilişkisel) ile başlayın. NoSQL'e gerçek bir sebep varsa geçin. Geliştirme/test için SQLite pratiktir ama üretimle davranış farkı olabilir.

---

## 7. Kimlik Doğrulama ve Yetkilendirme

- **Authentication (Kimlik doğrulama):** "Sen kimsin?"
- **Authorization (Yetkilendirme):** "Bunu yapmaya iznin var mı?"

### Cookie-Based Authentication ★
- **Nedir:** Giriş sonrası sunucu şifreli bir oturum çerezi verir; tarayıcı her istekte otomatik gönderir.
- **Ne zaman:** MVC/Razor/Blazor Server gibi tarayıcı tabanlı, aynı site uygulamaları.
- **Artı:** Basit, tarayıcıda otomatik, HttpOnly çerez ile XSS'e karşı korumalı.
- **Eksi:** Mobil/üçüncü taraf istemcilerde zor; CSRF koruması gerekir (anti-forgery); çoklu sunucuda ortak anahtar/store.

### JWT Bearer ★
- **Nedir:** Giriş sonrası imzalı bir **token** (JSON Web Token) verilir; istemci her istekte `Authorization: Bearer ...` ile gönderir. Sunucu durum (session) tutmaz.
- **Ne zaman:** Web API, mobil uygulama, SPA, mikroservisler.
- **Artı:** Durumsuz (stateless), ölçeklemesi kolay, istemci çeşitliliği.
- **Eksi:** Token iptali zor (kısa ömür + refresh token ile çözülür); saklama güvenliği (localStorage XSS riski); gizli anahtar yönetimi.
- **Refresh Token:** Kısa ömürlü access token + uzun ömürlü yenileme token'ı.

### ASP.NET Core Identity ★
- **Nedir:** Kullanıcı, rol, şifre karması, e-posta onayı, kilitleme, 2FA'yı hazır sağlayan yönetim kütüphanesi (genelde EF Core ile).
- **Ne zaman:** Kendi kullanıcı veritabanınız varsa. Cookie veya JWT ile birlikte kullanılır.
- **Eksi:** EF Core'a yakın bağlı, özelleştirmesi zaman alabilir.

### OAuth 2.0 / OpenID Connect ◇
- **Nedir:** "Google ile giriş yap" gibi harici sağlayıcıyla kimlik doğrulama standartları. OAuth2 yetkilendirme, OIDC kimlik katmanıdır.
- **Sağlayıcılar:** Google, Microsoft, GitHub, Facebook, Apple.

### Harici Kimlik Hizmetleri ◇
- **Keycloak** (açık kaynak), **Auth0**, **Azure AD / Entra ID**, **Azure AD B2C**, **AWS Cognito**, **Okta:** Kimlik yönetimini dışarıya devretmek (SSO, MFA, sosyal giriş hazır).
- **Duende IdentityServer / OpenIddict ○:** Kendi OAuth2/OIDC sunucunuzu kurma.

### API Key Authentication ◇
- **Nedir:** Servisler arası basit anahtar kimlik doğrulama (header'da anahtar).
- **Eksi:** Kullanıcı bazlı değil, anahtar sızdırılırsa risk; döndürme (rotation) planı gerekir.

### Diğer ○
- **Passkey/WebAuthn**, **TOTP 2FA**, **Magic link**, **Basic Auth** (yalnızca iç/geliştirme), **Windows/Negotiate** (kurumsal AD).

### Yetkilendirme Modelleri
- **Role-Based (RBAC):** `[Authorize(Roles="Admin")]`. Basit.
- **Claim-Based:** Kullanıcının taşıdığı iddialara (claim) göre.
- **Policy-Based ★:** İsimli kurallar/gereksinimler (`[Authorize(Policy="AdultOnly")]`). En esnek yerleşik yöntem.
- **Permission-Based:** Ayrıntılı izinler (`Products.Create`), veritabanında dinamik.
- **Resource-Based:** "Bu kullanıcı bu kaydın sahibi mi?" gibi nesneye göre karar.

---

## 8. API Tasarımı

- **REST ★:** Kaynak odaklı URL'ler (`GET /api/products/5`), HTTP fiilleri (GET/POST/PUT/PATCH/DELETE), durum kodları. En yaygın stil.
- **Versiyonlama ◇:** Eski istemcileri kırmadan API'yi geliştirmek. *URL* (`/v1/`), *Header*, *Query string*. Paket: `Asp.Versioning`.
- **OpenAPI / Swagger ★:** API'yi makine okunur şekilde tanımlar; etkileşimli test arayüzü sağlar.
  - **Swashbuckle** (klasik), **NSwag** (istemci kodu üretimi de var), **Microsoft.AspNetCore.OpenApi** (.NET 9 yerleşik), **Scalar** (modern arayüz).
- **ProblemDetails (RFC 7807) ★:** Standart hata yanıt biçimi.
- **DTO (Data Transfer Object) ★:** Entity'yi dışarı açmak yerine, sadece gereken alanları taşıyan nesne. *Neden:* güvenlik (over-posting), esneklik.
- **Pagination / Filtering / Sorting ★:** Büyük listeleri sayfalama.
- **Rate Limiting:** İstek sınırlama.
- **Idempotency Key:** Aynı isteğin tekrarında çift işlem önleme.
- **HATEOAS ○:** Yanıtta sonraki olası aksiyonlara bağlantılar.
- **gRPC / GraphQL / SignalR:** Bkz. Bölüm 2.
- **API Gateway ○:** (YARP, Ocelot) Tek giriş noktası, yönlendirme, kimlik doğrulama, rate limit; mikroservislerde.
- **BFF (Backend for Frontend) ○:** Her ön yüz için özel backend katmanı.

---

## 9. Uygulama Katmanı Kütüphaneleri

### Mediator
- **MediatR ★:** İstek/handler yönlendirici; CQRS ve pipeline (behavior) için. *(Not: ticari lisansa geçti, lisans durumunu kontrol edin.)*
- **Mediator (source generator) ◇:** MediatR benzeri, hızlı ve açık kaynak alternatif.
- **Wolverine ○:** Mediator + mesajlaşma birleşimi.

### Nesne Eşleme (Mapping)
- **AutoMapper ★ (ticari lisans durumunu kontrol edin):** Konfigürasyonla eşleme. *Eksi:* "sihirli", hata çalışma anında ortaya çıkar.
- **Mapster ★:** Hızlı, kolay.
- **Mapperly ◇:** **Derleme zamanında** kod üretir; en hızlı, hatalar derlemede görünür.
- **Manuel:** Basit ve şeffaf, küçük projeler için yeterli.

### Doğrulama (Validation)
- **FluentValidation ★:** Akıcı kural tanımı (`RuleFor(x => x.Email).EmailAddress()`).
- **DataAnnotations ★:** Özellik üzerinde `[Required]`, `[StringLength]` öznitelikleri. Basit durumlar için.

### Sonuç ve Hata Yönetimi
- **Result Pattern:** `ErrorOr`, `FluentResults`, `Ardalis.Result` ya da özel `Result<T>`.
- **Global Exception Handling ★:** Middleware veya `IExceptionHandler` ile hataları tek noktada yakalayıp standart yanıt döndürme.

### Pipeline Behavior'ları
İstek işlenirken araya giren ortak adımlar: doğrulama, loglama, önbellek, transaction, performans ölçümü.

---

## 10. Çapraz Kesen Konular (Cross-Cutting)

### Loglama
- **Serilog ★:** Yapılandırılmış (structured) loglama; çok sayıda sink (Console, File, Seq, Elasticsearch, Application Insights).
- **NLog ◇:** Olgun, konfigürasyon tabanlı.
- **Microsoft.Extensions.Logging ★:** Yerleşik soyutlama; Serilog/NLog bunun arkasında çalışır.
- **Yapılandırılmış log:** Metin yerine alan alan veri (aranabilir/analiz edilebilir).

### Önbellek (Cache)
- **In-Memory:** Uygulama belleğinde, tek sunucu için.
- **Redis (Distributed Cache) ★:** Çoklu sunucu ortak cache.
- **HybridCache (.NET 9):** L1 bellek + L2 dağıtık, "stampede" koruması.
- **Output Caching / Response Caching:** HTTP yanıtını önbellekleme.
- **Cache stratejileri:** Cache-Aside, Write-Through, TTL, invalidation.

### Konfigürasyon ve Gizli Bilgiler
- **appsettings.json + ortam dosyaları**, **Environment Variables**, **User Secrets** (geliştirme), **Azure Key Vault / AWS Secrets Manager / HashiCorp Vault** (üretim).
- **Kural:** Parolayı/anahtarı **asla** repoya koymayın.

### HTTP İstemci ve Dayanıklılık
- **HttpClientFactory (typed client) ★**, **Refit ◇** (arayüzden istemci), **Polly / Microsoft.Extensions.Resilience ★** (retry, timeout, circuit breaker).

### Diğerleri
- **CORS:** Farklı kökenlerden (SPA) erişim izni.
- **Health Checks ★:** `/health` uçları; orkestratör ve izleme için.
- **Rate Limiting:** DoS/kötüye kullanım koruması.
- **Compression:** Brotli/Gzip yanıt sıkıştırma.
- **Localization (i18n):** Çok dilli destek.
- **E-posta:** MailKit, SendGrid, Mailgun.
- **Dosya depolama:** Yerel disk, Azure Blob, AWS S3, MinIO.
- **Arama:** Elasticsearch, Meilisearch, Typesense, PostgreSQL full-text.
- **PDF/Excel:** QuestPDF, iText, EPPlus/ClosedXML.
- **Zamanlama:** Cron ifadeleri.

---

## 11. Mesajlaşma ve Arka Plan İşleri

### Arka Plan İşleri
- **Hosted Service / BackgroundService ★:** Yerleşik; basit sürekli işler.
- **Hangfire ◇:** Kalıcı iş kuyruğu + dashboard + tekrarlı işler.
- **Quartz.NET ◇:** Gelişmiş zamanlayıcı (cron).

### Mesaj Aracıları (Broker)
- **RabbitMQ ★:** Klasik, esnek kuyruk/yönlendirme.
- **Apache Kafka ◇:** Yüksek hacimli olay akışı, log tabanlı.
- **Azure Service Bus / AWS SQS-SNS ◇:** Yönetilen bulut kuyrukları.
- **Redis Streams, NATS ○.**

### .NET Mesajlaşma Kütüphaneleri
- **MassTransit ★:** Broker soyutlaması, saga, retry, outbox.
- **Wolverine, CAP, NServiceBus (ticari), Rebus.**

**Ne zaman?** Servisler arası gevşek bağlılık, uzun süren işler (e-posta, rapor), ani yük tamponlama.

---

## 12. Ön Yüz (Frontend)

### Sunucu Tarafı Render
- **Razor (MVC/Pages):** Sunucuda HTML üretimi.
- **HTMX ○:** HTML öznitelikleriyle AJAX; JS yazmadan dinamiklik.

### SPA Çerçeveleri
- **React ★:** En yaygın, geniş ekosistem; (Next.js ile SSR).
- **Angular ★:** Tam kapsamlı, TypeScript, kurumsal; dik öğrenme eğrisi.
- **Vue ◇:** Kolay öğrenme, esnek.
- **Svelte ○:** Derleyici tabanlı, hafif.
- **Blazor ◇:** C# ile (Bölüm 2).

### UI Kütüphaneleri
- **Bootstrap ★**, **Tailwind CSS ★** (utility-first), **Material UI / MudBlazor**, **AdminLTE**, **Radzen**, **Fluent UI**.

### Araçlar
- **npm/pnpm, Vite, Webpack, LibMan** (basit istemci kütüphane yönetimi), **TypeScript.**

---

## 13. Test

### Test Piramidi
Çok **birim**, orta **entegrasyon**, az **E2E** test.

- **Birim Test (Unit):** Tek sınıf/metot, bağımlılıklar sahte. Hızlı.
- **Entegrasyon Testi:** Gerçek DB/HTTP ile birlikte. `WebApplicationFactory` + **Testcontainers** (testte gerçek Docker DB).
- **E2E / UI Testi:** Playwright, Selenium; tarayıcıyı otomatikleştirir.
- **Mimari Test:** NetArchTest/ArchUnitNET; "Domain, Infrastructure'a bağımlı olamaz" gibi kuralları otomatik doğrular.
- **Snapshot Test:** Verify.
- **Performans/Yük:** BenchmarkDotNet (mikro), k6/NBomber/JMeter (yük).
- **Mutasyon Testi:** Stryker.NET (testlerin kalitesini ölçer).

### Çerçeveler
- **xUnit ★** (modern standart), **NUnit ◇**, **MSTest ◇**.
- **Mock:** Moq ★ (SponsorLink tartışması nedeniyle alternatifleri değerlendirin), NSubstitute ◇, FakeItEasy.
- **Assertion:** FluentAssertions (ticari lisansa geçti, Shouldly alternatif).
- **Veri üretimi:** Bogus, AutoFixture.
- **Kapsam:** coverlet + ReportGenerator.
- **Yaklaşımlar:** TDD (önce test), BDD (SpecFlow/Reqnroll, Gherkin).

---

## 14. Gözlemlenebilirlik

Üç sütun: **Log** (ne oldu), **Metrik** (ne kadar), **Trace** (hangi isteğin yolu).

- **OpenTelemetry ★:** Üçünü toplamak için sağlayıcıdan bağımsız standart.
- **Prometheus + Grafana ◇:** Metrik toplama + panolar.
- **Jaeger / Zipkin / Tempo:** Dağıtık izleme (trace).
- **Seq, ELK (Elasticsearch-Logstash-Kibana), Loki:** Log analizi.
- **Application Insights / Datadog / New Relic / Sentry ◇:** Yönetilen APM/hata takibi.
- **Health Checks + Uptime izleme.**
- **Correlation ID:** Bir isteğin tüm loglarını bağlayan kimlik.

---

## 15. DevOps, Dağıtım ve Bulut

- **Git ★:** Sürüm kontrol. Dallanma: GitHub Flow, GitFlow, Trunk-based.
- **Docker ★:** Uygulamayı bağımlılıklarıyla konteyner imajına paketler. *Multi-stage build* ile küçük imaj.
- **docker-compose ★:** Uygulama + DB + Redis gibi birden çok konteyneri yerelde ayağa kaldırma.
- **Kubernetes (K8s) ◇:** Konteyner orkestrasyonu (ölçekleme, kendini onarma). **Helm** paket yöneticisi.
- **.NET Aspire ◇:** Dağıtık .NET uygulamalarını yerelde orkestre etme, gözlemleme ve dağıtım hazırlığı.
- **CI/CD ★:** GitHub Actions, Azure DevOps Pipelines, GitLab CI, Jenkins. Build → test → analiz → imaj → dağıtım.
- **IaC (Altyapı Kodu) ○:** Terraform, Bicep, Pulumi.
- **Barındırma:**
  - **IIS** (Windows), **Nginx/Apache + Kestrel** (Linux, ters proxy)
  - **Azure App Service / AWS Elastic Beanstalk / Google Cloud Run** (yönetilen)
  - **Azure Container Apps / ECS / AKS / EKS**
  - **VPS / Coolify / Railway / Fly.io** (basit PaaS)
- **Ters Proxy ve TLS:** Nginx, Traefik, Caddy, YARP; Let's Encrypt sertifikası.
- **Ortam yönetimi:** Development / Staging / Production; ortam bazlı konfigürasyon.
- **Dağıtım stratejileri:** Rolling, Blue-Green, Canary.
- **Veritabanı migration'ının CI/CD'de yönetimi** (otomatik uygulama veya ayrı adım).

---

## 16. Güvenlik

OWASP Top 10 temel alınmalıdır.

- **HTTPS + HSTS** zorunlu.
- **SQL Injection:** Parametreli sorgu (EF Core ve Dapper parametreleriyle güvenli; string birleştirme tehlikeli).
- **XSS:** Çıktı kodlama (Razor otomatik yapar), CSP başlığı.
- **CSRF:** Anti-forgery token (cookie tabanlı formlar).
- **Over-posting / Mass Assignment:** DTO kullanımı.
- **Şifre saklama:** Güçlü karma (Identity varsayılanı PBKDF2; Argon2/bcrypt alternatif). Asla düz metin.
- **Gizli yönetimi:** Key Vault / User Secrets.
- **Güvenlik başlıkları:** CSP, X-Content-Type-Options, X-Frame-Options, Referrer-Policy.
- **Rate limiting & brute force koruması** (hesap kilitleme).
- **CORS'u kısıtlayın** (`*` kullanmayın).
- **Bağımlılık güvenliği:** `dotnet list package --vulnerable`, Dependabot, SCA araçları.
- **Statik analiz (SAST):** SonarQube/CodeQL; **DAST:** OWASP ZAP.
- **Veri koruma:** Hassas veriyi şifreleme (Data Protection API), KVKK/GDPR uyumu.
- **Loglarda hassas veri olmaması.**

---

## 17. Performans ve Ölçekleme

- **Async/await** ile G/Ç'de bloklamama.
- **Sorgu optimizasyonu:** İndeksler, N+1'den kaçınma, `AsNoTracking`, projeksiyon (`Select`).
- **Önbellek** (Bölüm 10).
- **Sayfalama** ve sınırsız veri döndürmeme.
- **Sıkıştırma ve CDN** (statik içerik).
- **Bağlantı havuzu (connection pooling).**
- **Yatay ölçekleme:** Durumsuz tasarım + yük dengeleyici; oturum/cache dış depoda.
- **Dikey ölçekleme:** Daha güçlü sunucu.
- **Veritabanı ölçekleme:** Okuma replikası, bölümleme (partition/sharding).
- **Profilleme:** dotnet-trace, dotnet-counters, PerfView, BenchmarkDotNet.
- **Native AOT ○:** Hızlı başlangıç, küçük boyut (kısıtlamaları var; minimal API ile).

---

## 18. Kod Kalitesi ve Proje Hijyeni

- **.editorconfig:** Ortak stil.
- **Analyzer'lar:** Roslyn analyzers, StyleCop, Roslynator, SonarAnalyzer.
- **Nullable reference types:** Null hatalarını derlemede yakalama.
- **TreatWarningsAsErrors:** Uyarıları hata say.
- **Directory.Build.props:** Tüm projeler için ortak ayarlar.
- **Central Package Management (Directory.Packages.props):** Paket sürümlerini tek yerde tutma.
- **global.json:** SDK sürümünü sabitleme.
- **Format:** `dotnet format`, CSharpier.
- **Pre-commit hook:** Husky.Net.
- **Conventional Commits + SemVer:** Anlamlı commit ve sürümleme.
- **Dokümantasyon:** README, XML yorumları, ADR (Architecture Decision Records), OpenAPI.
- **Dependabot / Renovate:** Otomatik bağımlılık güncelleme.

---

## 19. Hızlı Karar Rehberi

| Soru | Eğer… | O zaman |
|---|---|---|
| ORM mi Dapper mı? | Hızlı geliştirme, migration, karmaşık ilişki | **EF Core** |
| | Ham performans, karmaşık SQL, mevcut DB | **Dapper** |
| | İkisi de gerekli | **EF Core (yaz) + Dapper (oku)** |
| JWT mi Cookie mi? | Tarayıcıda sunucu render (MVC/Razor) | **Cookie** |
| | API + mobil/SPA | **JWT (+Refresh)** |
| | Kullanıcı yönetimini sıfırdan yazmak istemiyorum | **ASP.NET Core Identity** |
| | SSO/sosyal giriş, yönetimi dışarı ver | **OIDC (Keycloak/Auth0/Entra)** |
| Hangi DB? | Emin değilim, genel | **PostgreSQL** (veya SQL Server) |
| | Mikro prototip/test | **SQLite** |
| Hangi mimari? | Küçük/hızlı | **Monolit** |
| | Kurumsal CRUD | **N-Tier** |
| | Karmaşık domain | **Clean / Onion** |
| Controller mı Minimal mi? | Alışkın, zengin özellik | **Controller** |
| | Küçük, hızlı, slice | **Minimal API** |
| Cache? | Tek sunucu | **In-Memory** |
| | Çoklu sunucu | **Redis / HybridCache** |
| Loglama? | Genel | **Serilog** |
| Test? | Genel | **xUnit + NSubstitute/Moq + Testcontainers** |

---

## 20. Sözlük

| Terim | Anlamı |
|---|---|
| **ORM** | Nesne-ilişkisel eşleyici; tablolar ↔ sınıflar |
| **Micro-ORM** | SQL'i sizin yazdığınız, yalnızca eşleme yapan hafif kütüphane |
| **Entity** | Veritabanındaki bir kaydı temsil eden sınıf |
| **DTO** | Katmanlar/istemci arasında veri taşıyan nesne |
| **DI** | Bağımlılıkların dışarıdan verilmesi |
| **Middleware** | HTTP istek hattında sırayla çalışan bileşen |
| **Migration** | Veritabanı şemasının sürümlü değişikliği |
| **CRUD** | Create-Read-Update-Delete |
| **Stateless** | Sunucunun istemci durumunu tutmaması |
| **Token** | Kimliği taşıyan imzalı veri parçası |
| **Claim** | Kullanıcı hakkında bir iddia (rol, e-posta…) |
| **Idempotent** | Aynı isteğin tekrarının aynı sonucu vermesi |
| **N+1 problemi** | Bir liste için 1 + N ayrı sorgu atılması |
| **Bounded Context** | DDD'de belirli modelin geçerli olduğu sınır |
| **Aggregate** | Birlikte tutarlı kalan nesne grubu |
| **Boilerplate** | Tekrarlanan şablon kod |
| **Scaffolding** | Hazır kod iskeleti üretimi |
| **CI/CD** | Sürekli entegrasyon / sürekli dağıtım |
| **IaC** | Altyapıyı kodla tanımlama |
| **Observability** | Sistemin dışarıdan iç durumunun anlaşılabilirliği |

---

## 21. Katalog Manifest Şeması (Açıklamalar için)

Her seçeneğin sihirbazda ve `nascore explain` içinde görünen açıklama verisi manifestte tutulur:

```yaml
id: data.dapper
category: data-access
displayName: Dapper
tier: common            # core | common | niche
summary:
  tr: "Hafif Micro-ORM. SQL'i siz yazarsınız, sonuçları nesneye hızlıca eşler."
whenToUse:
  tr: ["Performans kritik okuma", "Karmaşık/rapor SQL'leri", "Saklı yordam kullanımı"]
pros:
  tr: ["Çok hızlı", "SQL üzerinde tam kontrol", "Öğrenmesi kolay"]
cons:
  tr: ["SQL elle yazılır", "Migration ve change tracking yok"]
alternatives: [data.efcore, data.hybrid]
learnMore:
  - { title: "Dapper resmi sayfası", url: "https://github.com/DapperLib/Dapper" }
requires: []
conflicts: []
suggests: [migration.fluentmigrator]
```

**Sihirbaz davranışı:**
- Her menüde seçenek adının yanında tek satır özet gösterilir.
- Bir seçenekte `?` / `i` tuşuyla ayrıntı paneli açılır (Nedir, Ne zaman, Artı/Eksi).
- Seçenek eşiği: "Bilmiyorum, öner" → kısa 3-4 soruluk **karar yardımcısı** (proje boyutu, ekip, performans ihtiyacı, istemci türü) çalışır ve öneri profili çıkarır.
- Özet ekranında her seçimin gerekçesi ve uyarılar gösterilir.
- `nascore explain dapper` ve `nascore compare efcore dapper` komutları.

---

> **Bakım notu:** Bu katalog yaşayan bir dokümandır. Bazı kütüphanelerin lisans durumu değişmiştir (MediatR, AutoMapper, FluentAssertions, Moq gibi) ve teknolojiler hızla evrilir. Her manifestte `lastReviewed` tarihi tutulmalı ve yılda en az iki kez gözden geçirilmelidir.
