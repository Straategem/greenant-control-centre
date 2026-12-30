using System.Windows;
using System.Windows.Controls;
namespace GreenAnt;

/// The "Before you switch graphics" card on the Battery tab.
public partial class MainWindow
{
    void ShowSwitchCheck(Hardware.Graphics g, GraphicsCheck.Result r)
    {
        SwitchBox.Visibility = g.NvidiaPresent && (g.IntelPresent || r.Intel != GraphicsCheck.IntelDriver.None) ? Visibility.Visible : Visibility.Collapsed;
        SwitchNote.Text = g.IntelPresent ? $"{g.Low} graphics are on, so the NVIDIA chip can sleep." : "NVIDIA is running everything. Hybrid mode in your laptop maker's app or BIOS lets it sleep, which usually helps battery life most. It needs a restart.";
        SwitchRows.Children.Clear();
        if (r.OtherWindows.Count > 0) Row(false, $"This PC also has {string.Join(" and ", r.OtherWindows)}. After the switch, the start menu that lets you choose may not appear, and the PC may start the other Windows. First press Windows + R, type msconfig, open the Boot tab and set this Windows as the default.");
        else Row(true, "No other Windows found on this PC's drives.");
        if (r.Intel == GraphicsCheck.IntelDriver.Ready) Row(true, "Windows has a full driver for the Intel graphics.");
        else if (r.Intel == GraphicsCheck.IntelDriver.Basic) Row(false, "Windows last ran the Intel graphics with a basic driver, which is slow and saves less power. " + (g.IntelPresent ? "Install Intel's graphics driver, then restart." : "Have Intel's graphics driver ready to install after the switch."));
    }
    void Row(bool ok, string text)
    {
        var d = new DockPanel { Margin = new(0, 0, 0, 8) };
        var mark = new TextBlock { Text = ok ? "✓" : "!", Width = 20, FontWeight = FontWeights.Bold }; mark.SetResourceReference(TextBlock.ForegroundProperty, ok ? "Green" : "Amber");
        d.Children.Add(mark); d.Children.Add(new TextBlock { Text = text, TextWrapping = TextWrapping.Wrap }); SwitchRows.Children.Add(d);
    }
}
