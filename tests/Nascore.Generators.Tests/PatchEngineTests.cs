using Xunit;

namespace Nascore.Generators.Tests;

public class PatchEngineTests
{
    [Fact]
    public void Apply_InsertsAboveMarker_KeepsMarker()
    {
        var result = PatchEngine.Apply("a\n// <nascore:x>\nb", "x", "one\ntwo");
        Assert.Equal("a\none\ntwo\n// <nascore:x>\nb", result);
    }

    [Fact]
    public void Apply_PreservesIndentation()
    {
        var result = PatchEngine.Apply("{\n    // <nascore:x>\n}", "x", "foo();");
        Assert.Equal("{\n    foo();\n    // <nascore:x>\n}", result);
    }

    [Fact]
    public void Apply_MultipleFeatures_AppendInOrder()
    {
        var text = PatchEngine.Apply("// <nascore:x>", "x", "first");
        text = PatchEngine.Apply(text, "x", "second");
        Assert.Equal("first\nsecond\n// <nascore:x>", text);
    }

    [Fact]
    public void Apply_MissingMarker_Throws() =>
        Assert.Throws<PatchException>(() => PatchEngine.Apply("nothing", "x", "y"));
}
