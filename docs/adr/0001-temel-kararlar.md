# ADR-0001: Temel Proje Kararları

- **Tarih:** 2026-12-14
- **Durum:** Kabul edildi (şablon motoru ayrıntısı açık)

| # | Konu | Karar |
|---|---|---|
| 1 | Şablon motoru | **Hibrit** (ayrıntı aşağıda) |
| 2 | Hedef .NET sürümleri | **8 (LTS) ve 10 (LTS)**, kullanıcı seçer |
| 3 | Desteklenecek mimariler | **Hepsi:** Monolit, N-Tier, Clean, Onion, Hexagonal, Vertical Slice, Modüler Monolit (Mikroservis dahil edilmesi ayrıca netleştirilecek) |
| 4 | Onion / Clean | **Ayrı şablonlar** (klasör ve arayüz yerleşimi farklı) |
| 5 | Lisans | **MIT**, katalog topluluğa açık |
| 6 | Çözüm formatı | **`.sln` varsayılan, `.slnx` opsiyonel** |

## Açık nokta: "Hibrit" şablon motoru

Hibrit seçimi şu şekilde yorumlandı (onay bekliyor):

- **Scriban:** Birleştirilebilir özellik şablonları, dosya adı/içerik üretimi ve patch işaretçileri için ana motor.
- **`dotnet` CLI / `dotnet new`:** Çözüm ve proje oluşturma (`dotnet new sln/classlib/webapi`), paket ekleme (`dotnet add package`), proje referansı. Resmî şablonların güncel kalması için.

Spike aşamasında bu ayrım doğrulanacak.

## Sonuçlar
- Kapsam geniş olduğundan mimariler aşamalı teslim edilir; ilk teslimat Monolit, N-Tier, Clean, Onion. Diğerleri aynı katalog yapısıyla eklenir.
- İki .NET sürümü için paket sürüm tablosu ve CI matrisi TFM bazında ayrılır.
