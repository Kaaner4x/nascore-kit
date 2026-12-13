# Nascore – Detaylı Proje Geliştirme Taslağı

> Hedef: Bir ASP.NET Core projesinin **tüm katmanları** için en yaygın seçenekleri sunan, seçimleri birleştirip **derlenebilir ve tutarlı** bir çözüm üreten, sonradan da genişletilebilen (`add`, `generate`) bir iskelet/scaffolding platformu.

---

> **Tamamlayıcı doküman:** Tüm süreçlerin ve teknolojilerin açıklamalı rehberi (nedir / ne zaman seç / artı-eksi) için bkz. [bilgi_katalogu.md](bilgi_katalogu.md). Bu katalog, sihirbazdaki yardım metinlerinin ve `nascore explain` komutunun kaynağıdır. Böylece kullanıcı bir seçeneği (örn. Dapper) bilmese de karar verebilir.

## 1. Vizyon ve Tasarım İlkeleri

| İlke | Anlamı |
|---|---|
| **Composable (birleştirilebilir)** | Hazır "tam şablon" yok. Her seçim bağımsız bir *özellik (feature)* olarak iskelete eklenir. |
| **Deterministik çekirdek** | Aynı seçim → birebir aynı çıktı. AI yalnızca opsiyonel üst katman. |
| **Her kombinasyon derlenir** | Geçerli her kombinasyon CI'da `dotnet build` + test ile doğrulanır. |
| **Veri odaklı kataloğu** | Seçenekler koda gömülü değil, bildirimsel manifestlerde (JSON/YAML) tanımlı. Yeni seçenek = yeni manifest + şablon. |
| **Yaşayan proje** | Üretim tek seferlik değil: `nascore add`, `nascore generate` ile proje büyürken de kullanılır. |
| **Önizleme ve geri alma** | `--dry-run`, diff görünümü, hata durumunda temiz rollback. |
| **Etkileşimli + otomasyon** | Sihirbaz (Spectre.Console) ve eşdeğer bayraklar / profil dosyası. |

---

## 2. Seçenek Kataloğu (Eksenler)

Her eksen bir **soru adımı**dır. İşaretler: ★ çok yaygın, ◇ yaygın, ○ niş/ileri faz.

### 2.1 Proje Türü (Sunum katmanı)
- ★ Web API (Controller tabanlı)
- ★ Minimal API
- ★ MVC (Razor Views)
- ◇ Razor Pages
- ◇ Blazor Server / Blazor WebAssembly / Blazor Web App (Interactive)
- ◇ gRPC servisi
- ○ SignalR (gerçek zamanlı hub)
- ○ Worker Service / Background servis
- ○ GraphQL (HotChocolate)
- ○ Birden çok sunum (API + MVC + Worker, bir çözümde)

### 2.2 Mimari Yaklaşım
- ★ **Monolitik (tek proje)**
- ★ **N-Tier (Katmanlı)**: Core / DataAccess / Business / Web
- ★ **Clean Architecture**: Domain / Application / Infrastructure / WebApi
- ★ **Onion Architecture**: Domain (Entities + Domain Services) → Application/Service → Infrastructure/Persistence → Presentation
- ◇ **Hexagonal (Ports & Adapters)**
- ◇ **Vertical Slice Architecture** (özellik bazlı klasörler, MediatR/Carter)
- ◇ **Modüler Monolit** (modül başına sınır + public contract)
- ○ **Mikroservis** (çoklu servis + gateway + ortak altyapı)
- ○ **CQRS ayrı okuma/yazma** (mimariden bağımsız eklenti olarak)
- ○ **DDD Tactical** (Aggregate, ValueObject, DomainEvent temel sınıfları)

> **Not:** Clean ve Onion benzer ama farklıdır: Onion'da Domain Services ayrı halkadır ve genelde Repository arayüzleri Domain'de, Clean'de ise Application'dadır. Nascore bu farkı katman şablonlarına yansıtır.

### 2.3 Veri Erişimi
- ★ Entity Framework Core
- ★ Dapper
- ◇ EF Core + Dapper (yazma EF, okuma Dapper)
- ◇ ADO.NET (saf)
- ○ NHibernate, LinqToDB, RepoDB
- ○ Document/NoSQL sürücüleri: MongoDB.Driver, Cosmos DB, Redis OM

Alt seçimler:
- **Desen:** Generic Repository / Specific Repository / Repository'siz (doğrudan DbContext) · Unit of Work · Specification Pattern (Ardalis.Specification)
- **Yaklaşım (EF):** Code First (migration) / Database First (scaffold)
- **Ek:** Soft Delete, Audit alanları (CreatedAt/By…), Global Query Filter, Multi-tenancy (ortak şema / şema bazlı / DB bazlı), Optimistic concurrency (RowVersion), Outbox tablosu

### 2.4 Veritabanı Sağlayıcısı
- ★ SQL Server · ★ PostgreSQL · ★ MySQL/MariaDB · ★ SQLite
- ◇ Oracle · ◇ MongoDB · ◇ In-Memory (yalnızca test)
- ○ Cosmos DB, DynamoDB, CockroachDB

### 2.5 Kimlik Doğrulama ve Yetkilendirme
- ★ JWT Bearer (+ Refresh Token opsiyonu)
- ★ Cookie-Based
- ★ ASP.NET Core Identity (Cookie veya JWT ile birleşimli)
- ◇ OAuth2 / OpenID Connect harici sağlayıcılar: Google, Microsoft, GitHub, Facebook
- ◇ API Key Authentication (servisler arası)
- ◇ Keycloak / Auth0 / Azure AD (Entra ID) / Azure AD B2C entegrasyonu
- ○ Duende IdentityServer / OpenIddict (kendi IdP'n)
- ○ Passkey/WebAuthn, 2FA (TOTP), Magic link

Yetkilendirme:
- Role-based · Policy-based · Claim-based · Permission-based (dinamik izin tablosu) · Resource-based

### 2.6 API Stili ve Dokümantasyon
- REST (varsayılan) · Versiyonlama (URL / Header / Query) · Swagger (Swashbuckle) / NSwag / Scalar / Microsoft.AspNetCore.OpenApi · Problem Details (RFC 7807) · Pagination/Filtering/Sorting altyapısı · HATEOAS (○) · Response Wrapper (`Result<T>`)

### 2.7 Uygulama Katmanı Kütüphaneleri
- **Mediator:** MediatR · Mediator (source-generated) · Wolverine · yok
- **Mapping:** Mapster · AutoMapper · manuel · Riok.Mapperly (source generator)
- **Validation:** FluentValidation · DataAnnotations
- **Sonuç tipi:** Result Pattern (ErrorOr / FluentResults / özel)
- **Pipeline behavior'ları:** Validation, Logging, Caching, Transaction, Performance

### 2.8 Çapraz Kesen Modüller
| Alan | Seçenekler |
|---|---|
| Logging | Serilog (Console/File/Seq/Elastic) · NLog · Microsoft.Extensions.Logging |
| Hata yönetimi | Global Exception Middleware · `IExceptionHandler` (.NET 8+) · ProblemDetails |
| Cache | In-Memory · Redis (Distributed) · HybridCache (.NET 9) · Output Caching · Response Caching |
| Rate limiting | Yerleşik `RateLimiter` · AspNetCoreRateLimit |
| CORS · HTTPS/HSTS · Güvenlik başlıkları | Hazır politika şablonları |
| Health Checks | Liveness/Readiness + DB/Redis kontrolleri + UI |
| Konfigürasyon | Options Pattern · User Secrets · Azure Key Vault · ortam bazlı appsettings |
| Arka plan işleri | Hosted Service · Hangfire · Quartz.NET |
| Mesajlaşma | MassTransit · Wolverine · CAP · RabbitMQ.Client · Azure Service Bus · Kafka |
| E-posta / SMS | MailKit · SendGrid · SMTP şablonu |
| Dosya depolama | Yerel disk · Azure Blob · AWS S3 · MinIO |
| Arama | Elasticsearch · Meilisearch · EF full-text |
| Çok dilli (i18n) | Resource dosyaları · RequestLocalization |
| HTTP istemci | Typed HttpClient · Refit · Polly (retry/circuit breaker) · Resilience (.NET 8) |
| Gerçek zamanlı | SignalR |

### 2.9 Gözlemlenebilirlik
OpenTelemetry (trace/metric/log) · Prometheus · Grafana · Jaeger · Seq · Application Insights · Serilog sink'leri

### 2.10 Ön Yüz (UI) Seçenekleri
- MVC/Razor için: Bootstrap · Tailwind · AdminLTE şablonu · libman/npm yönetimi
- API + ayrı SPA: React (Vite) · Angular · Vue · Svelte · Next.js (monorepo klasörü olarak)
- Blazor için: MudBlazor · Radzen · Blazorise · Fluent UI
- ○ HTMX + Razor

### 2.11 Test
- Test çerçevesi: xUnit · NUnit · MSTest
- Mock: Moq · NSubstitute · FakeItEasy
- Yardımcılar: FluentAssertions (veya Shouldly) · AutoFixture · Bogus (sahte veri)
- Test türleri: Unit · Integration (`WebApplicationFactory` + Testcontainers) · Architecture testleri (NetArchTest / ArchUnitNET) · Snapshot (Verify) · Benchmark (BenchmarkDotNet) · E2E (Playwright)
- Kod kapsamı: coverlet + ReportGenerator

### 2.12 DevOps ve Dağıtım
- Docker (multi-stage Dockerfile, `.dockerignore`) · docker-compose (uygulama + DB + Redis + MQ)
- CI/CD: GitHub Actions · Azure DevOps · GitLab CI
- Kubernetes manifest / Helm chart · Aspire (.NET Aspire AppHost) · Terraform/Bicep (○)
- Kod kalitesi: `.editorconfig` · Analyzers (Roslynator, StyleCop, SonarAnalyzer) · `Directory.Build.props` · Central Package Management (`Directory.Packages.props`) · `global.json` · nullable + TreatWarningsAsErrors
- Git: `git init`, `.gitignore`, ilk commit, pre-commit hook (Husky.Net), Conventional Commits, Dependabot/Renovate

### 2.13 Genel Proje Ayarları
- Hedef .NET: 8 (LTS) · 9 · 10 (LTS) – SDK'dan algılanır
- Çözüm formatı: `.sln` / `.slnx`
- Namespace/Root adı kuralları, lisans dosyası, README şablonu, CHANGELOG
- Dil: Türkçe/İngilizce yorum ve README

---

## 3. Uyumluluk ve Kural Motoru (Feature Graph)

Seçimler bir **yönlü bağımlılık/çakışma grafı** olarak modellenir. Her özellik manifestinde şunlar bulunur:

```yaml
id: auth.jwt
requires: [ ]                    # zorunlu bağımlılıklar
requiresAny: [ project.webapi, project.minimalapi, project.blazor-wasm-hosted ]
conflicts: [ auth.cookie ]       # birlikte kullanılamaz (veya birlikte kullanım için ayrı "hybrid" özelliği)
suggests: [ module.refreshtoken ]
packages:
  - { id: Microsoft.AspNetCore.Authentication.JwtBearer, version: "managed" }
templates: [ ... ]
patches: [ ... ]                 # mevcut dosyalara eklenecek parçalar
```

Örnek kurallar:

| Kural | Neden |
|---|---|
| MVC/Razor Pages → varsayılan Cookie; JWT sadece API'de önerilir | Tarayıcı oturumu için doğal seçim |
| ASP.NET Identity → EF Core gerektirir (Dapper ile özel store gerekir, uyarı verilir) | Identity'nin store altyapısı |
| Specification Pattern → EF Core | Ardalis.Specification EF'e bağlı |
| Dapper → Migration yok; DbUp/FluentMigrator önerilir | Şema yönetimi boşluğu |
| MongoDB → Repository'ler farklı; Unit of Work/Transaction sınırlı | Davranış farkı |
| Vertical Slice → MediatR önerilir; Generic Repository önerilmez | İdiomatik kullanım |
| Mikroservis → Mesajlaşma + Docker + Health Check otomatik önerilir | Operasyonel gereklilik |
| Minimal API + Swagger → `AddEndpointsApiExplorer` | Doğru kayıt |
| Blazor WASM + JWT → Token saklama/`AuthenticationStateProvider` şablonu | Ön yüz tarafı gerekir |
| SQLite → Üretim uyarısı, Docker compose'da DB servisi eklenmez | Bağlamsal |

Motorun çıktıları: (a) geçersiz kombinasyonlar için **engelleme**, (b) riskli kombinasyonlar için **uyarı**, (c) **akıllı öneriler**, (d) sihirbazda yalnızca **geçerli seçeneklerin** gösterilmesi (dinamik menü).

**Hazır Profiller (Preset):** "Kurumsal API", "Hızlı Prototip", "Clean + CQRS", "Modüler Monolit", "MVC Admin Paneli". Kullanıcı profil seçip sonra özelleştirebilir.

---

## 4. Aracın Kendi Mimarisi

```
Nascore/
├── src/
│   ├── Nascore.Cli/                # Spectre.Console.Cli komutları (new, add, generate, doctor, list, upgrade)
│   ├── Nascore.Engine/             # Feature graph, çözümleyici, plan oluşturucu (UI'dan bağımsız)
│   ├── Nascore.Catalog/            # Özellik manifestleri (YAML/JSON) + şema doğrulama
│   ├── Nascore.Templates/          # Gömülü şablonlar (Scriban) – özellik başına klasör
│   ├── Nascore.Generators/         # Dosya yazma, Roslyn/MSBuild düzenleyiciler, dotnet CLI sarmalayıcı
│   ├── Nascore.PackageResolver/    # NuGet sürüm çözümleme + güvenli sürüm tablosu
│   ├── Nascore.Ai/                 # (Opsiyonel) Sağlayıcı soyutlaması: Gemini/OpenAI/Claude/Ollama
│   └── Nascore.Shared/
├── tests/
│   ├── Nascore.Engine.Tests/       # Kural/graf birim testleri
│   ├── Nascore.Snapshot.Tests/     # Verify ile üretilen dosya ağaçları
│   └── Nascore.Matrix.Tests/       # Üretip derleyen entegrasyon testleri
├── docs/
└── catalog/                        # (Alternatif) Topluluk katkısı için ayrı repo/klasör
```

### 4.1 Üretim Hattı (Pipeline)

```mermaid
flowchart LR
  A[Sihirbaz / Bayraklar / Profil] --> B[Seçim Modeli]
  B --> C[Feature Graph Çözümleyici]
  C -->|geçersiz| X[Hata/Uyarı + Öneri]
  C --> D[Üretim Planı: dosyalar, paketler, patch'ler]
  D --> E[Dry-run / Diff Önizleme]
  E --> F[Dosya Üretimi + Patch Uygulama]
  F --> G[dotnet restore + build doğrulama]
  G --> H[git init + ilk commit]
  G -->|hata| R[Rollback + rapor]
```

Kritik tasarım kararları:
1. **Plan/uygula ayrımı:** Önce bellekte "plan" oluşur (hangi dosya, hangi paket). Böylece dry-run, test ve rollback kolaylaşır.
2. **Şablon motoru:** Scriban (güvenli, güçlü). Dosya adlarında da değişken desteği (`{{ProjectName}}.Core`).
3. **Patch (birleştirme) mekanizması:** `Program.cs`, `appsettings.json`, `*.csproj` gibi ortak dosyalar için **işaretçi tabanlı enjeksiyon**. Örneğin şablonda `// <nascore:services>` ve `// <nascore:middleware>` işaretçileri bulunur, her özellik kendi parçasını sıralı ekler. JSON için JSON-merge, csproj için XML düzenleme (veya `dotnet add package/reference`) kullanılır. Roslyn ile akıllı düzenleme sonraki iyileştirmedir.
4. **Paket sürümleri:** Sürümler `Directory.Packages.props` içinde merkezi tutulur. Nascore'un kataloğunda "test edilmiş sürüm seti" bulunur. İsteğe bağlı `--latest` ile NuGet'ten güncel sürüm.
5. **Hedef framework uyumu:** Manifestte `minSdk`/`tfm` koşulları (ör. HybridCache .NET 9+).
6. **Idempotentlik:** `nascore add` aynı özelliği iki kez eklemez; proje kökündeki `nascore.json` hangi özelliklerin kurulduğunu ve şablon sürümünü kaydeder.

### 4.2 Proje Manifesti (`nascore.json`)

```json
{
  "nascoreVersion": "1.0.0",
  "templateSetVersion": "2026.12",
  "project": { "name": "Shop", "type": "webapi", "tfm": "net10.0" },
  "architecture": "onion",
  "features": ["data.efcore", "db.postgres", "auth.jwt", "mod.serilog", "mod.fluentvalidation", "devops.docker"],
  "options": { "repositoryPattern": "generic", "unitOfWork": true }
}
```

Bu dosya hem `add/generate` komutlarının, hem de CI'da aynı profille yeniden üretimin temelidir.

---

## 5. CLI Komut Yüzeyi

| Komut | Amaç |
|---|---|
| `nascore new [ad]` | Sihirbaz ile yeni çözüm |
| `nascore new Shop --arch onion --orm efcore --db postgres --auth jwt --modules serilog,validation --yes` | Etkileşimsiz |
| `nascore new --profile ./team.nascore.yaml` | Takım standardı profil ile |
| `nascore add <özellik>` | Var olan projeye özellik ekleme (ör. `add redis`, `add docker`) |
| `nascore generate entity Product --props "Name:string,Price:decimal"` | Entity + repository + servis + controller/endpoint + DTO + validator + (opsiyonel) migration + test |
| `nascore generate crud`, `module`, `service`, `endpoint`, `handler` | Mimariye duyarlı kod üretimi |
| `nascore list [features/presets]` | Katalog |
| `nascore explain <kombinasyon>` | Seçimin neden uyarı/öneri verdiğini açıklar |
| `nascore doctor` | SDK, Docker, EF tools, port kontrolleri |
| `nascore upgrade` | Şablon sürümü güncellemesi için fark/patch önerisi |
| `nascore ai ...` | Opsiyonel AI üretimi |

`generate` komutları, `nascore.json` okuyup **seçili mimariye göre** doğru katmanlara dosya bırakır (örn. Onion'da entity Domain'e, repository arayüzü Domain'e, implementasyon Infrastructure'a).

---

## 6. Mimari Şablonlarının Örnek Yapıları

**Onion**
```
Shop.sln
src/
 ├─ Shop.Domain/            # Entities, ValueObjects, Domain Services, Repository arayüzleri, Domain Events
 ├─ Shop.Application/       # (Service) arayüzleri, DTO, Mapping, Validators, CQRS handler'ları
 ├─ Shop.Infrastructure/    # DbContext, Repository impl., Identity, dış servisler (Mail, Cache, Storage)
 └─ Shop.WebApi/            # Controllers/Endpoints, Middleware, DI birleşimi
tests/
 ├─ Shop.Domain.Tests/ ├─ Shop.Application.Tests/ ├─ Shop.IntegrationTests/ └─ Shop.Architecture.Tests/
```

**Clean:** Domain / Application (arayüzler burada) / Infrastructure / Presentation (+ Contracts opsiyonel).

**Vertical Slice:** Tek Web projesi, `Features/Orders/CreateOrder/{Endpoint,Command,Handler,Validator}.cs`, `Common/`, `Infrastructure/`.

**Modüler Monolit:** `Modules/Catalog/{Catalog.Api,Catalog.Application,Catalog.Domain,Catalog.Infrastructure,Catalog.Contracts}`, `Host/`, `BuildingBlocks/`. Modüller arası sadece Contracts + entegrasyon event'leri.

**Mikroservis:** `services/*`, `gateway/` (YARP), `building-blocks/`, `docker-compose.yml`, opsiyonel Aspire AppHost.

**Architecture Tests**, seçilen mimarinin bağımlılık kurallarını (Domain hiçbir şeye bağımlı olmasın vb.) otomatik doğrular. Nascore bu testleri **mimari ile birlikte üretir**, bu da büyük bir kalite farkı yaratır.

---

## 7. Kalite ve Test Stratejisi (Aracın Kendisi İçin)

1. **Birim testler:** Feature graph kuralları, çözümleyici, patch motoru.
2. **Snapshot testleri (Verify):** Her temsilî kombinasyonun üretilen dosya ağacı/çıktısı onaylı snapshot ile karşılaştırılır. Şablon değişikliği net görünür.
3. **Matrix derleme testleri (CI):** Kombinasyonların tamamını üretmek mümkün olmayacağından:
   - **Pairwise (ikili kombinasyon) testi** ile her seçenek çifti en az bir kez kapsanır (PICT/özel araç).
   - Her gece tam/rastgele örneklem, her PR'da çekirdek set.
   - Üretilen projede: `dotnet build -warnaserror`, `dotnet test`, mümkünse konteynerle smoke test (`/health` 200).
4. **Cross-OS:** Windows, Linux, macOS'ta çalıştırma (yol ayracı, satır sonu, `dotnet` bulma).
5. **Bağımlılık güncelliği:** Haftalık otomasyon, katalogdaki paket sürümlerini yükseltir ve matrix testini çalıştırır.
6. **Telemetri (opt-in):** Hangi seçenekler popüler/hata veriyor. Varsayılan kapalı, şeffaf.

---

## 8. Opsiyonel AI Katmanı

- **Sağlayıcı soyutlaması** (`IAiProvider`): Gemini, OpenAI, Claude, Azure OpenAI ve yerel (Ollama).
- Anahtar yönetimi: ortam değişkeni / işletim sistemi anahtar deposu / `user-secrets`. Asla log'a veya repoya yazılmaz.
- Kullanım alanları: (1) Alan tarifinden ("e-ticaret: ürün, sipariş, müşteri") **entity/ilişki taslağı** üretme, (2) iş kuralı/servis iskeleti, (3) seed veri, (4) README/dokümantasyon.
- **Güvenli akış:** AI çıktısı yapılandırılmış şemaya (JSON) zorlanır → ardından **deterministik şablonlar** kod üretir. Yani AI kod yazmaz, **model tanımı üretir**; kod yine şablondan çıkar. Bu, derleme güvenilirliğini korur.
- Üretimden sonra `dotnet build` doğrulaması ve başarısızlıkta kullanıcıya bildirme.

---

## 9. Genişletilebilirlik

- **Topluluk katalog paketleri:** Üçüncü taraf özellik paketleri (`nascore add --source ...`). Manifest + şablon + imza.
- **Plugin API:** Özel şirket standartları için (kurumsal logger, iç NuGet feed) kendi özellik kataloğunu ekleme.
- **Özel şablon geçersiz kılma:** `~/.nascore/templates/` altına yerleştirilen dosyalar varsayılanı ezer.
- **Katalog şeması (JSON Schema)** ve `nascore catalog validate` komutu.

---

## 10. Yol Haritası (MVP odaklı olmayan, aşamalı)

| Aşama | İçerik | Çıktı |
|---|---|---|
| **0 – Temel** | Repo yapısı, Catalog/Engine/Templates iskeleti, feature graph, plan/uygula ayrımı, Scriban entegrasyonu, patch işaretçileri, snapshot test altyapısı | Hiç UI yok, test edilebilir çekirdek |
| **1 – İskelet Ailesi** | Proje türleri (WebApi, Minimal, MVC), mimariler (Monolit, N-Tier, Clean, Onion), `.sln/.slnx`, `Directory.*.props`, `.editorconfig`, git | Her mimari derlenir |
| **2 – Veri ve DB** | EF Core, Dapper, EF+Dapper; SQL Server/PostgreSQL/MySQL/SQLite; Repository/UoW; migration; seed | Çalışan CRUD zemini |
| **3 – Kimlik** | JWT(+Refresh), Cookie, Identity, OAuth harici girişler, policy/role/permission | Auth şablonları |
| **4 – Uygulama Katmanı** | MediatR/CQRS, Mapster/AutoMapper, FluentValidation, Result pattern, pipeline behavior'ları | Application katmanı |
| **5 – Modüller** | Serilog, hata yönetimi, Swagger/Scalar, versiyonlama, cache(Redis/Hybrid), rate limit, health checks, CORS, OpenTelemetry | Çapraz kesen modüller |
| **6 – DevOps/Test** | Docker/compose, GitHub Actions/Azure DevOps, test projeleri, architecture tests, Testcontainers, coverage | Kalite ve dağıtım |
| **7 – Yaşayan Araç** | `nascore.json`, `add`, `generate entity/crud`, `doctor`, `explain`, profiller, non-interactive mod | Sürekli kullanım |
| **8 – İleri Mimari** | Vertical Slice, Hexagonal, Modüler Monolit, Mikroservis + YARP + Aspire, mesajlaşma, Outbox, Blazor/SPA şablonları | Geniş kapsam |
| **9 – AI ve Ekosistem** | AI sağlayıcıları, plugin/katalog paketleri, `upgrade` | Genişleme |
| **10 – Yayın** | NuGet `dotnet tool`, dokümantasyon sitesi, sürüm politikası (SemVer), telemetri (opt-in), topluluk katkı rehberi | Kamuya açık sürüm |

> Doğrusal olmak zorunda değil: 0 tamamlandıktan sonra eksenler (2, 3, 4, 5) paralel geliştirilebilir. Her yeni özellik "Tamamlandı" sayılmadan önce: manifest + şablon + snapshot + matrix testi + dokümantasyon gerektirir (**Definition of Done**).

---

## 11. Riskler ve Önlemler

| Risk | Önlem |
|---|---|
| Kombinasyon patlaması | Composable özellikler, pairwise CI, uyumluluk kuralları, "desteklenen kombinasyon matrisi" dokümanı |
| Paket sürümü bozulması | Test edilmiş sürüm tablosu, merkezi paket yönetimi, otomatik yükseltme + CI |
| Şablonların eskimesi | Haftalık otomasyon, `templateSetVersion`, `upgrade` |
| Patch motorunun kırılganlığı | İşaretçi tabanlı enjeksiyon → sonra Roslyn; her patch için test |
| Aşırı mühendislik | Her yeni eksen için önce 1–2 sağlayıcı ile başla, soyutlamayı ikinci örnekte çıkar |
| "Opinionated" olma sorunu | Varsayılanlar iyi, ama her şey override edilebilir. Seçeneklere gerekçe ve artı/eksi açıklaması ekle |
| Bakım yükü (tek geliştirici) | Katalog sadeleştirme, topluluk katkısı, "stable / experimental" etiketleri |
| Lisans/telif | Şablonlar kendi yazımın, MIT lisansı; üçüncü taraf kod kopyalama yok |

---

## 12. Karar Bekleyen Sorular

1. **Şablon motoru:** Scriban (önerim) mı, `dotnet new` şablon paketleri (Template Engine) mi?
2. **Hedef TFM politikası:** Yalnızca en son LTS mı (net10), yoksa 8 + 10 mu?
3. **Önce hangi mimari seti?** (Öneri: Monolit, N-Tier, Clean, Onion)
4. **Çözüm formatı:** `.sln` varsayılan, `.slnx` opsiyon?
5. **Lisans/dağıtım modeli:** Açık kaynak mı, kapalı mı? Katalog topluluğa açılacak mı?
6. **AI:** Hangi sağlayıcı öncelikli, yerel (Ollama) desteği şart mı?
7. **Generate komutları** MVP öncesi mi, sonrası mı?

---

## 13. Önerilen Doküman Yapısı (Repo `docs/`)

`vision.md` · `catalog-reference.md` (tüm seçenekler + uyumluluk matrisi) · `feature-manifest-spec.md` · `template-authoring-guide.md` · `architecture-templates.md` · `cli-reference.md` · `testing-strategy.md` · `ai-integration.md` · `roadmap.md` · `CONTRIBUTING.md`

