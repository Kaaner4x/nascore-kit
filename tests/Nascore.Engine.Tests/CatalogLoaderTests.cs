using Nascore.Catalog;
using Xunit;

namespace Nascore.Engine.Tests;

public class CatalogLoaderTests
{
    [Fact]
    public void LoadEmbedded_LoadsAllInitialManifests()
    {
        var registry = CatalogLoader.LoadEmbedded();

        Assert.True(registry.TryGet("auth.jwt", out var jwt));
        Assert.Equal("JWT Bearer", jwt.DisplayName);
        Assert.Equal("auth", jwt.Category);
        Assert.Equal("core", jwt.Tier);
        Assert.Contains("auth.cookie", jwt.Conflicts);
        Assert.Single(jwt.Packages);
        Assert.Equal("8.0.11", jwt.Packages[0].VersionsByTfm["net8.0"]);
        Assert.Equal("10.0.0", jwt.Packages[0].VersionsByTfm["net10.0"]);
        Assert.True(jwt.Summary.ContainsKey("tr"));

        Assert.True(registry.TryGet("auth.cookie", out _));
        Assert.True(registry.TryGet("mod.healthchecks", out _));
    }

    [Fact]
    public void ParseYaml_MissingId_ThrowsCatalogLoadException()
    {
        const string yaml = "displayName: Test\n";
        Assert.Throws<CatalogLoadException>(() => CatalogLoader.ParseYaml(yaml));
    }

    [Fact]
    public void ParseYaml_MissingPatchSlot_ThrowsCatalogLoadException()
    {
        const string yaml = """
            id: test.feature
            displayName: Test Feature
            patches:
              - file: Program.cs
                template: features/test/services.sbn
            """;

        Assert.Throws<CatalogLoadException>(() => CatalogLoader.ParseYaml(yaml));
    }

    [Fact]
    public void LoadFromDirectory_LoadsYamlFiles()
    {
        var dir = Path.Combine(Path.GetTempPath(), "nascore-catalog-" + Guid.NewGuid().ToString("N"));
        try
        {
            Directory.CreateDirectory(dir);
            File.WriteAllText(Path.Combine(dir, "sample.yaml"), """
                id: mod.sample
                displayName: Sample
                category: modules
                requires: [auth.jwt]
                """);

            var registry = CatalogLoader.LoadFromDirectory(dir);
            Assert.True(registry.TryGet("mod.sample", out var sample));
            Assert.Equal(["auth.jwt"], sample.Requires);
        }
        finally
        {
            if (Directory.Exists(dir))
            {
                Directory.Delete(dir, recursive: true);
            }
        }
    }

    [Fact]
    public void Registry_DuplicateId_ThrowsCatalogLoadException() =>
        Assert.Throws<CatalogLoadException>(() =>
            new FeatureRegistry([new FeatureDefinition("dup", "A"), new FeatureDefinition("dup", "B")]));
}
