using System.Collections.ObjectModel;

namespace Nascore.Catalog;

/// <summary>Özellik kataloğu. Varsayılan olarak <c>catalog/</c> altındaki gömülü YAML manifestlerden yüklenir.</summary>
public sealed class FeatureRegistry
{
    private readonly Dictionary<string, FeatureDefinition> _features;

    public FeatureRegistry(IEnumerable<FeatureDefinition> features)
    {
        ArgumentNullException.ThrowIfNull(features);

        _features = new Dictionary<string, FeatureDefinition>(StringComparer.Ordinal);
        foreach (var feature in features)
        {
            if (!_features.TryAdd(feature.Id, feature))
            {
                throw new CatalogLoadException($"Yinelenen özellik kimliği: {feature.Id}");
            }
        }
    }

    public IReadOnlyDictionary<string, FeatureDefinition> All => new ReadOnlyDictionary<string, FeatureDefinition>(_features);

    public bool TryGet(string id, out FeatureDefinition feature) => _features.TryGetValue(id, out feature!);

    public static FeatureRegistry CreateDefault() => CatalogLoader.LoadEmbedded();
}
