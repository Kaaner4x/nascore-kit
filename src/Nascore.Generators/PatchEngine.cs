using System.Globalization;

namespace Nascore.Generators;

public sealed class PatchException(string message) : Exception(message);

/// <summary>
/// İşaretçi tabanlı enjeksiyon: <c>// &lt;nascore:slot&gt;</c> satırının hemen üstüne içerik ekler.
/// İşaretçi korunur, böylece sonraki özellikler (veya <c>nascore add</c>) aynı yere ekleyebilir.
/// </summary>
public static class PatchEngine
{
    public static string Apply(string text, string slot, string content)
    {
        ArgumentNullException.ThrowIfNull(text);
        ArgumentNullException.ThrowIfNull(content);

        var marker = string.Create(CultureInfo.InvariantCulture, $"<nascore:{slot}>");
        var lines = text.Replace("\r\n", "\n", StringComparison.Ordinal).Split('\n').ToList();
        var index = lines.FindIndex(l => l.Contains(marker, StringComparison.Ordinal));
        if (index < 0)
        {
            throw new PatchException($"İşaretçi bulunamadı: {marker}");
        }

        var line = lines[index];
        var indent = line[..(line.Length - line.TrimStart().Length)];
        var inserted = content.Replace("\r\n", "\n", StringComparison.Ordinal)
            .TrimEnd('\n')
            .Split('\n')
            .Select(l => l.Length == 0 ? l : indent + l);

        lines.InsertRange(index, inserted);
        return string.Join('\n', lines);
    }
}
