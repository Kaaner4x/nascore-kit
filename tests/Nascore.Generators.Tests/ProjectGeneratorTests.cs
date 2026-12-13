using System.Diagnostics;
using Nascore.Catalog;
using Nascore.Engine;
using Xunit;

namespace Nascore.Generators.Tests;

public class ProjectGeneratorTests
{
    private static readonly ProjectGenerator Generator = new(FeatureRegistry.CreateDefault());

    private static GenerationRequest Request(string tfm, params string[] features) =>
        new("Shop", Path.Combine(Path.GetTempPath(), "nascore-" + Guid.NewGuid().ToString("N")), tfm, features);

    [Fact]
    public void Plan_JwtAndHealthChecks_ComposesProgramCs()
    {
        var files = Generator.Plan(Request("net10.0", "auth.jwt", "mod.healthchecks"));
        var program = files["Program.cs"];

        Assert.Contains("using Shop.Auth;", program, StringComparison.Ordinal);
        Assert.Contains("AddJwtBearer", program, StringComparison.Ordinal);
        Assert.Contains("AddHealthChecks", program, StringComparison.Ordinal);
        Assert.Contains("MapHealthChecks", program, StringComparison.Ordinal);
        Assert.Contains("app.UseAuthentication();", program, StringComparison.Ordinal);
        Assert.Contains("<nascore:services>", program, StringComparison.Ordinal);
        Assert.Contains("Shop çalışıyor", program, StringComparison.Ordinal);
    }

    [Fact]
    public void Plan_Jwt_AddsPackageAndSettings()
    {
        var files = Generator.Plan(Request("net8.0", "auth.jwt"));

        Assert.Contains("Microsoft.AspNetCore.Authentication.JwtBearer", files["Shop.csproj"], StringComparison.Ordinal);
        Assert.Contains("Version=\"8.0.11\"", files["Shop.csproj"], StringComparison.Ordinal);
        Assert.Contains("\"Jwt\"", files["appsettings.json"], StringComparison.Ordinal);
        Assert.Contains("\"Logging\"", files["appsettings.json"], StringComparison.Ordinal);
        Assert.Contains("Auth/JwtOptions.cs", files.Keys);
    }

    [Fact]
    public void Plan_ConflictingAuth_Throws() =>
        Assert.Throws<FeatureResolutionException>(() => Generator.Plan(Request("net10.0", "auth.jwt", "auth.cookie")));

    /// <summary>Üretilen projeyi gerçekten derler. Ağ ve zaman gerektirir: NASCORE_BUILD_TESTS=1 ile açılır.</summary>
    [Theory]
    [InlineData("net10.0", "auth.jwt", "mod.healthchecks")]
    [InlineData("net10.0", "auth.cookie", "mod.healthchecks")]
    [InlineData("net8.0", "auth.jwt")]
    public void Generate_ProducesBuildableProject(string tfm, params string[] features)
    {
        if (Environment.GetEnvironmentVariable("NASCORE_BUILD_TESTS") != "1")
        {
            return;
        }

        var request = Request(tfm, features);
        try
        {
            Generator.Generate(request);
            var psi = new ProcessStartInfo("dotnet", "build --nologo -warnaserror")
            {
                WorkingDirectory = request.OutputDirectory,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
            };
            using var process = Process.Start(psi)!;
            var output = process.StandardOutput.ReadToEnd() + process.StandardError.ReadToEnd();
            process.WaitForExit();
            Assert.True(process.ExitCode == 0, output);
        }
        finally
        {
            if (Directory.Exists(request.OutputDirectory))
            {
                Directory.Delete(request.OutputDirectory, recursive: true);
            }
        }
    }
}
