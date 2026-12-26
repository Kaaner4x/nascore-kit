# ADR-0003: Teknoloji Yön Değişimi (Rust), Şablon Motoru ve Kapsam Kararları

- **Tarih:** 2026-12-26
- **Durum:** Kabul edildi (`ADR-0001` üzerindeki hibrit motor ve dağıtım kararlarını günceller)

## Karar Özeti

| # | Konu | Karar |
|---|---|---|
| 1 | Geliştirme dili | **Rust** (yüksek hız, tek dosya binary, dil/ekosistem bağımsız otomasyon çekirdeği) |
| 2 | Şablon motoru | **Tamamen kendi şablon motorumuz (Yöntem B)** — dış CLI (`dotnet new`) bağımlılığı olmadan deterministik üretim |
| 3 | Arayüz ve komutlar | Öncelikle **Terminal (CLI)**, tüm komutlar sade ve **İngilizce** (`new`, `add`, `generate`, `list`, `explain`, `doctor`). Çekirdek arayüzden bağımsız tutulur (ileride masaüstü arayüzüne açık) |
| 4 | Kapsam ve mimari | **Mikroservis desteği dahil**; yalnızca .NET değil ileride başka ürün/teknolojilerin de entegre edilebileceği modüler, veri odaklı katalog mimarisi |
| 5 | İşaretçi politikası | Varsayılan olarak yer imleri (`// <nascore:slot>`) kalır; isteğe bağlı `--clean-markers` bayrağı eklenir |
| 6 | Dağıtım modeli | **NuGet'e çıkarılmayacak.** Lokal kurulum ve isteğe bağlı GitHub Releases üzerinden tek dosya binary |
| 7 | AI katmanı | **Ertelendi** (daha sonra karar verilecek) |
| 8 | Ekip, süre ve bütçe | Tek geliştirici, süre kısıtı yok, açık kaynak / minimum maliyet |

## Önerilen Rust Teknoloji Yığını

- **Workspace yapısı:** `crates/nascore-catalog`, `crates/nascore-engine`, `crates/nascore-generator`, `crates/nascore-cli`
- **CLI & Sihirbaz:** `clap` (komut/bayrak ayrıştırma) + `inquire` (etkileşimli çoklu seçim sihirbazı)
- **Şablon Motoru:** `minijinja` (Jinja2 tabanlı, hızlı, deterministik; Scriban'ın Rust karşılığı)
- **Katalog & Yama:** `serde`, `serde_yaml` (veya `serde_yml`), `serde_json`
- **Snapshot Testleri:** `insta` (Verify'ın Rust karşılığı)

## Sonuçlar ve Geçiş Planı

1. Mevcut `catalog/` YAML manifest yapısı ve `docs/` dokümantasyonu dile bağımlı olmadığı için doğrudan korunur.
2. Mevcut C#/.NET 10 prototipi (20 testli çalışan spike) geçiş tamamlanana kadar referans olarak saklanır (veya `legacy-dotnet` dalına alınır).
3. `.github/workflows/ci.yml` ve `release.yml` Rust geçişi başladığında `cargo test`, `cargo clippy`, `cargo fmt --check` ve tek dosya binary build'e dönüştürülür; NuGet push adımı kaldırılır.
4. **Ön koşul:** Geliştirme ortamına `rustup` (`rustc` + `cargo`) kurulması gerekir.
