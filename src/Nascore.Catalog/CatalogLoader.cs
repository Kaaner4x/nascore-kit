using System.Reflection;
using YamlDotNet.Serialization;
using YamlDotNet.Serialization.NamingConventions;

namespace Nascore.Catalog;

public sealed class CatalogLoadException(string message, Exception? innerException = null)
    : Exception(message, innerException);

/// <summary>YAML özellik manifestlerini gömülü kaynaklardan veya diskten yükler.</summary>
public static class CatalogLoader
{
    private static readonly IDeserializer Deserializer = new DeserializerBuilder()
        .WithNamingConvention(CamelCaseNamingConvention.Instance)
        .Build();

    public static FeatureRegistry LoadEmbedded()
    {
        var assembly = typeof(CatalogLoader).Assembly;
        var names = assembly.GetManifestResourceNames()
            .Where(n => n.EndsWith(".yaml", StringComparison.OrdinalIgnoreCase)
                || n.EndsWith(".yml", StringComparison.OrdinalIgnoreCase))
            .OrderBy(n => n, StringComparer.Ordinal)
            .ToList();

        if (names.Count == 0)
        {
            throw new CatalogLoadException("Gömülü katalog manifesti bulunamadı.");
        }

        var features = new List<FeatureDefinition>(names.Count);
        foreach (var name in names)
        {
            using var stream = assembly.GetManifestResourceStream(name)
                ?? throw new CatalogLoadException($"Gömülü kaynak açılamadı: {name}");
            using var reader = new StreamReader(stream);
            features.Add(ParseYaml(reader.ReadToEnd(), name));
        }

        return new FeatureRegistry(features);
    }

    public static FeatureRegistry LoadFromDirectory(string directory)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(directory);
        if (!Directory.Exists(directory))
        {
            throw new DirectoryNotFoundException($"Katalog dizini bulunamadı: {directory}");
        }

        var files = Directory.EnumerateFiles(directory, "*.*", SearchOption.AllDirectories)
            .Where(p => p.EndsWith(".yaml", StringComparison.OrdinalIgnoreCase)
                || p.EndsWith(".yml", StringComparison.OrdinalIgnoreCase))
            .OrderBy(p => p, StringComparer.Ordinal)
            .ToList();

        var features = new List<FeatureDefinition>(files.Count);
        foreach (var file in files)
        {
            features.Add(ParseYaml(File.ReadAllText(file), file));
        }

        return new FeatureRegistry(features);
    }

    public static FeatureDefinition ParseYaml(string yaml, string source = "<memory>")
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(yaml);

        FeatureManifestDto dto;
        try
        {
            dto = Deserializer.Deserialize<FeatureManifestDto>(yaml)
                ?? throw new CatalogLoadException($"Boş manifest: {source}");
        }
        catch (CatalogLoadException)
        {
            throw;
        }
        catch (Exception ex)
        {
            throw new CatalogLoadException($"Manifest ayrıştırılamadı ({source}): {ex.Message}", ex);
        }

        if (string.IsNullOrWhiteSpace(dto.Id))
        {
            throw new CatalogLoadException($"Manifest 'id' alanı zorunlu: {source}");
        }

        if (string.IsNullOrWhiteSpace(dto.DisplayName))
        {
            throw new CatalogLoadException($"Manifest 'displayName' alanı zorunlu ({dto.Id}): {source}");
        }

        return new FeatureDefinition(dto.Id, dto.DisplayName)
        {
            Category = dto.Category ?? string.Empty,
            Tier = string.IsNullOrWhiteSpace(dto.Tier) ? "common" : dto.Tier,
            LastReviewed = dto.LastReviewed,
            Summary = dto.Summary ?? new Dictionary<string, string>(),
            WhenToUse = ToReadOnlyMap(dto.WhenToUse),
            Pros = ToReadOnlyMap(dto.Pros),
            Cons = ToReadOnlyMap(dto.Cons),
            Requires = dto.Requires ?? [],
            Conflicts = dto.Conflicts ?? [],
            Suggests = dto.Suggests ?? [],
            Alternatives = dto.Alternatives ?? [],
            Packages = (dto.Packages ?? [])
                .Select(p =>
                {
                    if (string.IsNullOrWhiteSpace(p.Id))
                    {
                        throw new CatalogLoadException($"Paket 'id' alanı zorunlu ({dto.Id}): {source}");
                    }

                    return new PackageRef(
                        p.Id,
                        p.VersionsByTfm ?? new Dictionary<string, string>());
                })
                .ToList(),
            Files = (dto.Files ?? [])
                .Select(f => new FileTemplate(
                    Required(f.Template, "files.template", dto.Id, source),
                    Required(f.Target, "files.target", dto.Id, source)))
                .ToList(),
            Patches = (dto.Patches ?? [])
                .Select(p => new PatchTemplate(
                    Required(p.File, "patches.file", dto.Id, source),
                    Required(p.Slot, "patches.slot", dto.Id, source),
                    Required(p.Template, "patches.template", dto.Id, source)))
                .ToList(),
            JsonMerges = (dto.JsonMerges ?? [])
                .Select(j => new JsonMergeTemplate(
                    Required(j.File, "jsonMerges.file", dto.Id, source),
                    Required(j.Template, "jsonMerges.template", dto.Id, source)))
                .ToList(),
        };
    }

    private static string Required(string? value, string field, string featureId, string source) =>
        string.IsNullOrWhiteSpace(value)
            ? throw new CatalogLoadException($"Manifest '{field}' alanı zorunlu ({featureId}): {source}")
            : value;

    private static Dictionary<string, IReadOnlyList<string>> ToReadOnlyMap(
        Dictionary<string, List<string>>? source)
    {
        var result = new Dictionary<string, IReadOnlyList<string>>(StringComparer.Ordinal);
        if (source is null)
        {
            return result;
        }

        foreach (var (key, value) in source)
        {
            result[key] = value ?? [];
        }

        return result;
    }

    private sealed class FeatureManifestDto
    {
        public string? Id { get; set; }
        public string? Category { get; set; }
        public string? DisplayName { get; set; }
        public string? Tier { get; set; }
        public string? LastReviewed { get; set; }
        public Dictionary<string, string>? Summary { get; set; }
        public Dictionary<string, List<string>>? WhenToUse { get; set; }
        public Dictionary<string, List<string>>? Pros { get; set; }
        public Dictionary<string, List<string>>? Cons { get; set; }
        public List<string>? Requires { get; set; }
        public List<string>? Conflicts { get; set; }
        public List<string>? Suggests { get; set; }
        public List<string>? Alternatives { get; set; }
        public List<PackageRefDto>? Packages { get; set; }
        public List<FileTemplateDto>? Files { get; set; }
        public List<PatchTemplateDto>? Patches { get; set; }
        public List<JsonMergeTemplateDto>? JsonMerges { get; set; }
    }

    private sealed class PackageRefDto
    {
        public string? Id { get; set; }
        public Dictionary<string, string>? VersionsByTfm { get; set; }
    }

    private sealed class FileTemplateDto
    {
        public string? Template { get; set; }
        public string? Target { get; set; }
    }

    private sealed class PatchTemplateDto
    {
        public string? File { get; set; }
        public string? Slot { get; set; }
        public string? Template { get; set; }
    }

    private sealed class JsonMergeTemplateDto
    {
        public string? File { get; set; }
        public string? Template { get; set; }
    }
}
