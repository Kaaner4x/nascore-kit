# Nascore

**.N**et **A**rchitecture **S**caffolding **Core**: ASP.NET Core projeleri için etkileşimli mimari iskelet aracı.

> Durum: Aşama 0 (temel altyapı). Henüz kullanıma hazır değil.

## Dokümanlar
- [Proje dokümanı](docs/nascore_proje_dok_man.md)
- [Geliştirme taslağı](docs/gelistirme_taslagi.md)
- [Bilgi kataloğu](docs/bilgi_katalogu.md)
- [Mimari kararlar (ADR)](docs/adr/)

## Yapı
```
src/    Nascore.Cli, Engine, Catalog, Templates, Generators, Shared
tests/  Nascore.Engine.Tests
catalog/ Özellik manifestleri (YAML)
docs/   Dokümantasyon
```

## Geliştirme
```
dotnet build
dotnet test
```

Lisans: MIT
