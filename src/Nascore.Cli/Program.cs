using Nascore.Cli.Commands;
using Spectre.Console.Cli;

var app = new CommandApp();
app.Configure(config =>
{
    config.SetApplicationName("nascore");
    config.AddCommand<NewCommand>("new").WithDescription("Yeni bir proje iskeleti oluşturur.");
});

return await app.RunAsync(args);
