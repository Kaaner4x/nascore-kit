using Scriban;
using Scriban.Runtime;

namespace Nascore.Generators;

public static class TemplateRenderer
{
    public static string Render(string template, IReadOnlyDictionary<string, object?> model)
    {
        ArgumentNullException.ThrowIfNull(model);

        var parsed = Template.Parse(template);
        if (parsed.HasErrors)
        {
            throw new InvalidOperationException("Şablon hatası: " + string.Join("; ", parsed.Messages));
        }

        var script = new ScriptObject();
        foreach (var (key, value) in model)
        {
            script[key] = value;
        }

        var context = new TemplateContext();
        context.PushGlobal(script);
        return parsed.Render(context);
    }
}
