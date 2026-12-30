using System.Text.Json;
namespace GreenAnt;

/// Holds the wanted curve, keeps the laptop's own curve safe, and puts it back whenever custom control ends.
/// The controller is slow, so one worker thread does all the writing and requests are answered straight away.
sealed class FanKeeper : IDisposable
{
    sealed class State
    {
        public bool Enabled { get; set; } public int[]? Cpu { get; set; } public int[]? Gpu { get; set; }
        public byte[]? Original { get; set; } public byte[]? Ours { get; set; }
        public bool Writing { get; set; } // true from just before a write until it's confirmed, so a crash can't hide a half-written curve
    }
    readonly string _file; readonly object _lock = new(); volatile FanController? _fan; readonly Thread _worker; readonly AutoResetEvent _wake = new(false); readonly Queue<DateTime> _retakes = new();
    State _s = new(); string _message = "Checking the fan controller."; volatile bool _applied, _changed = true, _stop;

    public FanKeeper(string folder)
    {
        Directory.CreateDirectory(folder); _file = Path.Combine(folder, "fan.json");
        try { if (File.Exists(_file)) _s = JsonSerializer.Deserialize<State>(File.ReadAllText(_file)) ?? new(); } catch (JsonException) { }
        _worker = new(Work) { IsBackground = true, Name = "Fans" }; _worker.Start();
    }
    public FanStatus Handle(FanRequest r)
    {
        if (_fan == null) lock (_lock) return new(false, _message);
        if (r.Cmd == "set")
        {
            lock (_lock) { _s.Cpu = FanCurve.MakeSafe(r.Cpu, FanCurve.CpuFloor); _s.Gpu = FanCurve.MakeSafe(r.Gpu, FanCurve.GpuFloor); _s.Enabled = r.Enabled; _message = ""; _retakes.Clear(); Save(); _again = _busy; _changed = true; }
            _wake.Set();
        }
        if (r.Cmd == "mode" && r.Mode is >= 0 and <= 3)
        {
            // Without the matching fan curve a fast mode could run on slow fans, so it's all or nothing.
            if (MakerCurves.For(r.Mode) == null) lock (_lock) _message = "Your laptop maker's fan settings for that mode weren't found, so its mode wasn't changed.";
            else Guard(() => { if (_fan.SetLaptopMode(r.Mode, r.Watts)) { lock (_lock) _message = ""; _stock = r.Mode; _wake.Set(); } else lock (_lock) _message = "The laptop didn't accept that mode."; });
        }
        if (r.Cmd == "care" && r.Mode is >= 0 and <= 2) Guard(() => { bool ok = _fan.SetChargeCare(r.Mode); lock (_lock) _message = ok ? "" : "The laptop didn't accept that battery care setting."; });
        int mode = -1, care = -1, watts = 0; Guard(() => { mode = _fan.LaptopMode(); watts = _fan.Watts(); care = _fan.ChargeCare(); });
        var l = default((int CpuTemp, int GpuTemp, int Rpm1, int Rpm2, int Pct1, int Pct2)); Guard(() => l = _fan.Live());
        lock (_lock) return new(true, _changed && _message == "" ? "Changing the fan curve. This can take half a minute." : _message, _s.Enabled, _applied && !_changed, l.CpuTemp, l.GpuTemp, l.Rpm1, l.Rpm2, l.Pct1, l.Pct2, _s.Cpu, _s.Gpu, mode, care, watts);
    }
    /// Right after Windows starts the controller often isn't ready, so keep looking: often at first, then once a minute.
    bool Connect()
    {
        for (int i = 0; !_stop; i++)
        {
            string why; bool later = true; FanController? f = null;
            try { f = FanController.Open(out why, out later); }
            catch (Exception e) when (e is System.Management.ManagementException or IOException or UnauthorizedAccessException or System.Runtime.InteropServices.COMException) { why = "The fan controller couldn't be read: " + e.Message; later = true; }
            lock (_lock) _message = why; if (f != null) { _fan = f; return true; }
            if (!later) return false;
            _wake.WaitOne(i < 60 ? 5_000 : 60_000);
        }
        return false;
    }
    void Work()
    {
        if (!Connect()) return;
        while (!_stop)
        {
            if (_stock >= 0) 
            {
                int m = _stock; bool done = false; for (int t = 0; t < 3 && !done && _stock == m && !_stop; t++) Guard(() => done = Stock(m));
                if (_stock == m) { _stock = -1; if (!done && !_stop) lock (_lock) _message = "The laptop's fan curve for this mode couldn't be loaded. Press the performance button to reset it."; }
                continue;
            }
            bool change, want; lock (_lock) { change = _busy = _changed; _again = false; want = _s.Enabled; }
            Guard(() => { if (!want) { if (change) GiveBack(); } else if (change) Apply(); else if (!_fan!.ReadTable().AsSpan().SequenceEqual(_s.Ours)) Retake(); });
            // Finished, unless another request arrived meanwhile
            lock (_lock) { _busy = false; if (change && !_again) _changed = false; }
            if (!_changed && _stock < 0) _wake.WaitOne(10_000);
        }
    }
    bool _busy, _again; volatile int _stock = -1; // a laptop mode whose own fan curve still has to be loaded

    /// Loads the fan curve that belongs to the laptop's mode. With a custom curve on, it only becomes the one to go back to.
    bool Stock(int mode)
    {
        if (MakerCurves.For(mode) is not { } t) return false;
        lock (_lock)
        {
            if (_s.Enabled) { if (_s.Original != null) { _s.Original = t; Save(); } return true; }
            _s.Original = _s.Ours = t; _s.Writing = true; Save();
        }
        if (!_fan!.WriteTable(t, null, () => _stock != mode || _stop)) return false;
        lock (_lock) { _s.Original = _s.Ours = null; _s.Writing = false; _message = ""; Save(); }
        return true;
    }

    /// The maker's app writes its own curve when you change mode. Remember that one, then put yours back.
    void Retake()
    {
        while (_retakes.Count > 0 && DateTime.Now - _retakes.Peek() > TimeSpan.FromMinutes(3)) _retakes.Dequeue();
        _retakes.Enqueue(DateTime.Now);
        if (_retakes.Count > 6) { lock (_lock) { _s.Enabled = false; Save(); _message = "Your laptop maker's app kept changing the fans, so custom control was turned off."; } _applied = false; return; }
        Apply();
    }
    void Apply()
    {
        var now = _fan!.ReadTable();
        if (_s.Ours == null || _s.Original == null || !_s.Writing && !now.AsSpan().SequenceEqual(_s.Ours))
        {
            Thread.Sleep(1000); var again = _fan.ReadTable(); // make sure nobody is half-way through writing it
            if (!again.AsSpan().SequenceEqual(now) || !FanController.LooksValid(again)) { lock (_lock) _message = "The fan settings were changing. Trying again shortly."; return; }
            // Part of our curve still in there means another program was interrupted or is still writing. Never save that as the laptop's own.
            if (_s.Ours == null || _s.Original == null || !FanController.IsMix(again, _s.Ours)) _s.Original = again;
        }
        byte[] ours; lock (_lock) { ours = FanController.Build(FanCurve.MakeSafe(_s.Cpu, FanCurve.CpuFloor), FanCurve.MakeSafe(_s.Gpu, FanCurve.GpuFloor)); _s.Ours = ours; _s.Writing = true; Save(); } // the way back is on disk first
        bool ok = _fan.WriteTable(ours, now);
        if (ok) { lock (_lock) { _s.Writing = false; Save(); _message = ""; } _applied = true; return; }
        _applied = false; bool back = _fan.WriteTable(_s.Original);
        lock (_lock) { _s.Enabled = false; _s.Writing = !back; Save(); _message = back ? "The laptop didn't accept the curve, so its own was put back." : "The fan curve couldn't be set. Restart the laptop to reset its fans."; }
    }
    /// If the table isn't ours any more, the maker's app already owns it, so leave it alone.
    void GiveBack()
    {
        _applied = false; if (_s.Ours == null || _s.Original == null) return;
        var now = _fan!.ReadTable();
        if (_s.Writing || now.AsSpan().SequenceEqual(_s.Ours))
        {
            lock (_lock) { _s.Writing = true; Save(); }
            if (!_fan.WriteTable(_s.Original, now)) { lock (_lock) _message = "The laptop's own fan curve couldn't be put back. Restart the laptop to reset it."; return; }
        }
        lock (_lock) { _s.Ours = _s.Original = null; _s.Writing = false; Save(); }
    }
    /// Puts the mode's own watt limit back.
    void OwnLimit() { int m = _fan!.LaptopMode(); if (m >= 0 && _fan.Watts() != WattLimit.Effective(m, 0)) _fan.SetLaptopMode(m, 0); }
    void Guard(Action a) { try { a(); } catch (Exception e) when (e is System.Management.ManagementException or IOException or UnauthorizedAccessException or System.Runtime.InteropServices.COMException) { lock (_lock) _message = "The fan controller had a problem: " + e.Message; } }
    void Save() { File.WriteAllText(_file + ".tmp", JsonSerializer.Serialize(_s)); File.Move(_file + ".tmp", _file, true); }
    /// Waits for any write to finish, then gives the fans back.
    public void Dispose() { _stop = true; _wake.Set(); _worker.Join(); if (_fan == null) return; Guard(OwnLimit); Guard(GiveBack); _fan.Dispose(); }
}
