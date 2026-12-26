# Nascore

Technology-agnostic, composable, deterministic project scaffolding CLI written in **Rust**.

> Durum: Teknoloji-bağımsız **Blueprint Mimarisi** hazır (`dotnet.webapi`, `node.api` ve evrensel özellikler). Önceki C#/.NET 10 prototipi `legacy-dotnet` dalında arşivlenmiştir.

## Dokümanlar
- [Proje dokümanı](docs/nascore_proje_dok_man.md)
- [Geliştirme taslağı](docs/gelistirme_taslagi.md)
- [Bilgi kataloğu](docs/bilgi_katalogu.md)
- [Mimari kararlar (ADR)](docs/adr/)

## Yapı
```
crates/
  nascore-catalog/    Blueprint ve özellik YAML manifest yükleyici ve kayıt defteri
  nascore-engine/     Blueprint seçenek doğrulama, uyumluluk ve bağımlılık/çakışma çözümleyici
  nascore-generator/  MiniJinja şablon, işaretçi yama, JSON merge ve çoklu ekosistem paket enjektörü
  nascore-cli/        Etkileşimli ve bayrak tabanlı İngilizce CLI (`nascore`)
catalog/              Blueprint (`blueprints/`) ve özellik manifestleri (YAML)
templates/            Gömülü blueprint (`blueprints/`) ve özellik (`features/`) şablonları
docs/                 Dokümantasyon ve ADR'ler
```

## Hızlı Kullanım
```bash
# Blueprint ve özellik kataloğunu listele
cargo run -p nascore-cli -- list

# Sadece belirli bir blueprint ile uyumlu özellikleri listele
cargo run -p nascore-cli -- list --blueprint dotnet.webapi

# Bir blueprint veya özelliği açıkla
cargo run -p nascore-cli -- explain dotnet.webapi
cargo run -p nascore-cli -- explain auth.jwt

# Ortam kontrolleri
cargo run -p nascore-cli -- doctor

# Yeni proje oluştur (etkileşimli)
cargo run -p nascore-cli -- new

# .NET Web API oluştur (etkileşimsiz + önizleme)
cargo run -p nascore-cli -- new Shop --blueprint dotnet.webapi --opt tfm=net10.0 --features auth.jwt,mod.healthchecks,mod.docker --dry-run --yes

# Node.js API oluştur (etkileşimsiz + önizleme)
cargo run -p nascore-cli -- new Billing --blueprint node.api --opt port=4000 --features mod.docker --dry-run --yes
```

## Geliştirme
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
```

Lisans: MIT
