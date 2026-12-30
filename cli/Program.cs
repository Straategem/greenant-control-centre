using GreenAnt;

// GreenAnt on the command line, for Windows, macOS and Linux.
if (args is not (["scan"] or ["scan", "--check-updates"]))
{
    Console.WriteLine("""
        GreenAnt 0.2.0-beta

          greenant scan                   Look over this computer: devices, drivers and lights
          greenant scan --check-updates   Also ask Windows Update for newer drivers (Windows only)

        Nothing is changed or sent anywhere. With --check-updates, Windows itself contacts Microsoft.
        """);
    return args.Length == 0 || args[0] is "help" or "--help" or "-h" ? 0 : 1;
}
Console.OutputEncoding = System.Text.Encoding.UTF8; bool ask = args.Length == 2; Console.Error.WriteLine("Looking over this computer. This can take a minute.");
var pc = Scanner.Read(); var offers = DriverSearch.Ask(ask);
if (ask && offers == null) Console.Error.WriteLine(OperatingSystem.IsWindows() ? "Windows Update didn't answer." : "Checking for driver updates only works on Windows.");
Console.Write(Report.Text(pc, Advice.For(pc, offers, DateOnly.FromDateTime(DateTime.Today)))); return 0;
