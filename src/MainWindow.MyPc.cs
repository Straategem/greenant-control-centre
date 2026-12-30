using System.Diagnostics;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using Microsoft.Win32;
namespace GreenAnt;

/// The My PC tab: looks over the computer, says which drivers need attention, and lists what it found.
public partial class MainWindow
{
    Pc? _pc; List<Offer>? _offers; List<Tip> _tips = []; bool _scanning;
    /// Fans, watt limits and charge limits only work on models someone has tested.
    static readonly bool TestedModel = ReadTested();
    static bool ReadTested() { using var k = Registry.LocalMachine.OpenSubKey(@"HARDWARE\DESCRIPTION\System\BIOS"); return TestedModels.Has((k?.GetValue("BaseBoardManufacturer") as string)?.Trim(), (k?.GetValue("BaseBoardProduct") as string)?.Trim()); }

    /// Hides what this computer can't use.
    void FitThisPc(bool battery)
    {
        N1.Visibility = battery ? Visibility.Visible : Visibility.Collapsed; WattBox.Visibility = TestedModel ? Visibility.Visible : Visibility.Collapsed;
        ButtonBox.Visibility = ButtonNote.Visibility = TestedModel || _button.Name != null ? Visibility.Visible : Visibility.Collapsed;
    }
    /// The first time GreenAnt opens, it looks over the computer and shows what it found.
    void FirstLook() { if (_e.S.Welcomed) return; _e.S.Welcomed = true; _e.Save(); Go(7); }

    async Task ShowMyPc() { if (_pc == null) await Scan(false); }
    internal async Task Scanned() { while (_scanning || _pc == null) await Task.Delay(200); }
    async void ScanAgain(object o, RoutedEventArgs a) => await Scan(false);
    async void ScanUpdates(object o, RoutedEventArgs a) => await Scan(true);
    /// online: Windows Update checks with Microsoft. That only happens when you press the button.
    async Task Scan(bool online)
    {
        if (_scanning) return; _scanning = true; ScanBtn.IsEnabled = UpdatesBtn.IsEnabled = CopyBtn.IsEnabled = false;
        PcNote.Text = online ? "Windows Update is looking for drivers. This can take a few minutes." : "Looking over your PC. This takes a few seconds.";
        try
        {
            var (pc, offers) = await Task.Run(() => (Scanner.Read(), DriverSearch.Ask(online))); if (offers != null || !online) _offers = offers; ShowPc(pc);
            PcNote.Text = !online ? "From what Windows already knows. Check Windows Update for the latest." : offers == null ? "Windows Update couldn't be reached. Check your connection, then try again." : $"Checked with Windows Update at {DateTime.Now:t}.";
        }
        finally { _scanning = false; ScanBtn.IsEnabled = UpdatesBtn.IsEnabled = CopyBtn.IsEnabled = true; }
    }
    void ShowPc(Pc pc)
    {
        _pc = pc; _tips = Advice.For(pc, _offers, DateOnly.FromDateTime(DateTime.Today));
        PcTitle.Text = pc.Title; PcSpecs.Text = $"{pc.System}\n{pc.Processor}\n{pc.Threads} threads, {pc.MemoryGb:0} GB memory";
        TipRows.Children.Clear(); foreach (var t in _tips) TipRows.Children.Add(TipRow(t));
        DeviceRows.Children.Clear();
        foreach (var d in Report.Main(pc)) DeviceRows.Children.Add(Line(d.Name, string.Join("   ", new[] { d.Driver, d.Date?.ToString("MMM yyyy") }.Where(s => !string.IsNullOrEmpty(s)))));
        ShowGear();
    }
    /// Lights GreenAnt can set, then devices that may have lights it can't.
    void ShowGear()
    {
        if (_pc == null) return; GearRows.Children.Clear(); var ours = _lights.All;
        foreach (var l in ours) GearRows.Children.Add(Line(l.Name, "Ready"));
        var rest = LightGear.Find(_pc.Usb).Where(g => !ours.Any(l => g.Is(l.Id))).ToList(); foreach (var g in rest) GearRows.Children.Add(Line(g.Name.StartsWith(g.Maker) ? g.Name : $"{g.Maker} {g.Name}", "Not supported yet"));
        GearNote.Text = ours.Count + rest.Count == 0 ? "No lights found. Memory, motherboard and graphics card lights can't be seen yet." : "Set the ready ones on the Lighting tab." + (rest.Count > 0 ? " The others may have lights, but need their maker's app for now. Turn on Dynamic Lighting in Windows Settings if the device supports it." : "");
    }
    UIElement TipRow(Tip t)
    {
        var row = new DockPanel { Margin = new(0, 0, 0, 14) };
        var mark = new TextBlock { Text = t.Level == Level.Good ? "✓" : "!", Width = 22, FontWeight = FontWeights.Bold }; mark.SetResourceReference(TextBlock.ForegroundProperty, t.Level == Level.Good ? "Green" : "Amber"); row.Children.Add(mark);
        var body = new StackPanel(); body.Children.Add(new TextBlock { Text = t.Title, TextWrapping = TextWrapping.Wrap }); var note = new TextBlock { Text = t.Text, TextWrapping = TextWrapping.Wrap }; note.SetResourceReference(TextBlock.ForegroundProperty, "Dim"); body.Children.Add(note);
        if (t is { Link: { } link, Button: { } label }) { var b = new Button { Content = label, HorizontalAlignment = HorizontalAlignment.Left, Margin = new(0, 8, 0, 0) }; AutomationProperties.SetName(b, $"{label} for {t.Title}"); b.Click += (_, _) => Open(link); body.Children.Add(b); }
        row.Children.Add(body); return row;
    }
    /// Opens a maker's page in your own browser, or a Windows setting.
    void Open(string link)
    {
        try { Process.Start(new ProcessStartInfo(link) { UseShellExecute = true })?.Dispose(); }
        catch (System.ComponentModel.Win32Exception) { PcNote.Text = "Couldn't open " + link; }
    }
    void CopyReport(object o, RoutedEventArgs a)
    {
        if (_pc == null) return;
        try { Clipboard.SetText(Report.Text(_pc, _tips)); PcNote.Text = "Copied. It lists models and driver versions, with no serial numbers or names."; }
        catch (System.Runtime.InteropServices.ExternalException) { PcNote.Text = "Another program is using the clipboard. Try again."; }
    }
    /// The words on the Overview's graphics card.
    internal static (string Title, string Note, bool Poor) GraphicsText(Hardware.Graphics g, bool nvidiaScreen, bool battery, string screen) => (g.IntelPresent, g.NvidiaPresent) switch
    {
        _ when !battery => (g.NvidiaPresent ? "NVIDIA graphics" : "Graphics", screen, false), // nothing to save on a desktop PC
        (_, false) => ("Graphics", screen, false),
        (false, true) => ("NVIDIA is running everything", "It can't sleep, which costs battery life. Your laptop's hybrid graphics mode would let it. Read the checks in the Battery tab first.\n" + screen, true),
        _ when nvidiaScreen => ("NVIDIA is running the laptop screen", screen, true),
        _ when g.NvidiaAsleep => ($"{g.Low} graphics on, NVIDIA asleep", "The best state for battery life. " + screen, false),
        _ => ($"{g.Low} graphics on, NVIDIA awake", "An app or external monitor is using the NVIDIA chip. " + screen, false),
    };
}
