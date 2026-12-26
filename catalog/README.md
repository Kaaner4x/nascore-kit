# Katalog

Blueprint ve özellik manifestleri burada tutulur:
- Blueprint manifestleri: `catalog/blueprints/<blueprint>.yaml` (`kind: blueprint`)
- Özellik manifestleri: `catalog/<eksen>/<özellik>.yaml` (`kind: feature`)

Bu dosyalar derleme sırasında `nascore-catalog` içine gömülü kaynak (`include_dir`) olarak alınır ve `Catalog::load_default()` / `CatalogLoader::load_embedded_catalog()` tarafından yüklenir. Dış bir dizinden yüklemek için `CatalogLoader::load_catalog_from_directory(path)` kullanılabilir.

## Mevcut Blueprint'ler
- `blueprints/dotnet.webapi.yaml` (`dotnet` stack — ASP.NET Core Web API)
- `blueprints/node.api.yaml` (`node` stack — Node.js ESM HTTP API)

## Mevcut Özellikler
- `auth/auth.jwt.yaml` (`dotnet.webapi`)
- `auth/auth.cookie.yaml` (`dotnet.webapi`)
- `modules/mod.healthchecks.yaml` (`dotnet.webapi`)
- `modules/mod.docker.yaml` (`universal` — tüm blueprint'ler)

Şema ayrıntıları: `docs/bilgi_katalogu.md` bölüm 21.
