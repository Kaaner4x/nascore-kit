# Katalog

Özellik manifestleri burada tutulur (`catalog/<eksen>/<özellik>.yaml`).

Bu dosyalar derleme sırasında `Nascore.Catalog` içine gömülü kaynak (`EmbeddedResource`) olarak alınır ve `CatalogLoader.LoadEmbedded()` tarafından yüklenir. Dış bir dizinden yüklemek için `CatalogLoader.LoadFromDirectory(path)` kullanılabilir.

## Mevcut manifestler
- `auth/auth.jwt.yaml`
- `auth/auth.cookie.yaml`
- `modules/mod.healthchecks.yaml`

Şema ayrıntıları: `docs/bilgi_katalogu.md` bölüm 21.
