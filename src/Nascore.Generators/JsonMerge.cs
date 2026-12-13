using System.Text.Json;
using System.Text.Json.Nodes;

namespace Nascore.Generators;

public static class JsonMerge
{
    private static readonly JsonSerializerOptions Pretty = new() { WriteIndented = true };

    public static string Merge(string baseJson, string overlayJson)
    {
        var target = JsonNode.Parse(baseJson)!.AsObject();
        var overlay = JsonNode.Parse(overlayJson)!.AsObject();
        MergeInto(target, overlay);
        return target.ToJsonString(Pretty) + "\n";
    }

    private static void MergeInto(JsonObject target, JsonObject overlay)
    {
        foreach (var (key, value) in overlay.ToList())
        {
            if (value is JsonObject child && target[key] is JsonObject existing)
            {
                MergeInto(existing, child);
            }
            else
            {
                overlay.Remove(key);
                target[key] = value;
            }
        }
    }
}
