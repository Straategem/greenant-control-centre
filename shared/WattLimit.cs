namespace GreenAnt;

/// Processor watt limits for the laptop's four modes: Office, Balance, Turbo, Custom. Shared by the app and the service, which checks them again itself.
/// The highest value is the maker's own limit for that mode, because each mode's fans are set up for it. So a limit can only ever lower the heat.
static class WattLimit
{
    public const int Min = 20, CustomOwn = 75;
    public static readonly int[] Max = [45, 75, 160, 75];
    /// What the laptop ends up with. 0 means the mode's own limit, with nothing added.
    public static int Effective(int mode, int watts) => watts <= 0 || watts >= Max[mode] ? mode == 3 ? CustomOwn : 0 : Math.Max(watts, Min);
}
