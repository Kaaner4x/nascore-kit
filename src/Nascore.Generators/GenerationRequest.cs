namespace Nascore.Generators;

public sealed record GenerationRequest(
    string ProjectName,
    string OutputDirectory,
    string Tfm,
    IReadOnlyList<string> Features);
