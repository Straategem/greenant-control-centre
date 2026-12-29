using System.Diagnostics;
using System.Windows;
namespace GreenAnt;

/// The donate button. It only asks Windows to open this page in your own browser, and only when you click it.
public partial class MainWindow
{
    const string DonatePage = "https://ko-fi.com/straategem"; // the project's Ko-fi page; the button is hidden while this is empty
    void ShowDonate() => DonateBtn.Visibility = DonatePage.StartsWith("https://ko-fi.com/", StringComparison.Ordinal) ? Visibility.Visible : Visibility.Collapsed;
    void DonateClick(object o, RoutedEventArgs a)
    {
        try { Process.Start(new ProcessStartInfo(DonatePage) { UseShellExecute = true })?.Dispose(); }
        catch (System.ComponentModel.Win32Exception) { Last.Text = "Couldn't open your browser. The page is " + DonatePage; }
    }
}
