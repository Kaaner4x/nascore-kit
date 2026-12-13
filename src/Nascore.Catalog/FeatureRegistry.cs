using System.Collections.ObjectModel;

namespace Nascore.Catalog;

/// <summary>Özellik kataloğu. Spike aşamasında kod içinde; sonra YAML manifestlerden yüklenecek.</summary>
public sealed class FeatureRegistry
{
    private readonly Dictionary<string, FeatureDefinition> _features;

    public FeatureRegistry(IEnumerable<FeatureDefinition> features) =>
        _features = features.ToDictionary(f => f.Id, StringComparer.Ordinal);

    public IReadOnlyDictionary<string, FeatureDefinition> All => new ReadOnlyDictionary<string, FeatureDefinition>(_features);

    public bool TryGet(string id, out FeatureDefinition feature) => _features.TryGetValue(id, out feature!);

    public static FeatureRegistry CreateDefault()
    {
        const string jwtPackage = "Microsoft.AspNetCore.Authentication.JwtBearer";
        var jwtVersions = new Dictionary<string, string>
        {
            ["net8.0"] = "8.0.11",
            ["net10.0"] = "10.0.0",
        };

        return new FeatureRegistry(
        [
            new FeatureDefinition("auth.jwt", "JWT Bearer")
            {
                Conflicts = ["auth.cookie"],
                Packages = [new PackageRef(jwtPackage, jwtVersions)],
                Files = [new FileTemplate("features/auth.jwt/JwtOptions.cs.sbn", "Auth/JwtOptions.cs")],
                Patches =
                [
                    new PatchTemplate("Program.cs", "usings", "features/auth.jwt/usings.sbn"),
                    new PatchTemplate("Program.cs", "services", "features/auth.jwt/services.sbn"),
                    new PatchTemplate("Program.cs", "middleware", "features/auth.jwt/middleware.sbn"),
                ],
                JsonMerges = [new JsonMergeTemplate("appsettings.json", "features/auth.jwt/appsettings.json.sbn")],
            },
            new FeatureDefinition("auth.cookie", "Cookie Authentication")
            {
                Conflicts = ["auth.jwt"],
                Patches =
                [
                    new PatchTemplate("Program.cs", "usings", "features/auth.cookie/usings.sbn"),
                    new PatchTemplate("Program.cs", "services", "features/auth.cookie/services.sbn"),
                    new PatchTemplate("Program.cs", "middleware", "features/auth.cookie/middleware.sbn"),
                ],
            },
            new FeatureDefinition("mod.healthchecks", "Health Checks")
            {
                Patches =
                [
                    new PatchTemplate("Program.cs", "services", "features/mod.healthchecks/services.sbn"),
                    new PatchTemplate("Program.cs", "endpoints", "features/mod.healthchecks/endpoints.sbn"),
                ],
            },
        ]);
    }
}
