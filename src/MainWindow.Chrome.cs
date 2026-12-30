using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using Microsoft.Win32;
namespace GreenAnt;

/// GreenAnt's own title bar, and light and dark modes.
public partial class MainWindow
{
    void NavClick(object o, RoutedEventArgs a) { if (_ready) Tabs.SelectedIndex = int.Parse((string)((RadioButton)o).Tag); }
    public void Go(int tab) => new[] { N0, N1, N2, N3, N4, N5 }[Math.Clamp(tab, 0, 5)].IsChecked = true;
    void MinClick(object o, RoutedEventArgs a) => WindowState = WindowState.Minimized;
    void MaxClick(object o, RoutedEventArgs a) => WindowState = WindowState == WindowState.Maximized ? WindowState.Normal : WindowState.Maximized;
    void CloseClick(object o, RoutedEventArgs a) => Close();
    protected override void OnStateChanged(EventArgs e)
    {
        base.OnStateChanged(e); bool max = WindowState == WindowState.Maximized;
        Root.Margin = new Thickness(max ? 7 : 0); // Windows lets a maximised window hang over the screen edge
        MaxBtn.Content = max ? "\uE923" : "\uE922"; MaxBtn.ToolTip = max ? "Restore" : "Maximise"; System.Windows.Automation.AutomationProperties.SetName(MaxBtn, (string)MaxBtn.ToolTip);
    }
    protected override void OnSourceInitialized(EventArgs e) { base.OnSourceInitialized(e); int round = 2; DwmSetWindowAttribute(new WindowInteropHelper(this).Handle, 33, ref round, 4); }

    static bool WindowsIsLight => Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme", 1) is not 0;
    bool Light => _e.S.Theme == "Light" || _e.S.Theme != "Dark" && WindowsIsLight; // follows Windows until you choose
    void ThemeClick(object o, RoutedEventArgs a) { _e.S.Theme = Light ? "Dark" : "Light"; _e.Save(); UseTheme(Light); Refresh(); }
    public void UseTheme(bool light)
    {
        Resources.MergedDictionaries[0] = new ResourceDictionary { Source = new Uri($"pack://application:,,,/Themes/{(light ? "Light" : "Dark")}.xaml") };
        ThemeBtn.Content = light ? "\uE708" : "\uE706"; ThemeBtn.ToolTip = light ? "Switch to dark mode" : "Switch to light mode"; System.Windows.Automation.AutomationProperties.SetName(ThemeBtn, (string)ThemeBtn.ToolTip);
        History.Main = B("Green"); History.Other = B("Dim"); History.InvalidateVisual(); Curve.Ink = B("Ink"); Curve.Dim = B("Dim"); Curve.Line = B("Line"); Curve.Fill = B("Green"); Curve.Back = B("Card"); ShowCurve(); if (_ready) ListLights();
    }
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(nint h, int what, ref int value, int size);
}
