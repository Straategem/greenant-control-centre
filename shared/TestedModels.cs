namespace GreenAnt;

/// Laptops someone has tested for fan, watt and charge control. Add a model after checking its table layout and restore on real hardware.
static class TestedModels
{
    static readonly (string Maker, string Model)[] All = [("AFTERSHOCK PC", "Rift 16X")];
    public static bool Has(string? maker, string? model) => All.Contains((maker ?? "", model ?? ""));
}
