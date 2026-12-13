# ADR-0002: Spike Sonuçları (Scriban + İşaretçi Yaması)

- **Durum:** Doğrulandı

## Denenen
Monolit Web API iskeleti; `auth.jwt`, `auth.cookie`, `mod.healthchecks` özellikleri Scriban şablonları + işaretçi (`// <nascore:slot>`) yamaları ile birleştirildi. Paketler tfm'e göre csproj'a eklendi, `appsettings.json` JSON-merge ile birleştirildi.

## Sonuç
- Üretilen 3 kombinasyon (net10 JWT+Health, net10 Cookie+Health, net8 JWT) `dotnet build -warnaserror` ile derlendi.
- Özellik çakışması (`auth.jwt` + `auth.cookie`) ve bağımlılık sıralaması `FeatureResolver` ile test edildi.
- Plan (bellekte) / yazma ayrımı çalışıyor; `--dry-run` buna dayanacak.

## Dersler
- **Gömülü kaynak tuzağı:** `Program.cs.sbn` gibi dosya adlarındaki `.cs` MSBuild'de Çekçe kültür kodu sanılıyor. `EmbeddedResource` için `WithCulture="false"` şart.
- Paket sürümleri tfm başına tutulmalı (`PackageRef.VersionsByTfm`); doğrulama CI'da.
- İşaretçiler üretilen kodda kalıyor; `nascore add` için gerekli, ama istenirse `--clean-markers` ile temizlenebilir (açık karar).

## Sonraki adımlar
1. Katalogu koddan YAML manifestlere taşı (`catalog/`).
2. Çok projeli mimari (N-Tier): proje referansları, katman başına yama hedefleri.
3. EF Core / Dapper ekseni ve DB sağlayıcı seçimi.
4. Spectre.Console sihirbazını motora bağla (`nascore new`).
