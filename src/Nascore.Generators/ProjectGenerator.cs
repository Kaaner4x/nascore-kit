using System.Xml.Linq;
using Nascore.Catalog;
using Nascore.Engine;
using Nascore.Templates;

namespace Nascore.Generators;

/// <summary>Spike: tek proje (monolit Web API) + özellik yaması üretimi. Bellekte plan, sonra diske yazma.</summary>
public sealed class ProjectGenerator(FeatureRegistry registry)
{
    public IReadOnlyDictionary<string, string> Plan(GenerationRequest request)
    {
        ArgumentNullException.ThrowIfNull(request);

        var features = FeatureResolver.Resolve(request.Features, registry);
        var model = new Dictionary<string, object?>
        {
            ["project_name"] = request.ProjectName,
            ["tfm"] = request.Tfm,
        };

        var files = new Dictionary<string, string>(StringComparer.Ordinal)
        {
            [$"{request.ProjectName}.csproj"] = Render("base/webapi/Project.csproj.sbn", model),
            ["Program.cs"] = Render("base/webapi/Program.cs.sbn", model),
            ["appsettings.json"] = Render("base/webapi/appsettings.json.sbn", model),
        };

        foreach (var feature in features)
        {
            foreach (var file in feature.Files)
            {
                files[file.Target] = Render(file.Template, model);
            }

            foreach (var patch in feature.Patches)
            {
                files[patch.File] = PatchEngine.Apply(files[patch.File], patch.Slot, Render(patch.Template, model));
            }

            foreach (var merge in feature.JsonMerges)
            {
                files[merge.File] = JsonMerge.Merge(files[merge.File], Render(merge.Template, model));
            }
        }

        var csproj = $"{request.ProjectName}.csproj";
        files[csproj] = AddPackages(files[csproj], features.SelectMany(f => f.Packages), request.Tfm);
        return files;
    }

    public void Generate(GenerationRequest request)
    {
        var files = Plan(request);
        foreach (var (relative, content) in files)
        {
            var path = Path.Combine(request.OutputDirectory, relative);
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            File.WriteAllText(path, content);
        }
    }

    private static string Render(string templatePath, Dictionary<string, object?> model) =>
        TemplateRenderer.Render(TemplateStore.Read(templatePath), model);

    private static string AddPackages(string csproj, IEnumerable<PackageRef> packages, string tfm)
    {
        var list = packages.ToList();
        if (list.Count == 0)
        {
            return csproj;
        }

        var doc = XDocument.Parse(csproj);
        var group = new XElement("ItemGroup");
        foreach (var package in list)
        {
            if (!package.VersionsByTfm.TryGetValue(tfm, out var version))
            {
                throw new InvalidOperationException($"{package.Id} için {tfm} sürümü tanımlı değil.");
            }

            group.Add(new XElement("PackageReference", new XAttribute("Include", package.Id), new XAttribute("Version", version)));
        }

        doc.Root!.Add(group);
        return doc.ToString() + "\n";
    }
}
