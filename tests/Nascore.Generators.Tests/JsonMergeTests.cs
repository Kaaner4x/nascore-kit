using System.Text.Json.Nodes;
using Xunit;

namespace Nascore.Generators.Tests;

public class JsonMergeTests
{
    [Fact]
    public void Merge_AddsNewSectionAndKeepsExisting()
    {
        var merged = JsonNode.Parse(JsonMerge.Merge("{\"A\":{\"x\":1}}", "{\"A\":{\"y\":2},\"B\":3}"))!;
        Assert.Equal(1, (int)merged["A"]!["x"]!);
        Assert.Equal(2, (int)merged["A"]!["y"]!);
        Assert.Equal(3, (int)merged["B"]!);
    }
}
