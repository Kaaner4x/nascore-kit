using Nascore.Catalog;
using Xunit;

namespace Nascore.Engine.Tests;

public class FeatureResolverTests
{
    private static readonly FeatureRegistry Registry = FeatureRegistry.CreateDefault();

    [Fact]
    public void Resolve_ReturnsSelectedFeatures()
    {
        var result = FeatureResolver.Resolve(["auth.jwt", "mod.healthchecks"], Registry);
        Assert.Equal(["auth.jwt", "mod.healthchecks"], result.Select(f => f.Id));
    }

    [Fact]
    public void Resolve_ConflictingFeatures_Throws() =>
        Assert.Throws<FeatureResolutionException>(() => FeatureResolver.Resolve(["auth.jwt", "auth.cookie"], Registry));

    [Fact]
    public void Resolve_UnknownFeature_Throws() =>
        Assert.Throws<FeatureResolutionException>(() => FeatureResolver.Resolve(["nope"], Registry));

    [Fact]
    public void Resolve_AddsRequiredFeaturesFirst()
    {
        var registry = new FeatureRegistry(
        [
            new FeatureDefinition("a", "A") { Requires = ["b"] },
            new FeatureDefinition("b", "B"),
        ]);

        Assert.Equal(["b", "a"], FeatureResolver.Resolve(["a"], registry).Select(f => f.Id));
    }
}
