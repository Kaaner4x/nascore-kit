using System.Reflection;

namespace Nascore.Templates;

/// <summary>Gömülü şablon dosyalarını okur. Yollar her zaman / ile yazılır.</summary>
public static class TemplateStore
{
    private static readonly Assembly Asm = typeof(TemplateStore).Assembly;

    public static string Read(string path)
    {
        var name = Asm.GetManifestResourceNames()
            .FirstOrDefault(n => string.Equals(n.Replace('\\', '/'), path, StringComparison.Ordinal))
            ?? throw new FileNotFoundException($"Şablon bulunamadı: {path}");

        using var stream = Asm.GetManifestResourceStream(name)!;
        using var reader = new StreamReader(stream);
        return reader.ReadToEnd();
    }
}
