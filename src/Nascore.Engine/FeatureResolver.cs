using Nascore.Catalog;

namespace Nascore.Engine;

public sealed class FeatureResolutionException(string message) : Exception(message);

/// <summary>Seçilen özellikleri doğrular, bağımlılıkları ekler ve sıralar (bağımlılıklar önce).</summary>
public static class FeatureResolver
{
    public static IReadOnlyList<FeatureDefinition> Resolve(IEnumerable<string> selected, FeatureRegistry registry)
    {
        ArgumentNullException.ThrowIfNull(selected);
        ArgumentNullException.ThrowIfNull(registry);

        var ordered = new List<FeatureDefinition>();
        var visiting = new HashSet<string>(StringComparer.Ordinal);

        void Visit(string id)
        {
            if (ordered.Any(f => f.Id == id))
            {
                return;
            }

            if (!visiting.Add(id))
            {
                throw new FeatureResolutionException($"Döngüsel bağımlılık: {id}");
            }

            if (!registry.TryGet(id, out var feature))
            {
                throw new FeatureResolutionException($"Bilinmeyen özellik: {id}");
            }

            foreach (var required in feature.Requires)
            {
                Visit(required);
            }

            visiting.Remove(id);
            ordered.Add(feature);
        }

        foreach (var id in selected.Distinct(StringComparer.Ordinal))
        {
            Visit(id);
        }

        foreach (var feature in ordered)
        {
            var clash = feature.Conflicts.FirstOrDefault(c => ordered.Any(o => o.Id == c));
            if (clash is not null)
            {
                throw new FeatureResolutionException($"'{feature.Id}' ile '{clash}' birlikte kullanılamaz.");
            }
        }

        return ordered;
    }
}
