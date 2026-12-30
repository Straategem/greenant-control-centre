using System.Management;
namespace GreenAnt;

/// Talks to the fan controller in Uniwill-built laptops through the firmware's own Windows interface.
/// It can write to three places only: the 96-byte fan curve table, the few settings that make up the laptop's own
/// four modes, and the battery care setting, using only the values the maker uses or a lower processor
/// watt limit. The laptop's firmware runs the curve by itself, so the fans still
/// respond to heat if GreenAnt or Windows stops.
sealed class FanController : IFans
{
    const int Table = 0x0F00, Size = 96, Zones = 16;
    readonly ManagementObject _wmi; readonly ManagementBaseObject _ask; // kept, because looking it up each time is slow

    FanController(ManagementObject wmi) { _wmi = wmi; _ask = wmi.GetMethodParameters("GetSetULong"); }

    /// Later: the controller may simply not be ready yet. The maker's own service sets it up some time after Windows starts.
    public static IFans? Open(out string why, out bool later)
    {
        later = false;
        why = "This laptop model hasn't been tested with GreenAnt fan control yet.";
        using (var s = new ManagementObjectSearcher("SELECT Manufacturer,Product FROM Win32_BaseBoard"))
        using (var r = s.Get())
            if (!r.Cast<ManagementObject>().Any(b => TestedModels.Has((b["Manufacturer"] as string)?.Trim(), (b["Product"] as string)?.Trim()))) return null;
        later = true;
        using var q = new ManagementObjectSearcher(@"root\wmi", "SELECT * FROM AcpiTest_MULong");
        using var found = q.Get();
        if (found.Cast<ManagementObject>().FirstOrDefault() is not { } o) { why = "The laptop's fan interface wasn't found."; return null; }
        var c = new FanController(o);
        // 0x078E bit 6: supports curve tables. 0x07C6 bit 2: the table is in use.
        bool ok = false;
        try { ok = (c.Read(0x078E) & 0x40) != 0 && (c.Read(0x07C6) & 0x04) != 0 && LooksValid(c.ReadTable()); } finally { if (!ok) c.Dispose(); }
        if (ok) { why = ""; return c; }
        why = "The fan controller isn't ready yet, so it was left alone. GreenAnt keeps checking."; return null;
    }

    public (int CpuTemp, int GpuTemp, int Rpm1, int Rpm2, int Pct1, int Pct2) Live() =>
        (Read(0x043E), Read(0x044F), Rpm(Pair(0x0464)), Rpm(Pair(0x046C)), (Pair(0x075B) & 0xFF) / 2, (Pair(0x075B) >> 8) / 2);
    static int Rpm(int pair) => (pair & 0xFF) << 8 | pair >> 8; // the controller keeps the high byte first

    public byte[] ReadTable() { var t = new byte[Size]; for (int i = 0; i < Size; i += 2) { int p = Pair(Table + i); t[i] = (byte)p; t[i + 1] = (byte)(p >> 8); } return t; }

    /// Writes only what differs, reads it back, and reports whether it all arrived.
    public bool WriteTable(byte[] t, byte[]? known = null, Func<bool>? cancel = null)
    {
        if (!LooksValid(t)) return false;
        for (int attempt = 0; attempt < 3; attempt++)
        {
            var now = attempt == 0 && known != null ? known : ReadTable(); if (now.AsSpan().SequenceEqual(t)) return true;
            // Speeds first when they rise, so a hot laptop is never slowed part-way through.
            foreach (int i in Enumerable.Range(0, Size).Where(i => now[i] != t[i]).OrderBy(i => IsSpeed(i) && t[i] > now[i] ? 0 : IsSpeed(i) ? 2 : 1)) { if (cancel?.Invoke() == true) return false; Write(Table + i, t[i]); }
        }
        return ReadTable().AsSpan().SequenceEqual(t);
    }
    static bool IsSpeed(int i) => i / Zones is 2 or 5;

    /// Layout per fan: 16 "move up above" temperatures, 16 "move down below" temperatures, 16 speeds (0-200).
    public static byte[] Build(int[] cpu, int[] gpu)
    {
        var t = new byte[Size]; Half(0, cpu); Half(48, gpu); return t;
        void Half(int at, int[] c)
        {
            int n = FanCurve.Temps.Length;
            for (int i = 0; i < Zones; i++)
            {
                t[at + i] = (byte)(i < n - 1 ? FanCurve.Temps[i + 1] : 255);
                t[at + 16 + i] = (byte)(i == 0 ? 0 : i < n ? FanCurve.Temps[i] - 4 : 255); // 4 °C gap stops the fans hunting
                t[at + 32 + i] = (byte)(c[Math.Min(i, n - 1)] * 2);
            }
        }
    }
    /// True if the temperature steps of both fans are the ones GreenAnt uses.
    public static bool IsGreenAnt(byte[] t) { var o = Build(FanCurve.Default, FanCurve.Default); return t.Length == Size && t.AsSpan(0, 32).SequenceEqual(o.AsSpan(0, 32)) && t.AsSpan(48, 32).SequenceEqual(o.AsSpan(48, 32)); }
    /// True if any whole section (temperatures or speeds of either fan) still matches ours.
    public static bool IsMix(byte[] t, byte[] ours) { for (int at = 0; at < Size; at += Zones) if (t.AsSpan(at, Zones).SequenceEqual(ours.AsSpan(at, Zones))) return true; return false; }
    public static bool LooksValid(byte[] t)
    {
        if (t.Length != Size) return false;
        foreach (int at in new[] { 0, 48 })
        {
            if (t[at + 16] != 0 || t[at + 47] < 60) return false; // starts at 0 °C and ends at 30% or more
            for (int i = 0; i < Zones; i++) if (t[at + 32 + i] > 200 || i > 0 && t[at + 32 + i] < t[at + 31 + i]) return false;
        }
        return true;
    }

    /// One request returns two neighbouring bytes, the first in the low half.
    int Pair(int address) => (int)(Call((uint)address | 0x0100UL << 32) & 0xFFFF);
    // The maker's four modes on the tested model: Office, Balance, Turbo, Custom. The firmware also sets the button's light from these.
    static readonly (int Address, byte[] Values)[] ModeSettings = [(0x0743, [1, 1, 7, 7]), (0x0745, [0, 0, 0xFF, 0xFF]), (0x0746, [0, 0, 0x19, 0x19])];
    static readonly byte[] ModeBits = [0xA0, 0x00, 0x10, 0x00];
    // 0x0727 bit 6 makes the firmware use the watt limits in 0x0783-0x0785. The maker sets it only in Custom, but it works in every mode.
    bool Limited() => (Read(0x0727) & 0x40) != 0;
    public int LaptopMode() => (Read(0x0751) & 0xB0) switch { 0xA0 => 0, 0x00 => Limited() && Read(0x0743) == 7 ? 3 : 1, 0x10 => 2, _ => -1 };
    /// The processor watt limit in force, or 0 for the mode's own.
    public int Watts() => Limited() ? Read(0x0783) : 0;
    /// 0 = full charge, 1 and 2 = the maker's battery care settings, which charge less.
    public int ChargeCare() => Read(0x07A6) >> 4 & 3;
    public bool SetChargeCare(int level)
    {
        for (int attempt = 0; attempt < 3; attempt++)
        {
            byte now = Read(0x07A6); if ((now >> 4 & 3) == level) return true;
            Send(0x07A6, (byte)(now & ~0x30 | level << 4)); Thread.Sleep(300);
        }
        return ChargeCare() == level;
    }
    public bool SetLaptopMode(int m, int watts)
    {
        byte limit = (byte)WattLimit.Effective(m, watts); var limits = new[] { (0x0783, limit), (0x0784, limit), (0x0785, (byte)(limit > 0 ? 125 : 0)) }; // steady, short burst, peak
        for (int attempt = 0; attempt < 3; attempt++)
        {
            byte custom = Read(0x0727), bits = Read(0x0751);
            if (limit == 0) Send(0x0727, (byte)(custom & ~0x40)); // stop using the limits before clearing them
            foreach (var (address, values) in ModeSettings) if (Read(address) != values[m]) Send(address, values[m]);
            foreach (var (address, value) in limits) if (Read(address) != value) Send(address, value);
            Send(0x0751, (byte)(bits & 0x4F | ModeBits[m]));
            if (limit > 0) Send(0x0727, (byte)(custom | 0x40));
            Thread.Sleep(300); if (LaptopMode() == m && Watts() == limit && ModeSettings.All(x => Read(x.Address) == x.Values[m]) && limits.All(x => Read(x.Item1) == x.Item2)) return true;
        }
        return false;
    }
    void Send(int address, byte value) => Call((uint)address | (uint)value << 16);
    byte Read(int address) => (byte)Call((uint)address | 0x0100UL << 32);
    void Write(int address, byte value)
    {
        if (address is < Table or >= Table + Size) throw new InvalidOperationException("Outside the fan table.");
        Call((uint)address | (uint)value << 16);
    }
    uint Call(ulong data)
    {
        // The maker's app talks to the same controller, so now and then a request is missed. Every request here is safe to repeat.
        for (int attempt = 0; attempt < 12; attempt++)
        {
            uint v;
            lock (_ask)
            {
                _ask["Data"] = data;
                using var r = _wmi.InvokeMethod("GetSetULong", _ask, null);
                Thread.Sleep(7); // the controller needs about 6 ms between requests
                v = Convert.ToUInt32(r["Return"]);
            }
            if (v != 0xFEFEFEFE) return v;
            Thread.Sleep(15 * (attempt + 1));
        }
        throw new IOException("The fan controller didn't answer.");
    }
    public void Dispose() { _ask.Dispose(); _wmi.Dispose(); }
}
