namespace Nascore.Catalog;

/// <summary>Bir NuGet paketi; sürüm hedef framework'e göre seçilir.</summary>
public sealed record PackageRef(string Id, IReadOnlyDictionary<string, string> VersionsByTfm);

/// <summary>Üretilecek bir dosya (şablon yolu → proje içi hedef yol).</summary>
public sealed record FileTemplate(string Template, string Target);

/// <summary>Var olan bir dosyadaki işaretçiye eklenecek parça.</summary>
public sealed record PatchTemplate(string File, string Slot, string Template);

/// <summary>JSON dosyasına birleştirilecek parça.</summary>
public sealed record JsonMergeTemplate(string File, string Template);

public sealed record FeatureDefinition(string Id, string DisplayName)
{
    public string Category { get; init; } = string.Empty;
    public string Tier { get; init; } = "common";
    public string? LastReviewed { get; init; }
    public IReadOnlyDictionary<string, string> Summary { get; init; } = new Dictionary<string, string>();
    public IReadOnlyDictionary<string, IReadOnlyList<string>> WhenToUse { get; init; } = new Dictionary<string, IReadOnlyList<string>>();
    public IReadOnlyDictionary<string, IReadOnlyList<string>> Pros { get; init; } = new Dictionary<string, IReadOnlyList<string>>();
    public IReadOnlyDictionary<string, IReadOnlyList<string>> Cons { get; init; } = new Dictionary<string, IReadOnlyList<string>>();
    public IReadOnlyList<string> Requires { get; init; } = [];
    public IReadOnlyList<string> Conflicts { get; init; } = [];
    public IReadOnlyList<string> Suggests { get; init; } = [];
    public IReadOnlyList<string> Alternatives { get; init; } = [];
    public IReadOnlyList<PackageRef> Packages { get; init; } = [];
    public IReadOnlyList<FileTemplate> Files { get; init; } = [];
    public IReadOnlyList<PatchTemplate> Patches { get; init; } = [];
    public IReadOnlyList<JsonMergeTemplate> JsonMerges { get; init; } = [];
}
