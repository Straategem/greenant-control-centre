using System.Diagnostics;
using System.Windows;
namespace GreenAnt;

/// Buttons that open a page. GreenAnt only asks Windows to open these fixed addresses in your own browser, and only when you click.
public partial class MainWindow
{
    const string DonatePage = "https://ko-fi.com/straategem"; // the project's Ko-fi page; the button is hidden while this is empty
    const string SupportPage = "https://github.com/Straategem/greenant-control-centre/issues/new/choose", BugPage = "https://github.com/Straategem/greenant-control-centre/issues/new?template=bug.yml";
    void ShowDonate() => DonateBtn.Visibility = DonatePage.StartsWith("https://ko-fi.com/", StringComparison.Ordinal) ? Visibility.Visible : Visibility.Collapsed;
    void DonateClick(object o, RoutedEventArgs a) => OpenPage(DonatePage);
    void SupportClick(object o, RoutedEventArgs a) => OpenPage(SupportPage);
    void BugClick(object o, RoutedEventArgs a) => OpenPage(BugPage);
    void OpenPage(string page)
    {
        try { Process.Start(new ProcessStartInfo(page) { UseShellExecute = true })?.Dispose(); }
        catch (System.ComponentModel.Win32Exception) { Last.Text = "Couldn't open your browser. The page is " + page; }
    }
}
