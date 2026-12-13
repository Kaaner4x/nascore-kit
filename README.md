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

## Obsidian ile kullanım
Repo kökü aynı zamanda bir Obsidian vault'udur (`.obsidian/` ayarları repoda).
1. Obsidian → "Open folder as vault" → bu klasörü seçin.
2. Settings → Community plugins → "Turn on community plugins" (Restricted mode'u kapatın).
3. Eklenti dosyaları yoksa `scripts/install-obsidian-git.ps1` çalıştırın, sonra Obsidian'ı yeniden başlatıp "Git" eklentisini etkinleştirin.

Varsayılan: 10 dakikada bir otomatik commit ve pull; otomatik push kapalı (her push CI çalıştırır). Push için komut paleti → "Git: Push".

## Geliştirme
```
dotnet build
dotnet test
```

Lisans: MIT
