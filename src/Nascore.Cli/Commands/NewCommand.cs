using Spectre.Console;
using Spectre.Console.Cli;

namespace Nascore.Cli.Commands;

internal sealed class NewCommand : Command<NewCommand.Settings>
{
    internal sealed class Settings : CommandSettings
    {
        [CommandArgument(0, "[name]")]
        public string? Name { get; init; }
    }

    public override int Execute(CommandContext context, Settings settings, CancellationToken cancellationToken)
    {
        AnsiConsole.MarkupLine("[yellow]Nascore henüz geliştirme aşamasında (Aşama 0).[/]");
        return 0;
    }
}
