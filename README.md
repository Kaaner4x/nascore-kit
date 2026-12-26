# Nascore

Composable, deterministic project scaffolding CLI written in **Rust**.

> Durum: Aşama 0 (Rust çekirdek ve temel CLI hazır). Önceki C#/.NET 10 prototipi `legacy-dotnet` dalında arşivlenmiştir.

## Dokümanlar
- [Proje dokümanı](docs/nascore_proje_dok_man.md)
- [Geliştirme taslağı](docs/gelistirme_taslagi.md)
- [Bilgi kataloğu](docs/bilgi_katalogu.md)
- [Mimari kararlar (ADR)](docs/adr/)

## Yapı
```
crates/
  nascore-catalog/    YAML özellik manifest yükleyici ve kayıt defteri
  nascore-engine/     Bağımlılık ve çakışma çözümleyici (feature graph)
  nascore-generator/  MiniJinja şablon, işaretçi yama ve JSON merge motoru
  nascore-cli/        Etkileşimli ve bayrak tabanlı İngilizce CLI (`nascore`)
catalog/              Özellik manifestleri (YAML)
templates/            Gömülü şablon dosyaları
docs/                 Dokümantasyon ve ADR'ler
```

## Hızlı Kullanım
```bash
# Özellik kataloğunu listele
cargo run -p nascore-cli -- list

# Bir özelliği açıkla
cargo run -p nascore-cli -- explain auth.jwt

# Ortam kontrolleri
cargo run -p nascore-cli -- doctor

# Yeni proje oluştur (etkileşimli)
cargo run -p nascore-cli -- new

# Yeni proje oluştur (etkileşimsiz + önizleme)
cargo run -p nascore-cli -- new Shop --tfm net10.0 --features auth.jwt,mod.healthchecks --dry-run --yes
```

## Geliştirme
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Lisans: MIT
